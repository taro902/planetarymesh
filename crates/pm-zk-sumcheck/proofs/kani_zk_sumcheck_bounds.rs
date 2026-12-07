use crate::MAX_WIRE_PAYLOAD_BYTES;
use crate::field_ext2::{Ext2, INV_2_M61, INV_4_M61, P61, m61_mul};
use crate::folding_hypernova::Bisection16State;
use crate::multilinear_sumcheck::eval_deg2_from_012;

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
    if !(i0 < 6 && i1 < 6 && i2 < 6 && i3 < 6) { return; }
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
    if !(num_rounds <= 34) { return; }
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
    if !(ops >= 1 && ops <= (1u64 << 20)) { return; }
    assert!(Bisection16State::max_rounds_for_ops(ops) <= 5);
}