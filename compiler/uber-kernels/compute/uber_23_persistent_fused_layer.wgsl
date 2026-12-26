struct FusedLayerConfig {
    num_pages: u32,
    head_dim: u32,
    groups_k: u32,
    append_page_slot: u32,
    append_tok_slot: u32,
    rope_pos: u32,
    scale_shift: u32,
    rms_eps_q16: u32,
}

@group(0) @binding(0) var<uniform> cfg: FusedLayerConfig;
@group(0) @binding(1) var<storage, read> x_in: array<f32>;
@group(0) @binding(2) var<storage, read> rms_gamma: array<f32>;
@group(0) @binding(3) var<storage, read> qkv_packed_w4: array<u32>;
@group(0) @binding(4) var<storage, read> rope_cos_sin: array<f32>;
@group(0) @binding(5) var<storage, read> page_table: array<u32>;

@group(1) @binding(0) var<storage, read_write> kv_arena: array<u32>;
@group(1) @binding(1) var<storage, read_write> layer_out: array<f32>;

var<workgroup> rms_smem: array<f32, 128>;
var<workgroup> act_i32_smem: array<i32, 128>;
var<workgroup> lut_tile: array<i32, 81>;
var<workgroup> q_shared: array<f32, 128>;
var<workgroup> k_shared: array<f32, 128>;
var<workgroup> v_shared: array<f32, 128>;
var<workgroup> dot_smem: array<f32, 128>;

