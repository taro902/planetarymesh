struct E8pGemvConfig {
    out_rows: u32,
    k_words: u32,
    expert_id: u32,
    tab_shard_id: u32,
}

@group(0) @binding(0) var<uniform> cfg: E8pGemvConfig;
@group(0) @binding(1) var<storage, read> weights_e8p: array<u32>;
@group(0) @binding(2) var<storage, read> activations: array<f32>;
@group(0) @binding(3) var<storage, read> row_scales: array<f32>;

@group(1) @binding(0) var<storage, read_write> out_vec: array<f32>;
@group(1) @binding(1) var<storage, read_write> gemv_telemetry: array<u32>;

var<workgroup> wg_reduce: array<f32, 64>;

fn pick_lane8(idx: u32, x_lo: vec4<f32>, x_hi: vec4<f32>) -> f32 {
    switch (idx) {
        case 0u: { return x_lo.x; }
        case 1u: { return x_lo.y; }
        case 2u: { return x_lo.z; }
        case 3u: { return x_lo.w; }
        case 4u: { return x_hi.x; }
        case 5u: { return x_hi.y; }
        case 6u: { return x_hi.z; }
        default: { return x_hi.w; }
    }
}

fn e8p_dot8(code: u32, x_lo: vec4<f32>, x_hi: vec4<f32>) -> f32 {
    if (code < 128u) {
        let s0: f32 = select(1.0, -1.0, (code & 1u) == 1u);
        let s1: f32 = select(1.0, -1.0, ((code >> 1u) & 1u) == 1u);
        let s2: f32 = select(1.0, -1.0, ((code >> 2u) & 1u) == 1u);
        let s3: f32 = select(1.0, -1.0, ((code >> 3u) & 1u) == 1u);
        let s4: f32 = select(1.0, -1.0, ((code >> 4u) & 1u) == 1u);
        let s5: f32 = select(1.0, -1.0, ((code >> 5u) & 1u) == 1u);
        let s6: f32 = select(1.0, -1.0, ((code >> 6u) & 1u) == 1u);
        let parity: u32 = countOneBits(code & 0x7Fu) & 1u;
        let s7: f32 = select(1.0, -1.0, parity == 1u);
        return dot(vec4<f32>(s0, s1, s2, s3), x_lo) + dot(vec4<f32>(s4, s5, s6, s7), x_hi);
    }
    if (code < 240u) {
        let rem: u32 = code - 128u;
        let p: u32 = rem >> 2u;
        let s0: f32 = select(2.0, -2.0, (rem & 1u) == 1u);
        let s1: f32 = select(2.0, -2.0, ((rem >> 1u) & 1u) == 1u);
        var idx_i: u32 = 6u;
        var idx_j: u32 = 7u;
        if (p < 7u) {
            idx_i = 0u;
            idx_j = p + 1u;
        } else if (p < 13u) {
            idx_i = 1u;
            idx_j = (p - 7u) + 2u;
        } else if (p < 18u) {
            idx_i = 2u;
            idx_j = (p - 13u) + 3u;
        } else if (p < 22u) {
            idx_i = 3u;
            idx_j = (p - 18u) + 4u;
        } else if (p < 25u) {
            idx_i = 4u;
            idx_j = (p - 22u) + 5u;
        } else if (p < 27u) {
            idx_i = 5u;
            idx_j = (p - 25u) + 6u;
        }
        return s0 * pick_lane8(idx_i, x_lo, x_hi) + s1 * pick_lane8(idx_j, x_lo, x_hi);
    }
    if (code == 240u) {
        return 0.0;
    }
    let m: u32 = code - 240u;
    let lo_odd: u32 = m & 1u;
    let s0: f32 = select(1.0, -1.0, ((m >> 1u) & 1u) == 1u);
    let s1: f32 = select(1.0, -1.0, ((m >> 2u) & 1u) == 1u);
    let hi_inv: f32 = select(1.0, -1.0, ((m >> 3u) & 1u) == 1u);
    if (lo_odd == 0u) {
        return s0 * x_lo.x + s1 * x_lo.z + (s0 * hi_inv) * x_hi.x + (s1 * hi_inv) * x_hi.z;
    }
    return s0 * x_lo.y + s1 * x_lo.w + (s0 * hi_inv) * x_hi.y + (s1 * hi_inv) * x_hi.w;
}

@compute @workgroup_size(64, 1, 1)
fn main(
    @builtin(local_invocation_id) local_id: vec3<u32>,
    @builtin(workgroup_id) group_id: vec3<u32>,
) {
    let row: u32 = group_id.x;
    if (row >= cfg.out_rows) {
        return;
    }
    let lid: u32 = local_id.x;
    let row_word_base: u32 = row * cfg.k_words;
    var partial: f32 = 0.0;

    let num_iters: u32 = (cfg.k_words + 63u) / 64u;
    for (var iter: u32 = 0u; iter < num_iters; iter = iter + 1u) {
        let w: u32 = iter * 64u + lid;
        if (w < cfg.k_words) {
            let packed: u32 = weights_e8p[row_word_base + w];
            let act_base: u32 = w * 32u;
            for (var sub: u32 = 0u; sub < 4u; sub = sub + 1u) {
                let code: u32 = (packed >> (sub * 8u)) & 0xFFu;
                let b: u32 = act_base + sub * 8u;
                let x_lo: vec4<f32> = vec4<f32>(
                    activations[b],
                    activations[b + 1u],
                    activations[b + 2u],
                    activations[b + 3u],
                );
                let x_hi: vec4<f32> = vec4<f32>(
                    activations[b + 4u],
                    activations[b + 5u],
                    activations[b + 6u],
                    activations[b + 7u],
                );
                partial = partial + e8p_dot8(code, x_lo, x_hi);
            }
        }
    }

    wg_reduce[lid] = partial;
    workgroupBarrier();

    if (lid < 32u) {
        wg_reduce[lid] = wg_reduce[lid] + wg_reduce[lid + 32u];
    }
    workgroupBarrier();
    if (lid < 16u) {
        wg_reduce[lid] = wg_reduce[lid] + wg_reduce[lid + 16u];
    }
    workgroupBarrier();
    if (lid < 8u) {
        wg_reduce[lid] = wg_reduce[lid] + wg_reduce[lid + 8u];
    }
    workgroupBarrier();
    if (lid < 4u) {
        wg_reduce[lid] = wg_reduce[lid] + wg_reduce[lid + 4u];
    }
    workgroupBarrier();
    if (lid < 2u) {
        wg_reduce[lid] = wg_reduce[lid] + wg_reduce[lid + 2u];
    }
    workgroupBarrier();

    if (lid == 0u) {
        let total: f32 = wg_reduce[0] + wg_reduce[1];
        out_vec[row] = total * row_scales[row];
        if (row == 0u) {
            gemv_telemetry[0] = cfg.out_rows;
            gemv_telemetry[1] = cfg.k_words * 32u;
            gemv_telemetry[2] = cfg.expert_id;
            gemv_telemetry[3] = cfg.tab_shard_id;
        }
    }
}