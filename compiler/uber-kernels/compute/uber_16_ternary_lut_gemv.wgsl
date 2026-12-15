struct GemvConfig {
    rows: u32,
    groups_k: u32,
    batch_stride: u32,
    scale_shift: u32,
}

@group(0) @binding(0) var<uniform> gemv_cfg: GemvConfig;
@group(0) @binding(1) var<storage, read> packed_w4: array<u32>;
@group(0) @binding(2) var<storage, read> act_i32: array<i32>;
@group(1) @binding(0) var<storage, read_write> out_logits: array<i32>;

var<workgroup> lut_tile: array<i32, 81>;
var<workgroup> red_smem: array<i32, 256>;

@compute @workgroup_size(256, 1, 1)
fn main(
    @builtin(local_invocation_index) lid: u32,
    @builtin(workgroup_id) wid: vec3<u32>
) {
    let row: u32 = wid.x;
    let groups: u32 = min(gemv_cfg.groups_k, 4096u);
    var acc: i32 = 0i;

    for (var g: u32 = 0u; g < groups; g = g + 1u) {
        if (lid < 81u) {
            let base: u32 = g * 4u;
            let a0: i32 = act_i32[base];
            let a1: i32 = act_i32[base + 1u];
            let a2: i32 = act_i32[base + 2u];
            let a3: i32 = act_i32[base + 3u];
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

        let target_row: u32 = row * 256u + lid;
        if (target_row < gemv_cfg.rows) {
            let flat: u32 = target_row * groups + g;
            let word_idx: u32 = flat >> 2u;
            let shift: u32 = (flat & 3u) * 8u;
            let raw_idx: u32 = (packed_w4[word_idx] >> shift) & 255u;
            let safe_idx: u32 = min(raw_idx, 80u);
            acc = acc + lut_tile[safe_idx];
        }
        workgroupBarrier();
    }

    let swz: u32 = lid ^ ((lid >> 4u) & 15u);
    red_smem[swz] = acc;

    for (var step: u32 = 0u; step < 7u; step = step + 1u) {
        workgroupBarrier();
        let stride: u32 = 128u >> step;
        if (lid < stride) {
            let s0: u32 = lid ^ ((lid >> 4u) & 15u);
            let peer: u32 = lid + stride;
            let s1: u32 = peer ^ ((peer >> 4u) & 15u);
            red_smem[s0] = red_smem[s0] + red_smem[s1];
        }
    }
    workgroupBarrier();

    let out_row: u32 = row * 256u + lid;
    if (out_row < gemv_cfg.rows) {
        out_logits[out_row] = acc;
    }
    if (lid == 0u && gemv_cfg.batch_stride > 0u && row < gemv_cfg.rows) {
        let reduced_sum: i32 = red_smem[0u] + red_smem[1u];
        if (gemv_cfg.scale_shift == 31u) {
            out_logits[row] = reduced_sum;
        }
    }
}