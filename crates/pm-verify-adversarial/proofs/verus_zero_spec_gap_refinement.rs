use vstd::prelude::*;

verus! {

pub const P61_U64: u64 = 2_305_843_009_213_693_951u64;
pub spec const P61: nat = 2_305_843_009_213_693_951;

#[derive(Copy, Clone)]
pub struct RefinementPair {
    pub impl_val: u64,
    pub spec_val: u64,
}

pub open spec fn spec_ct_select(mask: u64, a: u64, b: u64) -> u64 {
    if mask == 1u64 { a } else { b }
}

pub open spec fn spec_fp61_add(a: nat, b: nat) -> nat {
    (a + b) % P61
}

pub open spec fn spec_capped_add(bal: nat, delta: nat, cap: nat) -> nat {
    if bal + delta <= cap { bal + delta } else { cap }
}

pub open spec fn spec_in_domain(x: u64, bound: u64) -> bool {
    x <= bound
}

pub open spec fn spec_refines_pair(a: u64, b: u64) -> bool {
    a == b
}

pub open spec fn spec_pair_sound(p: RefinementPair) -> bool {
    p.impl_val == p.spec_val
}

#[verifier::rlimit(30)]
pub proof fn lemma_mod_add_one_p61(x: nat)
    ensures
        (x + P61) % P61 == x % P61,
{
    vstd::arithmetic::div_mod::lemma_mod_add_multiples_vanish(x as int, P61 as int);
}

#[verifier::rlimit(30)]
pub proof fn lemma_mod_small_p61(x: nat)
    requires
        x < P61,
    ensures
        x % P61 == x,
{
    assert((x < 2_305_843_009_213_693_951nat) ==> (x % 2_305_843_009_213_693_951nat == x))
        by (nonlinear_arith);
}

#[verifier::rlimit(30)]
pub proof fn lemma_mod_add_multiple_p61(x: nat, k: nat)
    ensures
        (x + k * P61) % P61 == x % P61,
{
    let m: nat = P61;
    vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(k as int, x as int, m as int);
    assert((k as int) * (m as int) + (x as int) == (x + k * m) as int) by (nonlinear_arith);
}

#[verifier::rlimit(30)]
pub proof fn lemma_fp61_limb_carry_fold(lo: nat, hi: nat)
    ensures
        (lo + hi * 2_305_843_009_213_693_952nat) % P61 == (lo + hi) % P61,
{
    assert(lo + hi * 2_305_843_009_213_693_952nat
        == (lo + hi) + hi * 2_305_843_009_213_693_951nat) by (nonlinear_arith);
    lemma_mod_add_multiple_p61(lo + hi, hi);
}

pub proof fn lemma_mul_bound_preserved(a: nat, b: nat, bound: nat)
    requires
        a <= bound,
        b <= bound,
    ensures
        a * b <= bound * bound,
{
    assert((a <= bound && b <= bound) ==> a * b <= bound * bound) by (nonlinear_arith);
}

pub fn exec_ct_select_u64(mask: u64, a: u64, b: u64) -> (res: u64)
    requires
        mask == 0u64 || mask == 1u64,
    ensures
        res == spec_ct_select(mask, a, b),
{
    let full_mask: u64 = 0u64.wrapping_sub(mask);
    let res: u64 = b ^ (full_mask & (a ^ b));
    proof {
        if mask == 0u64 {
            assert(full_mask == 0u64);
            assert(res == (b ^ (0u64 & (a ^ b))));
            assert((b ^ (0u64 & (a ^ b))) == b) by (bit_vector);
        } else {
            assert(mask == 1u64);
            assert(full_mask == 0xFFFF_FFFF_FFFF_FFFFu64);
            assert(res == (b ^ (0xFFFF_FFFF_FFFF_FFFFu64 & (a ^ b))));
            assert((b ^ (0xFFFF_FFFF_FFFF_FFFFu64 & (a ^ b))) == a) by (bit_vector);
        }
    }
    res
}

#[verifier::rlimit(30)]
pub fn exec_fp61_add_canonical(a: u64, b: u64) -> (res: u64)
    requires
        a < P61_U64,
        b < P61_U64,
    ensures
        res < P61_U64,
        res as nat == spec_fp61_add(a as nat, b as nat),
{
    let s: u64 = a + b;
    let need_sub: u64 = if s >= P61_U64 { 1u64 } else { 0u64 };
    let s_sub: u64 = s.wrapping_sub(P61_U64);
    let res: u64 = exec_ct_select_u64(need_sub, s_sub, s);
    proof {
        if s >= P61_U64 {
            assert(need_sub == 1u64);
            assert(res == s_sub);
            assert(s_sub == (s - P61_U64) as u64);
            assert(res < P61_U64);
            assert((a as nat) + (b as nat) == (res as nat) + P61);
            lemma_mod_add_one_p61(res as nat);
            lemma_mod_small_p61(res as nat);
        } else {
            assert(need_sub == 0u64);
            assert(res == s);
            assert(res < P61_U64);
            assert((a as nat) + (b as nat) == (res as nat));
            lemma_mod_small_p61(res as nat);
        }
    }
    res
}

pub fn exec_saturating_credit_add(bal: u64, delta: u64, cap: u64) -> (res: u64)
    requires
        bal <= cap,
    ensures
        res <= cap,
        res as nat == spec_capped_add(bal as nat, delta as nat, cap as nat),
        (delta as nat) <= (cap - bal) as nat ==> res as nat == (bal as nat) + (delta as nat),
        (delta as nat) > (cap - bal) as nat ==> res == cap,
{
    let headroom: u64 = cap - bal;
    let add_amt: u64 = if delta < headroom { delta } else { headroom };
    let res: u64 = bal + add_amt;
    proof {
        if (bal as nat) + (delta as nat) <= (cap as nat) {
            assert(delta <= headroom);
            assert(add_amt == delta);
            assert(res as nat == (bal as nat) + (delta as nat));
        } else {
            assert(delta > headroom);
            assert(add_amt == headroom);
            assert(res == cap);
        }
    }
    res
}

pub proof fn lemma_credit_split_conserved(bal: nat, delta: nat, cap: nat)
    requires
        bal <= cap,
    ensures
        ({
            let headroom: nat = (cap - bal) as nat;
            let added: nat = if delta < headroom { delta } else { headroom };
            let capped: nat = (delta - added) as nat;
            added + capped == delta
                && bal + added == spec_capped_add(bal, delta, cap)
                && bal + added <= cap
        }),
{
}

pub proof fn lemma_refinement_refl(f: spec_fn(u64) -> u64, bound: u64)
    ensures
        forall|x: u64| #[trigger] spec_in_domain(x, bound) ==> spec_refines_pair(f(x), f(x)),
{
    assert forall|x: u64| #[trigger] spec_in_domain(x, bound)
        implies spec_refines_pair(f(x), f(x)) by {
    };
}

pub proof fn lemma_refinement_sym(
    f: spec_fn(u64) -> u64,
    g: spec_fn(u64) -> u64,
    bound: u64,
)
    requires
        forall|x: u64| #[trigger] spec_in_domain(x, bound) ==> spec_refines_pair(f(x), g(x)),
    ensures
        forall|x: u64| #[trigger] spec_in_domain(x, bound) ==> spec_refines_pair(g(x), f(x)),
{
    assert forall|x: u64| #[trigger] spec_in_domain(x, bound)
        implies spec_refines_pair(g(x), f(x)) by {
        assert(spec_refines_pair(f(x), g(x)));
    };
}

pub proof fn lemma_refinement_trans(
    f: spec_fn(u64) -> u64,
    g: spec_fn(u64) -> u64,
    h: spec_fn(u64) -> u64,
    bound: u64,
)
    requires
        forall|x: u64| #[trigger] spec_in_domain(x, bound) ==> spec_refines_pair(f(x), g(x)),
        forall|x: u64| #[trigger] spec_in_domain(x, bound) ==> spec_refines_pair(g(x), h(x)),
    ensures
        forall|x: u64| #[trigger] spec_in_domain(x, bound) ==> spec_refines_pair(f(x), h(x)),
{
    assert forall|x: u64| #[trigger] spec_in_domain(x, bound)
        implies spec_refines_pair(f(x), h(x)) by {
        assert(spec_refines_pair(f(x), g(x)));
        assert(spec_refines_pair(g(x), h(x)));
    };
}

pub proof fn lemma_refinement_exists_witness(
    f: spec_fn(u64) -> u64,
    g: spec_fn(u64) -> u64,
    h: spec_fn(u64) -> u64,
    x: u64,
    bound: u64,
)
    requires
        spec_in_domain(x, bound),
        forall|k: u64| #[trigger] spec_in_domain(k, bound) ==> spec_refines_pair(f(k), g(k)),
        forall|k: u64| #[trigger] spec_in_domain(k, bound) ==> spec_refines_pair(g(k), h(k)),
    ensures
        exists|mid: u64| #[trigger] spec_refines_pair(f(x), mid) && spec_refines_pair(mid, h(x)),
{
    let mid: u64 = g(x);
    assert(spec_refines_pair(f(x), mid) && spec_refines_pair(mid, h(x)));
}

pub proof fn lemma_refinement_pair_sound_compose(p1: RefinementPair, p2: RefinementPair)
    requires
        spec_pair_sound(p1),
        spec_pair_sound(p2),
        p1.spec_val == p2.impl_val,
    ensures
        spec_pair_sound(RefinementPair { impl_val: p1.impl_val, spec_val: p2.spec_val }),
{
}

}

fn main() {}
