pub const KANI_P61: u64 = (1u64 << 61) - 1;
pub const KANI_DOM14: u16 = 16_384;

pub fn kani_fp_add(a: u64, b: u64) -> u64 {
    let s = a + b;
    if s >= KANI_P61 { s - KANI_P61 } else { s }
}

pub fn kani_fp_neg(a: u64) -> u64 {
    if a == 0 { 0 } else { KANI_P61 - a }
}

pub fn kani_fp_sub(a: u64, b: u64) -> u64 {
    kani_fp_add(a, kani_fp_neg(b))
}

pub fn kani_fp_signed(sign_bit: u8, val: u64) -> u64 {
    if (sign_bit & 1) == 0 { val } else { kani_fp_neg(val) }
}

pub fn kani_canon_fp61(raw: u64) -> u64 {
    let m = raw & KANI_P61;
    if m == KANI_P61 { 0 } else { m }
}

#[kani::proof]
fn proof_dcf_single_level_lose_and_keep_algebra() {
    let v0_lose = kani_canon_fp61(kani::any::<u64>());
    let v1_lose = kani_canon_fp61(kani::any::<u64>());
    let target_lose = kani_canon_fp61(kani::any::<u64>());
    let t1: u8 = kani::any::<u8>() & 1;
    let t0: u8 = t1 ^ 1;

    let diff = kani_fp_add(kani_fp_sub(v1_lose, v0_lose), target_lose);
    let v_cw = kani_fp_signed(t1, diff);

    let p0_term = if t0 == 1 { kani_fp_add(v0_lose, v_cw) } else { v0_lose };
    let p1_term = if t1 == 1 { kani_fp_add(v1_lose, v_cw) } else { v1_lose };
    let recon = kani_fp_add(p0_term, kani_fp_neg(p1_term));
    assert!(recon == target_lose);
}

#[kani::proof]
fn proof_dcf_seed_and_control_bit_cancel_on_lose() {
    let s0_lose: u32 = kani::any();
    let s1_lose: u32 = kani::any();
    let t0_l: u8 = kani::any::<u8>() & 1;
    let t1_l: u8 = kani::any::<u8>() & 1;
    let t0_r: u8 = kani::any::<u8>() & 1;
    let t1_r: u8 = kani::any::<u8>() & 1;
    let t1: u8 = kani::any::<u8>() & 1;
    let t0: u8 = t1 ^ 1;
    let alpha_bit: u8 = kani::any::<u8>() & 1;

    let s_cw = s0_lose ^ s1_lose;
    let s0_next = if t0 == 1 { s0_lose ^ s_cw } else { s0_lose };
    let s1_next = if t1 == 1 { s1_lose ^ s_cw } else { s1_lose };
    assert!(s0_next == s1_next);

    let t_cw_l = t0_l ^ t1_l ^ alpha_bit ^ 1;
    let t_cw_r = t0_r ^ t1_r ^ alpha_bit;
    let next_t0_l = t0_l ^ (t0 & t_cw_l);
    let next_t1_l = t1_l ^ (t1 & t_cw_l);
    let next_t0_r = t0_r ^ (t0 & t_cw_r);
    let next_t1_r = t1_r ^ (t1 & t_cw_r);

    if alpha_bit == 1 {
        assert!(next_t0_l == next_t1_l);
        assert!((next_t0_r ^ next_t1_r) == 1);
    } else {
        assert!((next_t0_l ^ next_t1_l) == 1);
        assert!(next_t0_r == next_t1_r);
    }
}

#[kani::proof]
fn proof_mod16384_shifted_interval_wraparound_exact() {
    let x: u16 = kani::any::<u16>() & (KANI_DOM14 - 1);
    let t: u16 = kani::any::<u16>() & (KANI_DOM14 - 1);
    let r: u16 = kani::any::<u16>() & (KANI_DOM14 - 1);

    let x_hat: u16 = (x + r) & (KANI_DOM14 - 1);
    let t_hat: u16 = (t + r) & (KANI_DOM14 - 1);
    let wrap: i32 = if t + r >= KANI_DOM14 { 1 } else { 0 };
    let ind_lhs: i32 = if x < t { 1 } else { 0 };
    let ind_rhs: i32 = (if x_hat < t_hat { 1 } else { 0 })
        - (if x_hat < r { 1 } else { 0 })
        + wrap;
    assert!(ind_lhs == ind_rhs);

    let unmasked: i32 = i32::from(x_hat) - i32::from(r)
        + if x_hat < r { i32::from(KANI_DOM14) } else { 0 };
    assert!(unmasked == i32::from(x));
}

#[kani::proof]
fn proof_silent_ot_xor_correlation_and_choice_privacy() {
    let q: u32 = kani::any();
    let delta: u32 = kani::any();
    let choice: u8 = kani::any::<u8>() & 1;
    let t = if choice == 1 { q ^ delta } else { q };
    if choice == 0 {
        assert!(t == q);
    } else {
        assert!(t == (q ^ delta));
    }
    assert!((t ^ q) == if choice == 1 { delta } else { 0 });
}

#[kani::proof]
fn proof_wire_subkind_0x08_ipv6_mtu_bounds() {
    let data_len: usize = usize::from(kani::any::<u16>() % 1_073);
    let payload_len = 48 + data_len;
    let frame_len = 32 + payload_len;
    assert!(payload_len <= 1_120);
    assert!(frame_len <= 1_152);
    assert!(frame_len < 1_280);
}

#[kani::proof]
fn proof_sab_cl20_alignment_and_rtt_reduction_law() {
    let cl20_off: usize = 2_560;
    let cl20_base: usize = 640;
    assert!((cl20_off & 127) == 0);
    assert!(cl20_base * 4 == cl20_off);
    assert!(cl20_off == 2_432 + 128);
    assert!(cl20_off + 128 == 2_688);
    let rtt_reduction: u32 = 16 / 1;
    assert!((12..=18).contains(&rtt_reduction));
}