@compute @workgroup_size(128, 1, 1)
fn main(
    @builtin(local_invocation_index) lid: u32,
    @builtin(workgroup_id) wid: vec3<u32>
) {
    let head_idx: u32 = wid.x;
    let dim_idx: u32 = lid & 127u;
    let swz: u32 = dim_idx ^ ((dim_idx >> 3u) & 7u);
    let x_base: u32 = head_idx * 128u;
    let x_val: f32 = x_in[x_base + dim_idx];

    rms_smem[swz] = x_val * x_val;
    for (var step: u32 = 0u; step < 7u; step = step + 1u) {
        workgroupBarrier();
        let stride: u32 = 64u >> step;
        if (dim_idx < stride) {
            let s0: u32 = dim_idx ^ ((dim_idx >> 3u) & 7u);
            let peer: u32 = dim_idx + stride;
            let s1: u32 = peer ^ ((peer >> 3u) & 7u);
            rms_smem[s0] = rms_smem[s0] + rms_smem[s1];
        }
    }
    workgroupBarrier();

    let eps_f: f32 = f32(cfg.rms_eps_q16) * 0.000015258789;
    let mean_sq: f32 = rms_smem[0u] * 0.0078125;
    let inv_rms: f32 = inverseSqrt(max(mean_sq + eps_f, 1.0e-6));
    let x_norm: f32 = x_val * inv_rms * rms_gamma[dim_idx];

    let scale_u: u32 = 1u << min(cfg.scale_shift, 12u);
    let scale_f: f32 = f32(scale_u);
    let inv_scale: f32 = 1.0 / scale_f;
    act_i32_smem[swz] = i32(x_norm * scale_f);
    workgroupBarrier();

    let groups: u32 = min(cfg.groups_k, 32u);
    var q_acc: i32 = 0i;
    var k_acc: i32 = 0i;
    var v_acc_i: i32 = 0i;

    for (var g: u32 = 0u; g < groups; g = g + 1u) {
        if (lid < 81u) {
            let base: u32 = g * 4u;
            let s_a0: u32 = base ^ ((base >> 3u) & 7u);
            let s_a1: u32 = (base + 1u) ^ (((base + 1u) >> 3u) & 7u);
            let s_a2: u32 = (base + 2u) ^ (((base + 2u) >> 3u) & 7u);
            let s_a3: u32 = (base + 3u) ^ (((base + 3u) >> 3u) & 7u);
            let a0: i32 = act_i32_smem[s_a0];
            let a1: i32 = act_i32_smem[s_a1];
            let a2: i32 = act_i32_smem[s_a2];
            let a3: i32 = act_i32_smem[s_a3];
            let d0: u32 = lid % 3u;
            let q1: u32 = lid / 3u;
            let d1: u32 = q1 % 3u;
            let q2: u32 = q1 / 3u;
            let d2: u32 = q2 % 3u;
            let d3: u32 = q2 / 3u;
            var val: i32 = 0i;
            if (d0 == 0u) { val = val - a0; } else if (d0 == 2u) { val = val + a0; }
            if (d1 == 0u) { val = val - a1; } else if (d1 == 2u) { val = val + a1; }
            if (d2 == 0u) { val = val - a2; } else if (d2 == 2u) { val = val + a2; }
            if (d3 == 0u) { val = val - a3; } else if (d3 == 2u) { val = val + a3; }
            lut_tile[lid] = val;
        }
        workgroupBarrier();

        let q_flat: u32 = (head_idx * 384u + dim_idx) * groups + g;
        let k_flat: u32 = (head_idx * 384u + 128u + dim_idx) * groups + g;
        let v_flat: u32 = (head_idx * 384u + 256u + dim_idx) * groups + g;
        let q_code: u32 = (qkv_packed_w4[q_flat >> 2u] >> ((q_flat & 3u) * 8u)) & 255u;
        let k_code: u32 = (qkv_packed_w4[k_flat >> 2u] >> ((k_flat & 3u) * 8u)) & 255u;
        let v_code: u32 = (qkv_packed_w4[v_flat >> 2u] >> ((v_flat & 3u) * 8u)) & 255u;
        q_acc = q_acc + lut_tile[min(q_code, 80u)];
        k_acc = k_acc + lut_tile[min(k_code, 80u)];
        v_acc_i = v_acc_i + lut_tile[min(v_code, 80u)];
        workgroupBarrier();
    }

    q_shared[dim_idx] = f32(q_acc) * inv_scale;
    k_shared[dim_idx] = f32(k_acc) * inv_scale;
    v_shared[dim_idx] = f32(v_acc_i) * inv_scale;
    workgroupBarrier();

    let pair_idx: u32 = dim_idx >> 1u;
    let is_odd: u32 = dim_idx & 1u;
    let partner: u32 = dim_idx ^ 1u;
    let rope_off: u32 = cfg.rope_pos * 128u + pair_idx * 2u;
    let cos_v: f32 = rope_cos_sin[rope_off];
    let sin_v: f32 = rope_cos_sin[rope_off + 1u];

    let q_self: f32 = q_shared[dim_idx];
    let q_peer: f32 = q_shared[partner];
    let k_self: f32 = k_shared[dim_idx];
    let k_peer: f32 = k_shared[partner];

    var q_rot: f32 = q_self * cos_v - q_peer * sin_v;
    var k_rot: f32 = k_self * cos_v - k_peer * sin_v;
    if (is_odd == 1u) {
        q_rot = q_peer * sin_v + q_self * cos_v;
        k_rot = k_peer * sin_v + k_self * cos_v;
    }
    workgroupBarrier();

    q_shared[dim_idx] = q_rot;
    k_shared[dim_idx] = k_rot;
    workgroupBarrier();

    if (head_idx == 0u && dim_idx < 8u) {
        let app_phys: u32 = page_table[cfg.append_page_slot];
        let app_base: u32 = app_phys * 256u;
        let tok_slot: u32 = cfg.append_tok_slot & 15u;
        var k_word: u32 = 0u;
        var v_word: u32 = 0u;
        for (var i: u32 = 0u; i < 16u; i = i + 1u) {
            let d_src: u32 = dim_idx * 16u + i;
            let kv: f32 = k_shared[d_src];
            let vv: f32 = v_shared[d_src];
            var kq: u32 = 0u;
            if (kv >= scale_f) { kq = 3u; }
            else if (kv >= 0.0) { kq = 2u; }
            else if (kv >= -scale_f) { kq = 1u; }
            var vq: u32 = 0u;
            if (vv >= scale_f) { vq = 3u; }
            else if (vv >= 0.0) { vq = 2u; }
            else if (vv >= -scale_f) { vq = 1u; }
            k_word = k_word | (kq << (i * 2u));
            v_word = v_word | (vq << (i * 2u));
        }
        kv_arena[app_base + tok_slot * 8u + dim_idx] = k_word;
        kv_arena[app_base + 128u + tok_slot * 8u + dim_idx] = v_word;
    }
    storageBarrier();
    workgroupBarrier();

    let inv_sqrt_d: f32 = 0.08838835;
    let pages: u32 = min(cfg.num_pages, 8192u);
    var running_max: f32 = -1.0e30;
    var running_sum: f32 = 0.0;
    var v_out: f32 = 0.0;

    for (var p: u32 = 0u; p < pages; p = p + 1u) {
        let phys_block: u32 = page_table[p];
        let block_word_base: u32 = phys_block * 256u;

        for (var tok: u32 = 0u; tok < 16u; tok = tok + 1u) {
            let k_word_idx: u32 = block_word_base + tok * 8u + (dim_idx >> 4u);
            let k_shift: u32 = (dim_idx & 15u) * 2u;
            let k_code_q2: u32 = (kv_arena[k_word_idx] >> k_shift) & 3u;
            let k_val: f32 = f32(i32(k_code_q2) * 2i - 3i) * scale_f;

            let v_word_idx: u32 = block_word_base + 128u + tok * 8u + (dim_idx >> 4u);
            let v_code_q2: u32 = (kv_arena[v_word_idx] >> k_shift) & 3u;
            let v_val: f32 = f32(i32(v_code_q2) * 2i - 3i) * scale_f;

            dot_smem[swz] = q_shared[dim_idx] * k_val;
            for (var step: u32 = 0u; step < 7u; step = step + 1u) {
                workgroupBarrier();
                let stride: u32 = 64u >> step;
                if (dim_idx < stride) {
                    let s0: u32 = dim_idx ^ ((dim_idx >> 3u) & 7u);
                    let peer: u32 = dim_idx + stride;
                    let s1: u32 = peer ^ ((peer >> 3u) & 7u);
                    dot_smem[s0] = dot_smem[s0] + dot_smem[s1];
                }
            }
            workgroupBarrier();

            let score: f32 = dot_smem[0u] * inv_sqrt_d;
            workgroupBarrier();
            let new_max: f32 = max(running_max, score);
            let exp_old: f32 = exp(running_max - new_max);
            let exp_cur: f32 = exp(score - new_max);
            running_sum = running_sum * exp_old + exp_cur;
            v_out = v_out * exp_old + exp_cur * v_val;
            running_max = new_max;
        }
    }

    let safe_denom: f32 = max(running_sum, 1.0e-6);
    layer_out[head_idx * 128u + dim_idx] = v_out / safe_denom;
}
