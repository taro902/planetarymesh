struct Fp61 {
    lo: u32,
    hi: u32,
}

struct Fp61Ext2 {
    c0: Fp61,
    c1: Fp61,
}

struct NttConfig {
    n: u32,
    stage_half: u32,
    stage_stride: u32,
    twiddle_offset: u32,
}

@group(0) @binding(0) var<uniform> cfg: NttConfig;
@group(0) @binding(1) var<storage, read> twiddles: array<u32>;

@group(1) @binding(0) var<storage, read_write> data: array<u32>;
@group(1) @binding(1) var<storage, read_write> ntt_stats: array<u32>;

const MASK31: u32 = 0x7FFFFFFFu;
const MASK30: u32 = 0x3FFFFFFFu;
const MASK16: u32 = 0xFFFFu;
const MASK15: u32 = 0x7FFFu;
const MASK13: u32 = 0x1FFFu;

fn fp61_norm(lo: u32, hi: u32) -> Fp61 {
    if (lo == MASK31 && hi == MASK30) {
        return Fp61(0u, 0u);
    }
    return Fp61(lo, hi);
}

fn fp61_add(a: Fp61, b: Fp61) -> Fp61 {
    let s_lo: u32 = a.lo + b.lo;
    let carry: u32 = s_lo >> 31u;
    let r_lo: u32 = s_lo & MASK31;
    let s_hi: u32 = a.hi + b.hi + carry;
    let fold: u32 = s_hi >> 30u;
    let r_hi: u32 = s_hi & MASK30;
    let s_lo2: u32 = r_lo + fold;
    let carry2: u32 = s_lo2 >> 31u;
    let f_lo: u32 = s_lo2 & MASK31;
    let f_hi: u32 = r_hi + carry2;
    return fp61_norm(f_lo, f_hi);
}

fn fp61_neg(a: Fp61) -> Fp61 {
    if (a.lo == 0u && a.hi == 0u) {
        return Fp61(0u, 0u);
    }
    return Fp61(MASK31 - a.lo, MASK30 - a.hi);
}

fn fp61_sub(a: Fp61, b: Fp61) -> Fp61 {
    return fp61_add(a, fp61_neg(b));
}

fn fp61_mul(a: Fp61, b: Fp61) -> Fp61 {
    let a0: u32 = a.lo & MASK16;
    let a1: u32 = (a.lo >> 16u) | ((a.hi & 1u) << 15u);
    let a2: u32 = (a.hi >> 1u) & MASK16;
    let a3: u32 = a.hi >> 17u;

    let b0: u32 = b.lo & MASK16;
    let b1: u32 = (b.lo >> 16u) | ((b.hi & 1u) << 15u);
    let b2: u32 = (b.hi >> 1u) & MASK16;
    let b3: u32 = b.hi >> 17u;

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

    let lo: u32 = r0 | ((r1 & MASK15) << 16u);
    let hi: u32 = (r1 >> 15u) | (r2 << 1u) | (r3 << 17u);
    if (top2 != 0u) {
        return fp61_norm(lo + top2, hi);
    }
    return fp61_norm(lo, hi);
}

fn ext2_add(a: Fp61Ext2, b: Fp61Ext2) -> Fp61Ext2 {
    return Fp61Ext2(fp61_add(a.c0, b.c0), fp61_add(a.c1, b.c1));
}

fn ext2_sub(a: Fp61Ext2, b: Fp61Ext2) -> Fp61Ext2 {
    return Fp61Ext2(fp61_sub(a.c0, b.c0), fp61_sub(a.c1, b.c1));
}

fn ext2_mul(a: Fp61Ext2, b: Fp61Ext2) -> Fp61Ext2 {
    let ac: Fp61 = fp61_mul(a.c0, b.c0);
    let bd: Fp61 = fp61_mul(a.c1, b.c1);
    let ad: Fp61 = fp61_mul(a.c0, b.c1);
    let bc: Fp61 = fp61_mul(a.c1, b.c0);
    return Fp61Ext2(fp61_sub(ac, bd), fp61_add(ad, bc));
}

@compute @workgroup_size(64, 1, 1)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let gid: u32 = global_id.x;
    let half_n: u32 = cfg.n >> 1u;
    if (gid >= half_n || cfg.stage_half == 0u) {
        return;
    }
    let block: u32 = gid / cfg.stage_half;
    let j: u32 = gid - block * cfg.stage_half;
    let idx_u: u32 = block * cfg.stage_stride + j;
    let idx_v: u32 = idx_u + cfg.stage_half;

    let tw_base: u32 = (cfg.twiddle_offset + j) * 4u;
    let w: Fp61Ext2 = Fp61Ext2(
        Fp61(twiddles[tw_base], twiddles[tw_base + 1u]),
        Fp61(twiddles[tw_base + 2u], twiddles[tw_base + 3u]),
    );

    let u_base: u32 = idx_u * 4u;
    let v_base: u32 = idx_v * 4u;
    let u: Fp61Ext2 = Fp61Ext2(
        Fp61(data[u_base], data[u_base + 1u]),
        Fp61(data[u_base + 2u], data[u_base + 3u]),
    );
    let v: Fp61Ext2 = Fp61Ext2(
        Fp61(data[v_base], data[v_base + 1u]),
        Fp61(data[v_base + 2u], data[v_base + 3u]),
    );

    let t: Fp61Ext2 = ext2_mul(w, v);
    let out_u: Fp61Ext2 = ext2_add(u, t);
    let out_v: Fp61Ext2 = ext2_sub(u, t);

    data[u_base] = out_u.c0.lo;
    data[u_base + 1u] = out_u.c0.hi;
    data[u_base + 2u] = out_u.c1.lo;
    data[u_base + 3u] = out_u.c1.hi;

    data[v_base] = out_v.c0.lo;
    data[v_base + 1u] = out_v.c0.hi;
    data[v_base + 2u] = out_v.c1.lo;
    data[v_base + 3u] = out_v.c1.hi;

    if (gid == 0u) {
        ntt_stats[0] = cfg.n;
        ntt_stats[1] = cfg.stage_half;
        ntt_stats[2] = cfg.stage_stride;
        ntt_stats[3] = 2u;
    }
}