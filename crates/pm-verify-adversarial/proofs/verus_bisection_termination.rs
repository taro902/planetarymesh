use vstd::prelude::*;

verus! {

pub spec const BISECTION_MAX_ROUNDS: nat = 6;
pub spec const RADIX_16_MAX_TRACE: nat = 16_777_216;
pub spec const BINARY_MAX_TILES: nat = 64;

pub open spec fn bisection_inv(lo: nat, hi: nat, agree: spec_fn(nat) -> bool) -> bool {
    lo < hi && agree(lo) && !agree(hi)
}

pub open spec fn binary_mid(lo: nat, hi: nat) -> nat {
    (lo + ((hi - lo) / 2)) as nat
}

pub open spec fn binary_step(
    lo: nat,
    hi: nat,
    agree: spec_fn(nat) -> bool,
) -> (nat, nat) {
    if hi - lo <= 1nat {
        (lo, hi)
    } else {
        let mid = binary_mid(lo, hi);
        if agree(mid) {
            (mid, hi)
        } else {
            (lo, mid)
        }
    }
}

pub open spec fn run_binary_rounds(
    lo: nat,
    hi: nat,
    agree: spec_fn(nat) -> bool,
    rounds: nat,
) -> (nat, nat)
    decreases rounds
{
    if rounds == 0nat {
        (lo, hi)
    } else {
        let (p_lo, p_hi) = run_binary_rounds(lo, hi, agree, (rounds - 1) as nat);
        binary_step(p_lo, p_hi, agree)
    }
}

pub proof fn lemma_binary_step_preserves_inv_and_halves(
    lo: nat,
    hi: nat,
    agree: spec_fn(nat) -> bool,
)
    requires
        bisection_inv(lo, hi, agree),
    ensures
        ({
            let (nlo, nhi) = binary_step(lo, hi, agree);
            bisection_inv(nlo, nhi, agree)
                && (hi - lo > 1nat ==> (nhi - nlo) < (hi - lo))
                && (hi - lo > 1nat ==> (nhi - nlo) <= ((hi - lo) + 1) / 2)
                && (hi - lo == 1nat ==> (nlo == lo && nhi == hi))
        }),
{
}

pub proof fn lemma_binary_6_rounds_pinpoints_64_macro_tiles(
    lo: nat,
    hi: nat,
    agree: spec_fn(nat) -> bool,
)
    requires
        bisection_inv(lo, hi, agree),
        hi - lo <= BINARY_MAX_TILES,
    ensures
        ({
            let (flo, fhi) = run_binary_rounds(lo, hi, agree, BISECTION_MAX_ROUNDS);
            bisection_inv(flo, fhi, agree) && fhi - flo == 1nat
        }),
{
    reveal_with_fuel(run_binary_rounds, 7);
    let (l1, h1) = run_binary_rounds(lo, hi, agree, 1nat);
    lemma_binary_step_preserves_inv_and_halves(lo, hi, agree);
    assert(h1 - l1 <= 32nat);

    let (l2, h2) = run_binary_rounds(lo, hi, agree, 2nat);
    lemma_binary_step_preserves_inv_and_halves(l1, h1, agree);
    assert(h2 - l2 <= 16nat);

    let (l3, h3) = run_binary_rounds(lo, hi, agree, 3nat);
    lemma_binary_step_preserves_inv_and_halves(l2, h2, agree);
    assert(h3 - l3 <= 8nat);

    let (l4, h4) = run_binary_rounds(lo, hi, agree, 4nat);
    lemma_binary_step_preserves_inv_and_halves(l3, h3, agree);
    assert(h4 - l4 <= 4nat);

    let (l5, h5) = run_binary_rounds(lo, hi, agree, 5nat);
    lemma_binary_step_preserves_inv_and_halves(l4, h4, agree);
    assert(h5 - l5 <= 2nat);

    let (l6, h6) = run_binary_rounds(lo, hi, agree, 6nat);
    lemma_binary_step_preserves_inv_and_halves(l5, h5, agree);
    assert(h6 - l6 == 1nat);
}

pub open spec fn radix16_next_width(width: nat) -> nat {
    if width <= 1nat {
        1nat
    } else {
        (width + 15nat) / 16nat
    }
}

pub proof fn lemma_radix16_6_rounds_reduces_16m_to_single_micro_op(width: nat)
    requires
        1nat <= width <= RADIX_16_MAX_TRACE,
    ensures
        radix16_next_width(
            radix16_next_width(
                radix16_next_width(
                    radix16_next_width(
                        radix16_next_width(
                            radix16_next_width(width)
                        )
                    )
                )
            )
        ) == 1nat,
{
    let w1 = radix16_next_width(width);
    assert(w1 <= 1_048_576nat);
    let w2 = radix16_next_width(w1);
    assert(w2 <= 65_536nat);
    let w3 = radix16_next_width(w2);
    assert(w3 <= 4_096nat);
    let w4 = radix16_next_width(w3);
    assert(w4 <= 256nat);
    let w5 = radix16_next_width(w4);
    assert(w5 <= 16nat);
    let w6 = radix16_next_width(w5);
    assert(w6 == 1nat);
}

pub fn exec_binary_bisect_step(lo: u64, hi: u64, mid_agrees: bool) -> (res: (u64, u64))
    requires
        lo < hi,
    ensures
        res.0 < res.1,
        (hi - lo > 1u64) ==> (res.1 - res.0) < (hi - lo),
        (hi - lo > 1u64) ==> (res.1 - res.0) <= ((hi - lo) + 1) / 2,
        (hi - lo == 1u64) ==> (res.0 == lo && res.1 == hi),
{
    let width: u64 = hi - lo;
    if width <= 1u64 {
        return (lo, hi);
    }
    let mid: u64 = lo + (width / 2u64);
    if mid_agrees {
        (mid, hi)
    } else {
        (lo, mid)
    }
}

}