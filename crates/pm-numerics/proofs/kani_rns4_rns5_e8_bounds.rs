use crate::adaptive_rns_4_5::{
    M4_HALF, M5_HALF, RNS4_MAX_K_INT4, RNS4_MAX_K_INT8, RNS5_MAX_K_FP16_MANTISSA,
    RnsBaseTier, decompose_rns4, decompose_rns5, reconstruct_rns4_i64, reconstruct_rns5_i64,
    select_exact_rns_tier,
};
use crate::fwht_e8_ef21_compressor::{E8_DIM, Q824_ONE, is_valid_e8_point_q824, nearest_e8_q824};
use crate::online_flash_attention_q824::{SuperAcc72, eval_exp2_nonpositive_q824};

#[kani::proof]
fn proof_rns4_rns5_tier_ceilings_never_overflow() {
    assert_eq!(select_exact_rns_tier(128, 128, RNS4_MAX_K_INT8), RnsBaseTier::Rns4Vec4);
    assert_eq!(select_exact_rns_tier(8, 8, RNS4_MAX_K_INT4), RnsBaseTier::Rns4Vec4);
    assert_eq!(
        select_exact_rns_tier(2047, 2047, RNS5_MAX_K_FP16_MANTISSA),
        RnsBaseTier::Rns5Fast
    );
}

#[kani::proof]
fn proof_rns4_decompose_reconstruct_bijection() {
    let v: i64 = kani::any();
    if !((v >= -4096 && v <= 4096) || (v >= M4_HALF - 4096 && v <= M4_HALF) || (v >= -M4_HALF && v <= -M4_HALF + 4096)) { return; }
    if let Some(res) = decompose_rns4(v) {
        assert_eq!(reconstruct_rns4_i64(res), Some(v));
    } else {
        assert!(core::hint::black_box(false));
    }
}

#[kani::proof]
fn proof_rns5_decompose_reconstruct_bijection() {
    let v: i64 = kani::any();
    if !((v >= -4096 && v <= 4096) || (v >= M5_HALF - 4096 && v <= M5_HALF) || (v >= -M5_HALF && v <= -M5_HALF + 4096)) { return; }
    if let Some(res) = decompose_rns5(v) {
        assert_eq!(reconstruct_rns5_i64(res), Some(v));
    } else {
        assert!(core::hint::black_box(false));
    }
}

#[kani::proof]
fn proof_exp2_nonpositive_q824_bounded_zero_to_one() {
    let u: i64 = kani::any();
    if !(u <= 0 && u >= -(32 * Q824_ONE)) { return; }
    let w = eval_exp2_nonpositive_q824(u);
    assert!(w >= 0 && w <= Q824_ONE);
}

#[kani::proof]
fn proof_superacc72_commutative_and_associative() {
    let a: i64 = kani::any();
    let b: i64 = kani::any();
    let c: i64 = kani::any();
    let sa = SuperAcc72::from_i64(a);
    let sb = SuperAcc72::from_i64(b);
    let sc = SuperAcc72::from_i64(c);
    assert_eq!(sa.add(sb), sb.add(sa));
    assert_eq!(sa.add(sb).add(sc), sa.add(sb.add(sc)));
}

#[kani::proof]
fn proof_e8_conway_sloane_always_emits_valid_lattice_point() {
    let mut v = [0i64; E8_DIM];
    let mut idx = 0usize;
    while idx < E8_DIM {
        let raw: i32 = kani::any();
        if !(raw >= -(4 * (Q824_ONE as i32)) && raw <= (4 * (Q824_ONE as i32))) { return; }
        v[idx] = raw as i64;
        idx += 1;
    }
    let pt = nearest_e8_q824(v);
    assert!(is_valid_e8_point_q824(pt));
}