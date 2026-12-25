struct PagedKvConfig {
    num_pages: u32,
    head_dim: u32,
    q_offset: u32,
    scale_shift: u32,
}

@group(0) @binding(0) var<uniform> kv_cfg: PagedKvConfig;
@group(0) @binding(1) var<storage, read> page_table: array<u32>;
@group(0) @binding(2) var<storage, read> q_vec: array<f32>;
@group(0) @binding(3) var<storage, read> kv_q2_arena: array<u32>;
@group(1) @binding(0) var<storage, read_write> attn_out: array<f32>;

var<workgroup> q_shared: array<f32, 128>;
var<workgroup> dot_smem: array<f32, 128>;

@compute @workgroup_size(128, 1, 1)
fn main(
    @builtin(local_invocation_index) lid: u32,
    @builtin(workgroup_id) wid: vec3<u32>
) {
    let head_idx: u32 = wid.x;
    let dim_idx: u32 = lid & 127u;
    q_shared[dim_idx] = q_vec[kv_cfg.q_offset + head_idx * 128u + dim_idx];
    workgroupBarrier();

    let inv_sqrt_d: f32 = 0.08838835;
    let scale_f: f32 = f32(1u << min(kv_cfg.scale_shift, 12u));
    let pages: u32 = min(kv_cfg.num_pages, 8192u);
    var running_max: f32 = -1.0e30;
    var running_sum: f32 = 0.0;
    var v_acc: f32 = 0.0;

    for (var p: u32 = 0u; p < pages; p = p + 1u) {
        let phys_block: u32 = page_table[p];
        let block_word_base: u32 = phys_block * 256u;

        for (var tok: u32 = 0u; tok < 16u; tok = tok + 1u) {
            let k_word_idx: u32 = block_word_base + tok * 8u + (dim_idx >> 4u);
            let k_shift: u32 = (dim_idx & 15u) * 2u;
            let k_code: u32 = (kv_q2_arena[k_word_idx] >> k_shift) & 3u;
            let k_val: f32 = f32(i32(k_code) * 2i - 3i) * scale_f;

            let v_word_idx: u32 = block_word_base + 128u + tok * 8u + (dim_idx >> 4u);
            let v_code: u32 = (kv_q2_arena[v_word_idx] >> k_shift) & 3u;
            let v_val: f32 = f32(i32(v_code) * 2i - 3i) * scale_f;

            let swz: u32 = dim_idx ^ ((dim_idx >> 3u) & 7u);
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
            v_acc = v_acc * exp_old + exp_cur * v_val;
            running_max = new_max;
        }
    }

    let safe_denom: f32 = max(running_sum, 1.0e-6);
    attn_out[head_idx * 128u + dim_idx] = v_acc / safe_denom;
}