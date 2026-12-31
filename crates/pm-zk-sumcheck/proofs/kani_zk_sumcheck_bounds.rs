use crate::MAX_WIRE_PAYLOAD_BYTES;
use crate::field_ext2::{Ext2, INV_2_M61, INV_4_M61, P61, m61_mul};
use crate::folding_hypernova::Bisection16State;
use crate::multilinear_sumcheck::eval_deg2_from_012;
use crate::{MAX_ZK_SUMCHECK_VARS, MIN_SOUNDNESS_BITS_AT_V20, SeparableMaskPoly, SoundnessBudget};

#[kani::proof]
fn proof_m61_inv_constants_exact() {
    assert_eq!(m61_mul(2, INV_2_M61), 1);
    assert_eq!(m61_mul(4, INV_4_M61), 1);
}

#[kani::proof]
fn proof_ext2_karatsuba_matches_schoolbook_and_sqr() {
    let vals: [u64; 6] = [0, 1, 2, 7, P61 - 2, P61 - 1];
    let i0: usize = kani::any();
    let i1: usize = kani::any();
    let i2: usize = kani::any();
    let i3: usize = kani::any();
    if !(i0 < 6 && i1 < 6 && i2 < 6 && i3 < 6) {
        return;
    }
    let a0 = vals[i0];
    let a1 = vals[i1];
    let b0 = vals[i2];
    let b1 = vals[i3];
    let a = Ext2::new(a0, a1);
    let b = Ext2::new(b0, b1);
    let prod = a.mul(b);
    let direct_c0 = crate::field_ext2::m61_sub(m61_mul(a0, b0), m61_mul(a1, b1));
    let direct_c1 = crate::field_ext2::m61_add(m61_mul(a0, b1), m61_mul(a1, b0));
    kani::assert(prod.c0 == direct_c0, "karatsuba c0 matches schoolbook");
    kani::assert(prod.c1 == direct_c1, "karatsuba c1 matches schoolbook");
    kani::assert(a.sqr() == a.mul(a), "ext2 sqr matches mul");
}

#[kani::proof]
fn proof_sumcheck_wire_size_bounded_for_up_to_2pow34() {
    let num_rounds: usize = kani::any();
    if !(num_rounds <= 34) {
        return;
    }
    let wire_bytes = num_rounds * 32 + 32;
    assert!(wire_bytes <= MAX_WIRE_PAYLOAD_BYTES);
}

#[kani::proof]
fn proof_deg2_lagrange_interpolation_exact_at_0_1_2() {
    let y0 = Ext2::new(kani::any::<u64>() % P61, kani::any::<u64>() % P61);
    let y1 = Ext2::new(kani::any::<u64>() % P61, kani::any::<u64>() % P61);
    let y2 = Ext2::new(kani::any::<u64>() % P61, kani::any::<u64>() % P61);
    assert_eq!(eval_deg2_from_012(y0, y1, y2, Ext2::ZERO), y0);
    assert_eq!(eval_deg2_from_012(y0, y1, y2, Ext2::ONE), y1);
    assert_eq!(eval_deg2_from_012(y0, y1, y2, Ext2::from_base(2)), y2);
}

#[kani::proof]
#[kani::unwind(8)]
fn proof_bisection_16ary_2pow20_terminates_in_5_rounds() {
    let ops: u64 = kani::any();
    if !(ops >= 1 && ops <= (1u64 << 20)) {
        return;
    }
    assert!(Bisection16State::max_rounds_for_ops(ops) <= 5);
}

#[kani::proof]
fn proof_zk_soundness_budget_v1_to_v20() {
    let v: usize = usize::from(kani::any::<u8>() & 31);
    let p_sq = (P61 as u128) * (P61 as u128);
    if v >= 1 && v <= MAX_ZK_SUMCHECK_VARS {
        let Ok(budget) = SoundnessBudget::for_vars(v) else {
            kani::assert(false, "valid v must pass soundness budget");
            return;
        };
        let lhs = (1u128 + 3u128 * (v as u128)) * (1u128 << 100);
        assert!(lhs < p_sq);
        assert!(budget.soundness_bits >= MIN_SOUNDNESS_BITS_AT_V20);
    } else {
        assert!(SoundnessBudget::for_vars(v).is_err());
    }
}

#[kani::proof]
#[kani::unwind(5)]
#[kani::solver(cadical)]
fn proof_zk_mask_round_sum_consistency() {
    let any_limb = || -> u64 { u64::from(kani::any::<u16>()) };
    let a0 = Ext2::new(any_limb(), any_limb());
    let c0 = [
        Ext2::new(any_limb(), any_limb()),
        Ext2::new(any_limb(), any_limb()),
        Ext2::new(any_limb(), any_limb()),
    ];
    let c1 = [
        Ext2::new(any_limb(), any_limb()),
        Ext2::new(any_limb(), any_limb()),
        Ext2::new(any_limb(), any_limb()),
    ];
    let Ok(checked) = SeparableMaskPoly::<2>::from_parts(2, a0, [c0, c1]) else {
        kani::assert(false, "canonical corners must build mask");
        return;
    };
    assert!(checked.num_vars == 2);
    let mask = SeparableMaskPoly::<2> {
        num_vars: 2,
        a0: checked.a0,
        coeffs: checked.coeffs,
    };
    let g_sum = mask.hypercube_sum();
    let Ok(g0) = mask.round_poly(0, &[]) else {
        kani::assert(false, "round 0 must succeed");
        return;
    };
    assert!(g0.eval(Ext2::ZERO).add(g0.eval(Ext2::ONE)) == g_sum);
    let r0 = Ext2::new(1u64 << 60, 0);
    let Ok(g1) = mask.round_poly(1, &[r0]) else {
        kani::assert(false, "round 1 must succeed");
        return;
    };
    assert!(g1.eval(Ext2::ZERO).add(g1.eval(Ext2::ONE)) == g0.eval(r0));
    let r1 = Ext2::new(0, 1u64 << 59);
    let Ok(g_eval) = mask.eval(&[r0, r1]) else {
        kani::assert(false, "final eval must succeed");
        return;
    };
    assert!(g1.eval(r1) == g_eval);
}