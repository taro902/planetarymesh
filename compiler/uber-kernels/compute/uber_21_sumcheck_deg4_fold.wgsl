struct Fp61 {
    lo: u32,
    hi: u32,
}

struct Fp61Ext2 {
    c0: Fp61,
    c1: Fp61,
}

struct SumCheckConfig {
    half_len: u32,
    mode: u32,
    r_c0_lo: u32,
    r_c0_hi: u32,
    r_c1_lo: u32,
    r_c1_hi: u32,
    round_idx: u32,
    pad0: u32,
}

@group(0) @binding(0) var<uniform> cfg: SumCheckConfig;
@group(0) @binding(1) var<storage, read> poly_a: array<u32>;
@group(0) @binding(2) var<storage, read> poly_b: array<u32>;
@group(0) @binding(3) var<storage, read> poly_c: array<u32>;
@group(0) @binding(4) var<storage, read> poly_d: array<u32>;

@group(1) @binding(0) var<storage, read_write> out_evals: array<u32>;
@group(1) @binding(1) var<storage, read_write> out_folded: array<u32>;

var<workgroup> wg_acc: array<u32, 1280>;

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

fn ext2_zero() -> Fp61Ext2 {
    return Fp61Ext2(Fp61(0u, 0u), Fp61(0u, 0u));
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

fn load_wg_ext2(slot: u32) -> Fp61Ext2 {
    return Fp61Ext2(
        Fp61(wg_acc[slot], wg_acc[slot + 1u]),
        Fp61(wg_acc[slot + 2u], wg_acc[slot + 3u]),
    );
}

fn store_wg_ext2(slot: u32, v: Fp61Ext2) {
    wg_acc[slot] = v.c0.lo;
    wg_acc[slot + 1u] = v.c0.hi;
    wg_acc[slot + 2u] = v.c1.lo;
    wg_acc[slot + 3u] = v.c1.hi;
}

fn reduce_step(lid: u32, stride: u32) {
    if (lid < stride) {
        let dst_base: u32 = lid * 20u;
        let src_base: u32 = (lid + stride) * 20u;
        for (var k: u32 = 0u; k < 5u; k = k + 1u) {
            let off: u32 = k * 4u;
            let sum_v: Fp61Ext2 = ext2_add(
                load_wg_ext2(dst_base + off),
                load_wg_ext2(src_base + off),
            );
            store_wg_ext2(dst_base + off, sum_v);
        }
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

    if (cfg.mode == 0u) {
        let my_base: u32 = lid * 20u;
        if (gid < cfg.half_len) {
            let i0: u32 = (gid * 2u) * 4u;
            let i1: u32 = (gid * 2u + 1u) * 4u;
            var ta: Fp61Ext2 = Fp61Ext2(Fp61(poly_a[i0], poly_a[i0 + 1u]), Fp61(poly_a[i0 + 2u], poly_a[i0 + 3u]));
            var tb: Fp61Ext2 = Fp61Ext2(Fp61(poly_b[i0], poly_b[i0 + 1u]), Fp61(poly_b[i0 + 2u], poly_b[i0 + 3u]));
            var tc: Fp61Ext2 = Fp61Ext2(Fp61(poly_c[i0], poly_c[i0 + 1u]), Fp61(poly_c[i0 + 2u], poly_c[i0 + 3u]));
            var td: Fp61Ext2 = Fp61Ext2(Fp61(poly_d[i0], poly_d[i0 + 1u]), Fp61(poly_d[i0 + 2u], poly_d[i0 + 3u]));

            let a1: Fp61Ext2 = Fp61Ext2(Fp61(poly_a[i1], poly_a[i1 + 1u]), Fp61(poly_a[i1 + 2u], poly_a[i1 + 3u]));
            let b1: Fp61Ext2 = Fp61Ext2(Fp61(poly_b[i1], poly_b[i1 + 1u]), Fp61(poly_b[i1 + 2u], poly_b[i1 + 3u]));
            let c1: Fp61Ext2 = Fp61Ext2(Fp61(poly_c[i1], poly_c[i1 + 1u]), Fp61(poly_c[i1 + 2u], poly_c[i1 + 3u]));
            let d1: Fp61Ext2 = Fp61Ext2(Fp61(poly_d[i1], poly_d[i1 + 1u]), Fp61(poly_d[i1 + 2u], poly_d[i1 + 3u]));

            let da: Fp61Ext2 = ext2_sub(a1, ta);
            let db: Fp61Ext2 = ext2_sub(b1, tb);
            let dc: Fp61Ext2 = ext2_sub(c1, tc);
            let dd: Fp61Ext2 = ext2_sub(d1, td);

            for (var k: u32 = 0u; k < 5u; k = k + 1u) {
                let prod: Fp61Ext2 = ext2_mul(ext2_mul(ta, tb), ext2_mul(tc, td));
                store_wg_ext2(my_base + k * 4u, prod);
                ta = ext2_add(ta, da);
                tb = ext2_add(tb, db);
                tc = ext2_add(tc, dc);
                td = ext2_add(td, dd);
            }
        } else {
            let z: Fp61Ext2 = ext2_zero();
            for (var k: u32 = 0u; k < 5u; k = k + 1u) {
                store_wg_ext2(my_base + k * 4u, z);
            }
        }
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
            let out_base: u32 = group_id.x * 20u;
            for (var w: u32 = 0u; w < 20u; w = w + 1u) {
                out_evals[out_base + w] = wg_acc[w];
            }
        }
    } else {
        if (gid >= cfg.half_len) {
            return;
        }
        let r: Fp61Ext2 = Fp61Ext2(
            Fp61(cfg.r_c0_lo, cfg.r_c0_hi),
            Fp61(cfg.r_c1_lo, cfg.r_c1_hi),
        );
        let i0: u32 = (gid * 2u) * 4u;
        let i1: u32 = (gid * 2u + 1u) * 4u;
        let lo_v: Fp61Ext2 = Fp61Ext2(
            Fp61(poly_a[i0], poly_a[i0 + 1u]),
            Fp61(poly_a[i0 + 2u], poly_a[i0 + 3u]),
        );
        let hi_v: Fp61Ext2 = Fp61Ext2(
            Fp61(poly_a[i1], poly_a[i1 + 1u]),
            Fp61(poly_a[i1 + 2u], poly_a[i1 + 3u]),
        );
        let folded: Fp61Ext2 = ext2_add(lo_v, ext2_mul(r, ext2_sub(hi_v, lo_v)));
        let dst: u32 = gid * 4u;
        out_folded[dst] = folded.c0.lo;
        out_folded[dst + 1u] = folded.c0.hi;
        out_folded[dst + 2u] = folded.c1.lo;
        out_folded[dst + 3u] = folded.c1.hi;
    }
}