pub const KANI_MASK31: u32 = 0x7FFF_FFFF;
pub const KANI_MASK30: u32 = 0x3FFF_FFFF;
pub const KANI_P61: u64 = (1u64 << 61) - 1;

pub fn kani_fp61_norm(lo: u32, hi: u32) -> (u32, u32) {
    if lo == KANI_MASK31 && hi == KANI_MASK30 {
        (0, 0)
    } else {
        (lo, hi)
    }
}

pub fn kani_fp61_add(a: (u32, u32), b: (u32, u32)) -> (u32, u32) {
    let s_lo = a.0 + b.0;
    let carry = s_lo >> 31;
    let r_lo = s_lo & KANI_MASK31;
    let s_hi = a.1 + b.1 + carry;
    let fold = s_hi >> 30;
    let r_hi = s_hi & KANI_MASK30;
    let s_lo2 = r_lo + fold;
    let carry2 = s_lo2 >> 31;
    let f_lo = s_lo2 & KANI_MASK31;
    let f_hi = r_hi + carry2;
    kani_fp61_norm(f_lo, f_hi)
}

pub fn kani_fp61_sub(a: (u32, u32), b: (u32, u32)) -> (u32, u32) {
    if b.0 == 0 && b.1 == 0 {
        a
    } else {
        let nb = (KANI_MASK31 - b.0, KANI_MASK30 - b.1);
        kani_fp61_add(a, nb)
    }
}

#[kani::proof]
fn proof_ntt_dispatch_workgroups_and_butterfly_indices() {
    let log_n: u32 = u32::from(kani::any::<u8>() % 14) + 1;
    let n: u32 = 1u32 << log_n;
    let half: u32 = n >> 1;
    let wg: u32 = half.div_ceil(64);
    assert!(wg >= 1 && wg <= 65_535);

    let staging_bytes: u64 = u64::from(n) * 32;
    assert!(staging_bytes <= 134_217_728);

    let stage: u32 = u32::from(kani::any::<u8>()) % log_n;
    let stage_half: u32 = 1u32 << stage;
    let stage_stride: u32 = stage_half << 1;
    let gid: u32 = u32::from(kani::any::<u16>()) & (half - 1);
    let block: u32 = gid >> stage;
    let j: u32 = gid & (stage_half - 1);
    let idx_u: u32 = block * stage_stride + j;
    let idx_v: u32 = idx_u + stage_half;
    assert!(idx_u < idx_v);
    assert!(idx_v < n);
}

#[kani::proof]
fn proof_sumcheck_deg4_dispatch_and_staging_bounds() {
    let log_n: u32 = u32::from(kani::any::<u8>() % 14) + 1;
    let table_len: u32 = 1u32 << log_n;
    let half_len: u32 = table_len >> 1;
    let wg: u32 = half_len.div_ceil(64);
    assert!(wg >= 1 && wg <= 65_535);

    let tables_bytes: u64 = 4u64 * u64::from(table_len) * 16u64;
    let eval_bytes: u64 = u64::from(wg) * 5u64 * 16u64;
    assert!(tables_bytes + eval_bytes <= 134_217_728);

    let wg_shared_bytes: u32 = 64 * 5 * 4 * 4;
    assert!(wg_shared_bytes <= 16_384);
}

#[kani::proof]
fn proof_merkle_batch_dispatch_bounds() {
    let log_leaves: u32 = u32::from(kani::any::<u8>() % 20) + 1;
    let leaves: u32 = 1u32 << log_leaves;
    let pairs: u32 = leaves >> 1;
    let wg: u32 = pairs.div_ceil(64);
    assert!(wg >= 1 && wg <= 65_535);

    let total_nodes: u64 = (u64::from(leaves) * 2u64) - 1u64;
    let buffer_bytes: u64 = total_nodes * 32u64;
    assert!(buffer_bytes <= 134_217_728);
}

#[kani::proof]
fn proof_fp61_limb_canonical_add_and_sub_exact() {
    let a = kani_fp61_norm(kani::any::<u32>() & KANI_MASK31, kani::any::<u32>() & KANI_MASK30);
    let b = kani_fp61_norm(kani::any::<u32>() & KANI_MASK31, kani::any::<u32>() & KANI_MASK30);

    let av: u64 = u64::from(a.0) | (u64::from(a.1) << 31);
    let bv: u64 = u64::from(b.0) | (u64::from(b.1) << 31);
    assert!(av < KANI_P61 && bv < KANI_P61);

    let s = kani_fp61_add(a, b);
    assert!(s.0 <= KANI_MASK31 && s.1 <= KANI_MASK30);
    assert!(!(s.0 == KANI_MASK31 && s.1 == KANI_MASK30));
    let sv: u64 = u64::from(s.0) | (u64::from(s.1) << 31);
    let raw_sum = av + bv;
    let exp_sum = if raw_sum >= KANI_P61 { raw_sum - KANI_P61 } else { raw_sum };
    assert!(sv == exp_sum);

    let d = kani_fp61_sub(a, b);
    assert!(d.0 <= KANI_MASK31 && d.1 <= KANI_MASK30);
    assert!(!(d.0 == KANI_MASK31 && d.1 == KANI_MASK30));
    let dv: u64 = u64::from(d.0) | (u64::from(d.1) << 31);
    let exp_diff = if av >= bv { av - bv } else { av + KANI_P61 - bv };
    assert!(dv == exp_diff);
}

#[kani::proof]
fn proof_fp61_16bit_split_repack_bijection() {
    let x = kani_fp61_norm(kani::any::<u32>() & KANI_MASK31, kani::any::<u32>() & KANI_MASK30);
    let a0 = x.0 & 0xFFFF;
    let a1 = (x.0 >> 16) | ((x.1 & 1) << 15);
    let a2 = (x.1 >> 1) & 0xFFFF;
    let a3 = x.1 >> 17;

    assert!(a0 < 65_536 && a1 < 65_536 && a2 < 65_536 && a3 < 8_192);
    let r_lo = a0 | ((a1 & 0x7FFF) << 16);
    let r_hi = (a1 >> 15) | (a2 << 1) | (a3 << 17);
    assert!(r_lo == x.0 && r_hi == x.1);

    let v_limb: u64 = u64::from(x.0) | (u64::from(x.1) << 31);
    let v_quad: u64 = u64::from(a0)
        | (u64::from(a1) << 16)
        | (u64::from(a2) << 32)
        | (u64::from(a3) << 48);
    assert!(v_limb == v_quad);
}

#[kani::proof]
fn proof_sab_cl18_alignment_and_boundaries() {
    let cl18_off: usize = 2_304;
    let cl18_base: usize = 576;
    assert!((cl18_off & 127) == 0);
    assert!(cl18_base * 4 == cl18_off);
    assert!(cl18_off == 2_176 + 128);
    assert!(cl18_off + 128 == 2_432);
}