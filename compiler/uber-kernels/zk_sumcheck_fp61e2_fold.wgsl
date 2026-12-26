struct ZkSumcheckRoundCfg {
    rho: vec4<u32>,
    half_len: u32,
    round_idx: u32,
    mask_flag: u32,
    pad0: u32,
}

@group(0) @binding(0) var<uniform> cfg: ZkSumcheckRoundCfg;
@group(0) @binding(1) var<storage, read> poly_a: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read> poly_b: array<vec4<u32>>;
@group(0) @binding(3) var<storage, read> mask_evals: array<vec4<u32>>;

@group(1) @binding(0) var<storage, read_write> out_round_evals: array<vec4<u32>>;

var<workgroup> wg_ev0: array<vec4<u32>, 64>;
var<workgroup> wg_ev1: array<vec4<u32>, 64>;
var<workgroup> wg_ev2: array<vec4<u32>, 64>;
var<workgroup> wg_ev3: array<vec4<u32>, 64>;

const MASK32: u32 = 0xFFFFFFFFu;
const MASK29: u32 = 0x1FFFFFFFu;
const MASK16: u32 = 0xFFFFu;
const MASK13: u32 = 0x1FFFu;

fn fp61_norm(lo: u32, hi: u32) -> vec2<u32> {
    let is_p: bool = (lo == MASK32) && (hi == MASK29);
    return vec2<u32>(select(lo, 0u, is_p), select(hi, 0u, is_p));
}

fn fp61_add(a: vec2<u32>, b: vec2<u32>) -> vec2<u32> {
    let s_lo: u32 = a.x + b.x;
    let c0: u32 = select(0u, 1u, s_lo < a.x);
    let s_hi: u32 = a.y + b.y + c0;
    let fold: u32 = s_hi >> 29u;
    let r_hi: u32 = s_hi & MASK29;
    let f_lo: u32 = s_lo + fold;
    let c1: u32 = select(0u, 1u, f_lo < s_lo);
    let f_hi: u32 = r_hi + c1;
    return fp61_norm(f_lo, f_hi);
}

fn fp61_neg(a: vec2<u32>) -> vec2<u32> {
    let is_z: bool = (a.x == 0u) && (a.y == 0u);
    return vec2<u32>(
        select(MASK32 - a.x, 0u, is_z),
        select(MASK29 - a.y, 0u, is_z),
    );
}

fn fp61_sub(a: vec2<u32>, b: vec2<u32>) -> vec2<u32> {
    return fp61_add(a, fp61_neg(b));
}

fn fp61_mul(a: vec2<u32>, b: vec2<u32>) -> vec2<u32> {
    let a0: u32 = a.x & MASK16;
    let a1: u32 = a.x >> 16u;
    let a2: u32 = a.y & MASK16;
    let a3: u32 = a.y >> 16u;

    let b0: u32 = b.x & MASK16;
    let b1: u32 = b.x >> 16u;
    let b2: u32 = b.y & MASK16;
    let b3: u32 = b.y >> 16u;

    let p00: u32 = a0 * b0;
    let p01: u32 = a0 * b1;
    let p02: u32 = a0 * b2;
    let p03: u32 = a0 * b3;
    let p10: u32 = a1 * b0;
    let p11: u32 = a1 * b1;
    let p12: u32 = a1 * b2;
    let p13: u32 = a1 * b3;
    let p20: u32 = a2 * b0;
    let p21: u32 = a2 * b1;
    let p22: u32 = a2 * b2;
    let p23: u32 = a2 * b3;
    let p30: u32 = a3 * b0;
    let p31: u32 = a3 * b1;
    let p32: u32 = a3 * b2;
    let p33: u32 = a3 * b3;

    let c0: u32 = p00 & MASK16;
    let c1: u32 = (p00 >> 16u) + (p01 & MASK16) + (p10 & MASK16);
    let c2: u32 = (p01 >> 16u) + (p10 >> 16u) + (p02 & MASK16) + (p11 & MASK16) + (p20 & MASK16);
    let c3: u32 = (p02 >> 16u) + (p11 >> 16u) + (p20 >> 16u) + (p03 & MASK16) + (p12 & MASK16) + (p21 & MASK16) + (p30 & MASK16);
    let c4: u32 = (p03 >> 16u) + (p12 >> 16u) + (p21 >> 16u) + (p30 >> 16u) + (p13 & MASK16) + (p22 & MASK16) + (p31 & MASK16);
    let c5: u32 = (p13 >> 16u) + (p22 >> 16u) + (p31 >> 16u) + (p23 & MASK16) + (p32 & MASK16);
    let c6: u32 = (p23 >> 16u) + (p32 >> 16u) + (p33 & MASK16);
    let c7: u32 = p33 >> 16u;

    let s0: u32 = c0 + (c4 << 3u);
    let s1: u32 = c1 + (c5 << 3u);
    let s2: u32 = c2 + (c6 << 3u);
    let s3: u32 = c3 + (c7 << 3u);

    let t0: u32 = s0 & MASK16;
    let s1b: u32 = s1 + (s0 >> 16u);
    let t1: u32 = s1b & MASK16;
    let s2b: u32 = s2 + (s1b >> 16u);
    let t2: u32 = s2b & MASK16;
    let s3b: u32 = s3 + (s2b >> 16u);
    let t3: u32 = s3b & MASK13;
    let top: u32 = s3b >> 13u;

    let u0: u32 = t0 + top;
    let r0: u32 = u0 & MASK16;
    let u1: u32 = t1 + (u0 >> 16u);
    let r1: u32 = u1 & MASK16;
    let u2: u32 = t2 + (u1 >> 16u);
    let r2: u32 = u2 & MASK16;
    let u3: u32 = t3 + (u2 >> 16u);
    let r3: u32 = u3 & MASK13;
    let top2: u32 = u3 >> 13u;

    let lo0: u32 = r0 | (r1 << 16u);
    let hi0: u32 = r2 | (r3 << 16u);
    let lo1: u32 = lo0 + top2;
    let c_fin: u32 = select(0u, 1u, lo1 < lo0);
    let hi1: u32 = hi0 + c_fin;
    return fp61_norm(lo1, hi1);
}

