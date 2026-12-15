struct CoopLutConfig {
    dim_m: u32,
    dim_n: u32,
    groups_k: u32,
    tile_k: u32,
}

@group(0) @binding(0) var<uniform> cfg: CoopLutConfig;
@group(0) @binding(1) var<storage, read> packed_w4: array<u32>;
@group(0) @binding(2) var<storage, read> act_tile: array<i32>;
@group(0) @binding(3) var<storage, read> bias_vec: array<i32>;

@group(1) @binding(0) var<storage, read_write> out_mat: array<i32>;

var<workgroup> lut_tile: array<i32, 81>;
var<workgroup> act_tile_smem: array<i32, 256>;
var<workgroup> out_tile_smem: array<i32, 256>;

@compute @workgroup_size(64, 1, 1)
fn main(
    @builtin(local_invocation_index) lid: u32,
    @builtin(workgroup_id) wid: vec3<u32>
) {
    let tile_m: u32 = wid.y * 16u;
    let tile_n: u32 = wid.x * 16u;
    let g_limit: u32 = min(cfg.groups_k, 4096u);
    let k_limit: u32 = g_limit * 4u;

    for (var slot: u32 = 0u; slot < 4u; slot = slot + 1u) {
        let elem: u32 = lid + slot * 64u;
        let m_loc: u32 = elem >> 4u;
        let g_m: u32 = tile_m + m_loc;
        if (g_m < cfg.dim_m) {
            out_tile_smem[elem] = bias_vec[g_m];
        } else {
            out_tile_smem[elem] = 0i;
        }
    }
    workgroupBarrier();

    for (var g_base: u32 = 0u; g_base < g_limit; g_base = g_base + 4u) {
        let k_base: u32 = g_base * 4u;
        for (var slot: u32 = 0u; slot < 4u; slot = slot + 1u) {
            let elem: u32 = lid + slot * 64u;
            let n_loc: u32 = elem >> 4u;
            let k_loc: u32 = elem & 15u;
            let swz_k: u32 = k_loc ^ (n_loc & 15u);
            let smem_idx: u32 = n_loc * 16u + swz_k;
            let g_n: u32 = tile_n + n_loc;
            let g_k: u32 = k_base + k_loc;
            if (g_n < cfg.dim_n && g_k < k_limit) {
                act_tile_smem[smem_idx] = act_tile[g_n * k_limit + g_k];
            } else {
                act_tile_smem[smem_idx] = 0i;
            }
        }
        workgroupBarrier();

        for (var sub_g: u32 = 0u; sub_g < 4u; sub_g = sub_g + 1u) {
            let cur_g: u32 = g_base + sub_g;
            let k_off: u32 = sub_g * 4u;

            for (var n_loc: u32 = 0u; n_loc < 16u; n_loc = n_loc + 1u) {
                let s0: u32 = n_loc * 16u + ((k_off) ^ (n_loc & 15u));
                let s1: u32 = n_loc * 16u + ((k_off + 1u) ^ (n_loc & 15u));
                let s2: u32 = n_loc * 16u + ((k_off + 2u) ^ (n_loc & 15u));
                let s3: u32 = n_loc * 16u + ((k_off + 3u) ^ (n_loc & 15u));
                let a0: i32 = act_tile_smem[s0];
                let a1: i32 = act_tile_smem[s1];
                let a2: i32 = act_tile_smem[s2];
                let a3: i32 = act_tile_smem[s3];

                let d0a: u32 = lid % 3u;
                let q1a: u32 = lid / 3u;
                let d1a: u32 = q1a % 3u;
                let q2a: u32 = q1a / 3u;
                let d2a: u32 = q2a % 3u;
                let d3a: u32 = q2a / 3u;
                var val_a: i32 = 0i;
                if (d0a == 0u) { val_a = val_a - a0; } else if (d0a == 2u) { val_a = val_a + a0; }
                if (d1a == 0u) { val_a = val_a - a1; } else if (d1a == 2u) { val_a = val_a + a1; }
                if (d2a == 0u) { val_a = val_a - a2; } else if (d2a == 2u) { val_a = val_a + a2; }
                if (d3a == 0u) { val_a = val_a - a3; } else if (d3a == 2u) { val_a = val_a + a3; }
                lut_tile[lid] = val_a;

                if (lid < 17u) {
                    let hi_idx: u32 = lid + 64u;
                    let d0b: u32 = hi_idx % 3u;
                    let q1b: u32 = hi_idx / 3u;
                    let d1b: u32 = q1b % 3u;
                    let q2b: u32 = q1b / 3u;
                    let d2b: u32 = q2b % 3u;
                    let d3b: u32 = q2b / 3u;
                    var val_b: i32 = 0i;
                    if (d0b == 0u) { val_b = val_b - a0; } else if (d0b == 2u) { val_b = val_b + a0; }
                    if (d1b == 0u) { val_b = val_b - a1; } else if (d1b == 2u) { val_b = val_b + a1; }
                    if (d2b == 0u) { val_b = val_b - a2; } else if (d2b == 2u) { val_b = val_b + a2; }
                    if (d3b == 0u) { val_b = val_b - a3; } else if (d3b == 2u) { val_b = val_b + a3; }
                    lut_tile[hi_idx] = val_b;
                }
                workgroupBarrier();

                if (lid < 16u && cur_g < g_limit) {
                    let g_m: u32 = tile_m + lid;
                    let g_n: u32 = tile_n + n_loc;
                    if (g_m < cfg.dim_m && g_n < cfg.dim_n) {
                        let flat: u32 = g_m * g_limit + cur_g;
                        let code: u32 = (packed_w4[flat >> 2u] >> ((flat & 3u) * 8u)) & 255u;
                        let out_idx: u32 = lid * 16u + n_loc;
                        out_tile_smem[out_idx] = out_tile_smem[out_idx] + lut_tile[min(code, 80u)];
                    }
                }
                workgroupBarrier();
            }
        }
    }

    for (var slot: u32 = 0u; slot < 4u; slot = slot + 1u) {
        let elem: u32 = lid + slot * 64u;
        let m_loc: u32 = elem >> 4u;
        let n_loc: u32 = elem & 15u;
        let g_m: u32 = tile_m + m_loc;
        let g_n: u32 = tile_n + n_loc;
        if (g_m < cfg.dim_m && g_n < cfg.dim_n) {
            out_mat[g_m * cfg.dim_n + g_n] = out_tile_smem[elem];
        }
    }
}
