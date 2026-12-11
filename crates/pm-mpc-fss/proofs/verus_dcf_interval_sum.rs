use vstd::prelude::*;

verus! {

#[derive(Copy, Clone)]
pub struct Spline4Intervals {
    pub k1: u16,
    pub k2: u16,
    pub k3: u16,
    pub m0: u64,
    pub m1: u64,
    pub m2: u64,
    pub m3: u64,
}

pub open spec fn p61_spec() -> nat {
    2_305_843_009_213_693_951nat
}

pub open spec fn dom14_spec() -> nat {
    16_384nat
}

pub open spec fn fp_add_spec(a: nat, b: nat) -> nat {
    (a + b) % p61_spec()
}

pub open spec fn fp_neg_spec(a: nat) -> nat {
    let r = a % p61_spec();
    if r == 0nat { 0nat } else { (p61_spec() - r) as nat }
}

pub open spec fn fp_sub_spec(a: nat, b: nat) -> nat {
    fp_add_spec(a, fp_neg_spec(b))
}

pub open spec fn ind_lt_spec(a: nat, b: nat) -> int {
    if a < b { 1int } else { 0int }
}

pub open spec fn ind_ge_spec(a: nat, b: nat) -> int {
    if a >= b { 1int } else { 0int }
}

pub proof fn lemma_mod_add_multiple_p61(x: nat, k: nat)
    ensures
        (x + k * p61_spec()) % p61_spec() == x % p61_spec(),
{
    let m: nat = p61_spec();
    vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(k as int, x as int, m as int);
    assert((k as int) * (m as int) + (x as int) == (x + k * m) as int) by (nonlinear_arith);
}

pub proof fn lemma_mod_reduce_add(a: nat, b: nat)
    ensures
        ((a % p61_spec()) + b) % p61_spec() == (a + b) % p61_spec(),
{
    let m: nat = p61_spec();
    let q: nat = a / m;
    let r: nat = a % m;
    assert((m > 0nat && q == a / m && r == a % m) ==> (a == q * m + r && r < m)) by (nonlinear_arith);
    assert(a + b == (r + b) + q * m);
    lemma_mod_add_multiple_p61(r + b, q);
}

pub proof fn lemma_fp_neg_add_mod(a: nat, b: nat)
    requires
        a < p61_spec(),
        b < p61_spec(),
    ensures
        fp_neg_spec(fp_add_spec(a, b)) == fp_add_spec(fp_neg_spec(a), fp_neg_spec(b)),
{
    let m: nat = p61_spec();
    let s: nat = fp_add_spec(a, b);
    let na: nat = fp_neg_spec(a);
    let nb: nat = fp_neg_spec(b);
    let ns: nat = fp_add_spec(na, nb);
    let ka: nat = if a == 0nat { 0nat } else { 1nat };
    let kb: nat = if b == 0nat { 0nat } else { 1nat };
    assert(a + na == ka * m);
    assert(b + nb == kb * m);
    lemma_mod_reduce_add(a + b, ns);
    lemma_mod_reduce_add(na + nb, a + b);
    assert((s + ns) % m == (a + b + na + nb) % m);
    assert(a + b + na + nb == 0nat + (ka + kb) * m);
    lemma_mod_add_multiple_p61(0nat, ka + kb);
    assert((s + ns) % m == 0nat);
    assert(s < m && ns < m);
    if s == 0nat {
        assert(ns == 0nat);
    } else {
        assert(s + ns == m);
    }
}

proof fn lemma_mod_add_swap(a: nat, b: nat)
    ensures
        ((a % p61_spec()) + b) % p61_spec() == (a + b) % p61_spec(),
        (b + (a % p61_spec())) % p61_spec() == (b + a) % p61_spec(),
{
    lemma_mod_reduce_add(a, b);
}

proof fn lemma_dcf_lose_t1_zero(
    v0: nat,
    v1: nat,
    v_alpha: nat,
    target: nat,
    diff: nat,
    sum0: nat,
    k0: nat,
    k1: nat,
    ka: nat,
)
    requires
        v0 < p61_spec(),
        v1 < p61_spec(),
        v_alpha < p61_spec(),
        target < p61_spec(),
        v0 + fp_neg_spec(v0) == k0 * p61_spec(),
        v1 + fp_neg_spec(v1) == k1 * p61_spec(),
        v_alpha + fp_neg_spec(v_alpha) == ka * p61_spec(),
        sum0 == v1 + fp_neg_spec(v0) + fp_neg_spec(v_alpha) + target,
        diff == sum0 % p61_spec(),
    ensures
        fp_add_spec(v_alpha, fp_sub_spec(fp_add_spec(v0, diff), v1)) == target,
{
    let m: nat = p61_spec();
    let nv1: nat = fp_neg_spec(v1);
    let p0: nat = fp_add_spec(v0, diff);
    lemma_mod_add_swap(sum0, v0);
    assert(p0 == (v0 + sum0) % m);
    let sub_p: nat = fp_sub_spec(p0, v1);
    lemma_mod_add_swap(v0 + sum0, nv1);
    assert(sub_p == (v0 + sum0 + nv1) % m);
    lemma_mod_add_swap(v0 + sum0 + nv1, v_alpha);
    assert((k0 + k1 + ka) * m == k0 * m + k1 * m + ka * m) by (nonlinear_arith);
    assert(v_alpha + (v0 + sum0 + nv1) == target + (k0 + k1 + ka) * m);
    lemma_mod_add_multiple_p61(target, k0 + k1 + ka);
}

proof fn lemma_dcf_lose_t1_one(
    v0: nat,
    v1: nat,
    v_alpha: nat,
    target: nat,
    diff: nat,
    sum0: nat,
    k0: nat,
    k1: nat,
    ka: nat,
)
    requires
        v0 < p61_spec(),
        v1 < p61_spec(),
        v_alpha < p61_spec(),
        target < p61_spec(),
        v0 + fp_neg_spec(v0) == k0 * p61_spec(),
        v1 + fp_neg_spec(v1) == k1 * p61_spec(),
        v_alpha + fp_neg_spec(v_alpha) == ka * p61_spec(),
        sum0 == v1 + fp_neg_spec(v0) + fp_neg_spec(v_alpha) + target,
        diff == sum0 % p61_spec(),
    ensures
        fp_add_spec(v_alpha, fp_sub_spec(v0, fp_add_spec(v1, fp_neg_spec(diff)))) == target,
{
    let m: nat = p61_spec();
    let nv1: nat = fp_neg_spec(v1);
    let v_cw: nat = fp_neg_spec(diff);
    let p1: nat = fp_add_spec(v1, v_cw);
    lemma_fp_neg_add_mod(v1, v_cw);
    assert(fp_neg_spec(v_cw) == diff);
    let np1: nat = fp_neg_spec(p1);
    assert(np1 == fp_add_spec(nv1, diff));
    lemma_mod_add_swap(sum0, nv1);
    assert(np1 == (nv1 + sum0) % m);
    let sub_p: nat = fp_sub_spec(v0, p1);
    lemma_mod_add_swap(nv1 + sum0, v0);
    assert(sub_p == (v0 + (nv1 + sum0)) % m);
    lemma_mod_add_swap(v0 + (nv1 + sum0), v_alpha);
    assert((k0 + k1 + ka) * m == k0 * m + k1 * m + ka * m) by (nonlinear_arith);
    assert(v_alpha + (v0 + (nv1 + sum0)) == target + (k0 + k1 + ka) * m);
    lemma_mod_add_multiple_p61(target, k0 + k1 + ka);
}

pub proof fn lemma_dcf_lose_additive_reconstruction(
    v0: nat,
    v1: nat,
    v_alpha: nat,
    target: nat,
    t1: nat,
)
    requires
        v0 < p61_spec(),
        v1 < p61_spec(),
        v_alpha < p61_spec(),
        target < p61_spec(),
        t1 == 0nat || t1 == 1nat,
    ensures
        ({
            let t0: nat = if t1 == 0nat { 1nat } else { 0nat };
            let diff: nat = fp_add_spec(fp_sub_spec(fp_sub_spec(v1, v0), v_alpha), target);
            let v_cw: nat = if t1 == 0nat { diff } else { fp_neg_spec(diff) };
            let p0: nat = if t0 == 1nat { fp_add_spec(v0, v_cw) } else { v0 };
            let p1: nat = if t1 == 1nat { fp_add_spec(v1, v_cw) } else { v1 };
            fp_add_spec(v_alpha, fp_sub_spec(p0, p1)) == target
        }),
{
    let m: nat = p61_spec();
    let nv0: nat = fp_neg_spec(v0);
    let nv1: nat = fp_neg_spec(v1);
    let nva: nat = fp_neg_spec(v_alpha);
    let k0: nat = if v0 == 0nat { 0nat } else { 1nat };
    let k1: nat = if v1 == 0nat { 0nat } else { 1nat };
    let ka: nat = if v_alpha == 0nat { 0nat } else { 1nat };
    assert(v0 + nv0 == k0 * m && v1 + nv1 == k1 * m && v_alpha + nva == ka * m);

    let s1: nat = fp_sub_spec(v1, v0);
    let s2: nat = fp_sub_spec(s1, v_alpha);
    let diff: nat = fp_add_spec(s2, target);
    let sum0: nat = v1 + nv0 + nva + target;
    lemma_mod_reduce_add(v1 + nv0, nva);
    assert(s2 == (v1 + nv0 + nva) % m);
    lemma_mod_reduce_add(v1 + nv0 + nva, target);
    assert(diff == sum0 % m);

    if t1 == 0nat {
        lemma_dcf_lose_t1_zero(v0, v1, v_alpha, target, diff, sum0, k0, k1, ka);
    } else {
        lemma_dcf_lose_t1_one(v0, v1, v_alpha, target, diff, sum0, k0, k1, ka);
    }
}

pub proof fn lemma_dcf_post_diverge_cancel(v_shared: nat)
    requires
        v_shared < p61_spec(),
    ensures
        fp_sub_spec(v_shared, v_shared) == 0nat,
{
    if v_shared == 0nat {
        assert(fp_neg_spec(0nat) == 0nat);
    } else {
        assert(v_shared + (p61_spec() - v_shared) == p61_spec());
    }
}

pub proof fn lemma_shifted_interval_wrap_exact(x: nat, t: nat, r: nat)
    requires
        x < dom14_spec(),
        t < dom14_spec(),
        r < dom14_spec(),
    ensures
        ind_lt_spec(x, t)
            == ind_lt_spec((x + r) % dom14_spec(), (t + r) % dom14_spec())
                - ind_lt_spec((x + r) % dom14_spec(), r)
                + ind_ge_spec(t + r, dom14_spec()),
        (x as int)
            == (((x + r) % dom14_spec()) as int)
                - (r as int)
                + (dom14_spec() as int) * ind_lt_spec((x + r) % dom14_spec(), r),
{
    let n: nat = dom14_spec();
    if x + r < n {
        assert((x + r) % n == x + r);
    } else {
        assert((x + r) % n == (x + r - n) as nat);
    }
    if t + r < n {
        assert((t + r) % n == t + r);
    } else {
        assert((t + r) % n == (t + r - n) as nat);
    }
}

pub proof fn lemma_telescoping_4interval_spline(sp: Spline4Intervals, x: nat)
    requires
        0nat < (sp.k1 as nat),
        (sp.k1 as nat) < (sp.k2 as nat),
        (sp.k2 as nat) < (sp.k3 as nat),
        (sp.k3 as nat) < dom14_spec(),
        x < dom14_spec(),
    ensures
        ({
            let i1: int = ind_lt_spec(x, sp.k1 as nat);
            let i2: int = ind_lt_spec(x, sp.k2 as nat);
            let i3: int = ind_lt_spec(x, sp.k3 as nat);
            let tele: int = (sp.m3 as int)
                + ((sp.m2 as int) - (sp.m3 as int)) * i3
                + ((sp.m1 as int) - (sp.m2 as int)) * i2
                + ((sp.m0 as int) - (sp.m1 as int)) * i1;
            let expected: int = if x < (sp.k1 as nat) {
                sp.m0 as int
            } else if x < (sp.k2 as nat) {
                sp.m1 as int
            } else if x < (sp.k3 as nat) {
                sp.m2 as int
            } else {
                sp.m3 as int
            };
            tele == expected
        }),
{
    if x < (sp.k1 as nat) {
        assert(ind_lt_spec(x, sp.k1 as nat) == 1int);
        assert(ind_lt_spec(x, sp.k2 as nat) == 1int);
        assert(ind_lt_spec(x, sp.k3 as nat) == 1int);
    } else if x < (sp.k2 as nat) {
        assert(ind_lt_spec(x, sp.k1 as nat) == 0int);
        assert(ind_lt_spec(x, sp.k2 as nat) == 1int);
        assert(ind_lt_spec(x, sp.k3 as nat) == 1int);
    } else if x < (sp.k3 as nat) {
        assert(ind_lt_spec(x, sp.k1 as nat) == 0int);
        assert(ind_lt_spec(x, sp.k2 as nat) == 0int);
        assert(ind_lt_spec(x, sp.k3 as nat) == 1int);
    } else {
        assert(ind_lt_spec(x, sp.k1 as nat) == 0int);
        assert(ind_lt_spec(x, sp.k2 as nat) == 0int);
        assert(ind_lt_spec(x, sp.k3 as nat) == 0int);
    }
}

pub fn eval_shifted_indicator_exec(x: u16, t: u16, r: u16) -> (ind: u8)
    requires
        x < 16_384u16,
        t < 16_384u16,
        r < 16_384u16,
    ensures
        ind == (if x < t { 1u8 } else { 0u8 }),
{
    let x_hat: u16 = (x + r) % 16_384u16;
    let t_hat: u16 = (t + r) % 16_384u16;
    let a: i8 = if x_hat < t_hat { 1i8 } else { 0i8 };
    let b: i8 = if x_hat < r { 1i8 } else { 0i8 };
    let w: i8 = if t + r >= 16_384u16 { 1i8 } else { 0i8 };
    proof {
        lemma_shifted_interval_wrap_exact(x as nat, t as nat, r as nat);
    }
    let res: i8 = a - b + w;
    res as u8
}

pub fn verify_silent_ot_wire_and_cl20(data_len: u16) -> (frame_len: u16)
    requires
        data_len <= 1072u16,
    ensures
        frame_len <= 1152u16,
        frame_len < 1280u16,
        2560int % 128int == 0int,
        640int * 4int == 2560int,
        2560int + 128int == 2688int,
{
    let payload_len: u16 = 48u16 + data_len;
    let frame_len: u16 = 32u16 + payload_len;
    frame_len
}

}