fn ext2_add(a: vec4<u32>, b: vec4<u32>) -> vec4<u32> {
    let r0: vec2<u32> = fp61_add(a.xy, b.xy);
    let r1: vec2<u32> = fp61_add(a.zw, b.zw);
    return vec4<u32>(r0.x, r0.y, r1.x, r1.y);
}

fn ext2_sub(a: vec4<u32>, b: vec4<u32>) -> vec4<u32> {
    let r0: vec2<u32> = fp61_sub(a.xy, b.xy);
    let r1: vec2<u32> = fp61_sub(a.zw, b.zw);
    return vec4<u32>(r0.x, r0.y, r1.x, r1.y);
}

fn ext2_mul(a: vec4<u32>, b: vec4<u32>) -> vec4<u32> {
    let ac: vec2<u32> = fp61_mul(a.xy, b.xy);
    let bd: vec2<u32> = fp61_mul(a.zw, b.zw);
    let ad: vec2<u32> = fp61_mul(a.xy, b.zw);
    let bc: vec2<u32> = fp61_mul(a.zw, b.xy);
    let r0: vec2<u32> = fp61_sub(ac, bd);
    let r1: vec2<u32> = fp61_add(ad, bc);
    return vec4<u32>(r0.x, r0.y, r1.x, r1.y);
}

fn reduce_step(lid: u32, stride: u32) {
    if (lid < stride) {
        let src: u32 = lid + stride;
        wg_ev0[lid] = ext2_add(wg_ev0[lid], wg_ev0[src]);
        wg_ev1[lid] = ext2_add(wg_ev1[lid], wg_ev1[src]);
        wg_ev2[lid] = ext2_add(wg_ev2[lid], wg_ev2[src]);
        wg_ev3[lid] = ext2_add(wg_ev3[lid], wg_ev3[src]);
    }
}

@compute @workgroup_size(64, 1, 1)
fn main(
    @builtin(local_invocation_id) local_id: vec3<u32>,
    @builtin(workgroup_id) group_id: vec3<u32>,
    @builtin(global_invocation_id) global_id: vec3<u32>,
) {
    let lid: u32 = local_id.x;
    let gid: u32 = global_id.x;

    var ev0: vec4<u32> = vec4<u32>(0u, 0u, 0u, 0u);
    var ev1: vec4<u32> = vec4<u32>(0u, 0u, 0u, 0u);
    var ev2: vec4<u32> = vec4<u32>(0u, 0u, 0u, 0u);
    var ev3: vec4<u32> = vec4<u32>(0u, 0u, 0u, 0u);

    if (gid < cfg.half_len) {
        let i0: u32 = gid;
        let i1: u32 = gid + cfg.half_len;
        let a0: vec4<u32> = poly_a[i0];
        let a1: vec4<u32> = poly_a[i1];
        let b0: vec4<u32> = poly_b[i0];
        let b1: vec4<u32> = poly_b[i1];
        let da: vec4<u32> = ext2_sub(a1, a0);
        let db: vec4<u32> = ext2_sub(b1, b0);

        ev0 = ext2_mul(a0, b0);
        ev1 = ext2_mul(a1, b1);
        let a2: vec4<u32> = ext2_add(a1, da);
        let b2: vec4<u32> = ext2_add(b1, db);
        ev2 = ext2_mul(a2, b2);
        let a3: vec4<u32> = ext2_add(a2, da);
        let b3: vec4<u32> = ext2_add(b2, db);
        ev3 = ext2_mul(a3, b3);
    }

    wg_ev0[lid] = ev0;
    wg_ev1[lid] = ev1;
    wg_ev2[lid] = ev2;
    wg_ev3[lid] = ev3;
    workgroupBarrier();

    reduce_step(lid, 32u);
    workgroupBarrier();
    reduce_step(lid, 16u);
    workgroupBarrier();
    reduce_step(lid, 8u);
    workgroupBarrier();
    reduce_step(lid, 4u);
    workgroupBarrier();
    reduce_step(lid, 2u);
    workgroupBarrier();
    reduce_step(lid, 1u);
    workgroupBarrier();

    if (lid == 0u) {
        var r0: vec4<u32> = wg_ev0[0u];
        var r1: vec4<u32> = wg_ev1[0u];
        var r2: vec4<u32> = wg_ev2[0u];
        var r3: vec4<u32> = wg_ev3[0u];
        if ((cfg.mask_flag != 0u) && (group_id.x == 0u)) {
            let mb: u32 = cfg.round_idx * 4u;
            r0 = ext2_add(r0, ext2_mul(cfg.rho, mask_evals[mb]));
            r1 = ext2_add(r1, ext2_mul(cfg.rho, mask_evals[mb + 1u]));
            r2 = ext2_add(r2, ext2_mul(cfg.rho, mask_evals[mb + 2u]));
            r3 = ext2_add(r3, ext2_mul(cfg.rho, mask_evals[mb + 3u]));
        }
        let dst: u32 = group_id.x * 4u;
        out_round_evals[dst] = r0;
        out_round_evals[dst + 1u] = r1;
        out_round_evals[dst + 2u] = r2;
        out_round_evals[dst + 3u] = r3;
    }
}
