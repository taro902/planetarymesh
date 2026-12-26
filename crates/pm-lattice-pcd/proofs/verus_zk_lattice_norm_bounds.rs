use vstd::prelude::*;
use vstd::arithmetic::div_mod::lemma_mod_add_multiples_vanish;

verus! {

#[derive(Copy, Clone)]
pub struct BalancedDigits4 {
    pub d0: i8,
    pub d1: i8,
    pub d2: i8,
    pub d3: i8,
}

pub open spec fn fp61_prime_spec() -> nat {
    2_305_843_009_213_693_951nat
}

pub open spec fn fp61_radix_spec() -> nat {
    2_305_843_009_213_693_952nat
}

pub open spec fn is_canonical_fp61_spec(x: u64) -> bool {
    x < 0x1FFF_FFFF_FFFF_FFFFu64
}

pub open spec fn abs_int(v: int) -> int {
    if v < 0int { -v } else { v }
}

pub open spec fn balanced_digit_valid_spec(d: i8) -> bool {
    -8i8 <= d && d <= 7i8
}

pub open spec fn balanced_digits4_valid_spec(dig: BalancedDigits4) -> bool {
    balanced_digit_valid_spec(dig.d0)
        && balanced_digit_valid_spec(dig.d1)
        && balanced_digit_valid_spec(dig.d2)
        && balanced_digit_valid_spec(dig.d3)
}

pub open spec fn balanced_base16_val_spec(dig: BalancedDigits4) -> int {
    (dig.d0 as int)
        + (dig.d1 as int) * 16int
        + (dig.d2 as int) * 256int
        + (dig.d3 as int) * 4096int
}

pub open spec fn valid_challenge_at(c: Seq<int>, i: int) -> bool {
    -1int <= c[i] && c[i] <= 1int
}

pub open spec fn valid_coord_at(v: Seq<int>, i: int) -> bool {
    -128int <= v[i] && v[i] <= 127int
}

pub open spec fn valid_child_row(rows: Seq<Seq<int>>, r: int) -> bool {
    rows[r].len() == 16nat
        && forall|j: int| 0 <= j && j < 16 ==> #[trigger] valid_coord_at(rows[r], j)
}

pub open spec fn dot16_prefix_spec(c: Seq<int>, v: Seq<int>, k: nat) -> int
    decreases k,
{
    if k == 0nat {
        0int
    } else {
        let km1: nat = (k - 1) as nat;
        dot16_prefix_spec(c, v, km1) + c[km1 as int] * v[km1 as int]
    }
}

pub open spec fn folded_coord_eq(
    w_raw: Seq<int>,
    challenges: Seq<int>,
    rows: Seq<Seq<int>>,
    r: int,
) -> bool {
    rows[r].len() == 16nat && w_raw[r] == dot16_prefix_spec(challenges, rows[r], 16nat)
}

pub open spec fn folded_coord_bounded(w_raw: Seq<int>, r: int) -> bool {
    abs_int(w_raw[r]) <= 2048int && abs_int(w_raw[r]) < 16383int
}

#[verifier::rlimit(30)]
pub proof fn lemma_mod_add_multiple(x: nat, k: nat, m: nat)
    requires
        m > 0nat,
    ensures
        (x + k * m) % m == x % m,
    decreases k,
{
    if k == 0nat {
        assert(k * m == 0nat) by (nonlinear_arith)
            requires
                k == 0nat,
        ;
    } else {
        let km1: nat = (k - 1) as nat;
        lemma_mod_add_multiple(x, km1, m);
        assert(x + k * m == (x + km1 * m) + m) by (nonlinear_arith)
            requires
                k == km1 + 1nat,
        ;
        lemma_mod_add_multiples_vanish((x + km1 * m) as int, m as int);
    }
}

pub proof fn lemma_fp61_mask_and_shr61(v: u64)
    ensures
        (v & 0x1FFF_FFFF_FFFF_FFFFu64) == v % 0x2000_0000_0000_0000u64,
        (v >> 61u64) == v / 0x2000_0000_0000_0000u64,
        (v & 0x1FFF_FFFF_FFFF_FFFFu64) <= 0x1FFF_FFFF_FFFF_FFFFu64,
        (v >> 61u64) <= 7u64,
{
    assert((v & 0x1FFF_FFFF_FFFF_FFFFu64) == v % 0x2000_0000_0000_0000u64) by (bit_vector);
    assert((v >> 61u64) == v / 0x2000_0000_0000_0000u64) by (bit_vector);
    assert((v & 0x1FFF_FFFF_FFFF_FFFFu64) <= 0x1FFF_FFFF_FFFF_FFFFu64) by (bit_vector);
    assert((v >> 61u64) <= 7u64) by (bit_vector);
}

#[verifier::rlimit(30)]
pub proof fn lemma_fp61_fold_mod_equiv(v: u64)
    ensures
        ((v & 0x1FFF_FFFF_FFFF_FFFFu64) as nat) + ((v >> 61u64) as nat) <= 2_305_843_009_213_693_958nat,
        (((v & 0x1FFF_FFFF_FFFF_FFFFu64) as nat) + ((v >> 61u64) as nat)) % fp61_prime_spec()
            == (v as nat) % fp61_prime_spec(),
{
    lemma_fp61_mask_and_shr61(v);
    let lo: nat = (v & 0x1FFF_FFFF_FFFF_FFFFu64) as nat;
    let hi: nat = (v >> 61u64) as nat;
    assert(lo <= 2_305_843_009_213_693_951nat);
    assert(hi <= 7nat);
    assert(lo + hi <= 2_305_843_009_213_693_958nat);
    assert((v as nat) == lo + hi * 2_305_843_009_213_693_952nat) by (nonlinear_arith)
        requires
            lo == (v as nat) % 2_305_843_009_213_693_952nat,
            hi == (v as nat) / 2_305_843_009_213_693_952nat,
    ;
    assert((v as nat) == (lo + hi) + hi * 2_305_843_009_213_693_951nat) by (nonlinear_arith)
        requires
            (v as nat) == lo + hi * 2_305_843_009_213_693_952nat,
    ;
    lemma_mod_add_multiple(lo + hi, hi, fp61_prime_spec());
}

#[verifier::rlimit(30)]
pub fn fp61_reduce_branchless(x: u64) -> (res: u64)
    ensures
        is_canonical_fp61_spec(res),
        (res as nat) == (x as nat) % fp61_prime_spec(),
{
    proof {
        lemma_fp61_mask_and_shr61(x);
        lemma_fp61_fold_mod_equiv(x);
    }
    let lo0: u64 = x & 0x1FFF_FFFF_FFFF_FFFFu64;
    let hi0: u64 = x >> 61u64;
    let s1: u64 = lo0 + hi0;
    assert(s1 <= 0x2000_0000_0000_0006u64);

    proof {
        lemma_fp61_mask_and_shr61(s1);
        lemma_fp61_fold_mod_equiv(s1);
    }
    let lo1: u64 = s1 & 0x1FFF_FFFF_FFFF_FFFFu64;
    let hi1: u64 = s1 >> 61u64;
    let s2: u64 = lo1 + hi1;
    proof {
        if s1 < 0x2000_0000_0000_0000u64 {
            assert(
                s1 < 0x2000_0000_0000_0000u64
                    ==> ((s1 & 0x1FFF_FFFF_FFFF_FFFFu64) == s1 && (s1 >> 61u64) == 0u64)
            ) by (bit_vector);
            assert(lo1 == s1);
            assert(hi1 == 0u64);
            assert(s2 == s1);
            assert(s2 <= 0x1FFF_FFFF_FFFF_FFFFu64);
        } else {
            assert(
                (s1 >= 0x2000_0000_0000_0000u64 && s1 <= 0x2000_0000_0000_0006u64)
                    ==> ((s1 & 0x1FFF_FFFF_FFFF_FFFFu64) <= 6u64 && (s1 >> 61u64) == 1u64)
            ) by (bit_vector);
            assert(lo1 <= 6u64);
            assert(hi1 == 1u64);
            assert(s2 <= 7u64);
            assert(s2 <= 0x1FFF_FFFF_FFFF_FFFFu64);
        }
    }
    assert(s2 <= 0x1FFF_FFFF_FFFF_FFFFu64);
    assert((s2 as nat) % fp61_prime_spec() == (x as nat) % fp61_prime_spec());

    let s2_inc: u64 = s2 + 1u64;
    proof {
        lemma_fp61_mask_and_shr61(s2_inc);
        assert(s2_inc <= 0x2000_0000_0000_0000u64 ==> (s2_inc >> 61u64) <= 1u64) by (bit_vector);
        assert(s2_inc == 0x2000_0000_0000_0000u64 ==> (s2_inc >> 61u64) == 1u64) by (bit_vector);
        assert(s2_inc < 0x2000_0000_0000_0000u64 ==> (s2_inc >> 61u64) == 0u64) by (bit_vector);
    }
    let carry: u64 = s2_inc >> 61u64;
    assert(carry <= 1u64);
    let s2_adj: u64 = s2 + carry;
    proof {
        lemma_fp61_mask_and_shr61(s2_adj);
        assert(
            s2_adj == 0x2000_0000_0000_0000u64
                ==> (s2_adj & 0x1FFF_FFFF_FFFF_FFFFu64) == 0u64
        ) by (bit_vector);
        assert(
            s2_adj < 0x2000_0000_0000_0000u64
                ==> (s2_adj & 0x1FFF_FFFF_FFFF_FFFFu64) == s2_adj
        ) by (bit_vector);
    }
    let res: u64 = s2_adj & 0x1FFF_FFFF_FFFF_FFFFu64;
    if s2 == 0x1FFF_FFFF_FFFF_FFFFu64 {
        assert(s2_inc == 0x2000_0000_0000_0000u64);
        assert(carry == 1u64);
        assert(s2_adj == 0x2000_0000_0000_0000u64);
        assert(res == 0u64);
        assert((s2 as nat) % fp61_prime_spec() == 0nat);
    } else {
        assert(s2 < 0x1FFF_FFFF_FFFF_FFFFu64);
        assert(s2_inc < 0x2000_0000_0000_0000u64);
        assert(carry == 0u64);
        assert(s2_adj == s2);
        assert(res == s2);
        assert((s2 as nat) % fp61_prime_spec() == (s2 as nat));
    }
    res
}

pub proof fn lemma_fold_16ary_product_norm_bound(arity: nat, c_l1: nat, d_max: nat)
    requires
        arity <= 16nat,
        c_l1 <= 16nat,
        d_max <= 8nat,
    ensures
        arity * c_l1 * d_max <= 2048nat,
        arity * c_l1 * d_max < 16383nat,
{
    assert(arity * c_l1 <= 256nat) by (nonlinear_arith)
        requires
            arity <= 16nat,
            c_l1 <= 16nat,
    ;
    assert(arity * c_l1 * d_max <= 2048nat) by (nonlinear_arith)
        requires
            arity * c_l1 <= 256nat,
            d_max <= 8nat,
    ;
    assert(2048nat < 16383nat);
}

pub proof fn lemma_dot16_prefix_bound(c: Seq<int>, v: Seq<int>, k: nat)
    requires
        c.len() == 16nat,
        v.len() == 16nat,
        k <= 16nat,
        forall|i: int| 0 <= i && i < 16 ==> #[trigger] valid_challenge_at(c, i),
        forall|i: int| 0 <= i && i < 16 ==> #[trigger] valid_coord_at(v, i),
    ensures
        -128int * (k as int) <= dot16_prefix_spec(c, v, k),
        dot16_prefix_spec(c, v, k) <= 128int * (k as int),
    decreases k,
{
    if k == 0nat {
        assert(dot16_prefix_spec(c, v, 0nat) == 0int);
    } else {
        let km1: nat = (k - 1) as nat;
        let idx: int = km1 as int;
        lemma_dot16_prefix_bound(c, v, km1);
        assert(valid_challenge_at(c, idx));
        assert(valid_coord_at(v, idx));
        let ci: int = c[idx];
        let vi: int = v[idx];
        assert((-1int <= ci && ci <= 1int && -128int <= vi && vi <= 127int) ==> (-128int <= ci * vi && ci * vi <= 128int)) by (nonlinear_arith);
        assert(128int * (km1 as int) + 128int == 128int * (k as int)) by (nonlinear_arith)
            requires
                k == km1 + 1nat,
        ;
    }
}

pub proof fn lemma_fold_all_16_coords_bounded(
    w_raw: Seq<int>,
    challenges: Seq<int>,
    rows: Seq<Seq<int>>,
)
    requires
        w_raw.len() == 16nat,
        challenges.len() == 16nat,
        rows.len() == 16nat,
        forall|i: int| 0 <= i && i < 16 ==> #[trigger] valid_challenge_at(challenges, i),
        forall|r: int| 0 <= r && r < 16 ==> #[trigger] valid_child_row(rows, r),
        forall|r: int| 0 <= r && r < 16 ==> #[trigger] folded_coord_eq(w_raw, challenges, rows, r),
    ensures
        forall|r: int| 0 <= r && r < 16 ==> #[trigger] folded_coord_bounded(w_raw, r),
{
    assert forall|r: int| 0 <= r && r < 16 implies #[trigger] folded_coord_bounded(w_raw, r) by {
        assert(valid_child_row(rows, r));
        assert(folded_coord_eq(w_raw, challenges, rows, r));
        lemma_dot16_prefix_bound(challenges, rows[r], 16nat);
        assert(-2048int <= w_raw[r] && w_raw[r] <= 2048int);
        assert(abs_int(w_raw[r]) <= 2048int);
        assert(abs_int(w_raw[r]) < 16383int);
    };
}

pub fn bal_digit_exec(v: i32) -> (out: (i8, i32))
    requires
        -16383i32 <= v && v <= 16383i32,
    ensures
        balanced_digit_valid_spec(out.0),
        abs_int(out.0 as int) <= 8int,
        (out.0 as int) + (out.1 as int) * 16int == (v as int),
        -1024i32 <= out.1 && out.1 <= 1024i32,
{
    let (rem, q_euclid): (i32, i32) = if v >= 0i32 {
        (v % 16i32, v / 16i32)
    } else {
        let mag: i32 = -v;
        let rm: i32 = mag % 16i32;
        let qm: i32 = mag / 16i32;
        if rm == 0i32 {
            (0i32, -qm)
        } else {
            (16i32 - rm, -(qm + 1i32))
        }
    };
    let d_i32: i32 = if rem >= 8i32 { rem - 16i32 } else { rem };
    let next_v: i32 = if rem >= 8i32 { q_euclid + 1i32 } else { q_euclid };
    let d: i8 = d_i32 as i8;
    assert(0i32 <= rem && rem < 16i32);
    assert((rem as int) + (q_euclid as int) * 16int == (v as int));
    assert(-8i8 <= d && d <= 7i8);
    assert(abs_int(d as int) <= 8int);
    assert((d as int) + (next_v as int) * 16int == (v as int));
    assert(-1024i32 <= next_v && next_v <= 1024i32);
    (d, next_v)
}

pub fn balanced_base16_recompose_exec(dig: BalancedDigits4) -> (val: i32)
    requires
        balanced_digits4_valid_spec(dig),
    ensures
        (val as int) == balanced_base16_val_spec(dig),
        -34952i32 <= val && val <= 30583i32,
{
    let t0: i32 = dig.d0 as i32;
    let t1: i32 = (dig.d1 as i32) * 16i32;
    let t2: i32 = (dig.d2 as i32) * 256i32;
    let t3: i32 = (dig.d3 as i32) * 4096i32;
    ((t0 + t1) + t2) + t3
}

pub fn balanced_base16_decomp_exec(val: i32) -> (dig: BalancedDigits4)
    requires
        -16383i32 <= val && val <= 16383i32,
    ensures
        balanced_digits4_valid_spec(dig),
        abs_int(dig.d0 as int) <= 8int,
        abs_int(dig.d1 as int) <= 8int,
        abs_int(dig.d2 as int) <= 8int,
        abs_int(dig.d3 as int) <= 8int,
        balanced_base16_val_spec(dig) == (val as int),
{
    let (d0, v1) = bal_digit_exec(val);
    let (d1, v2) = bal_digit_exec(v1);
    assert(-64i32 <= v2 && v2 <= 64i32);
    let (d2, v3) = bal_digit_exec(v2);
    assert(-4i32 <= v3 && v3 <= 4i32);
    let (d3, v4) = bal_digit_exec(v3);
    assert(v4 == 0i32);
    let dig = BalancedDigits4 { d0, d1, d2, d3 };
    assert(balanced_base16_val_spec(dig) == (val as int));
    dig
}

pub fn lemma_balanced_base16_roundtrip_exec(val: i32) -> (res: i32)
    requires
        -16383i32 <= val && val <= 16383i32,
    ensures
        res == val,
{
    let dig = balanced_base16_decomp_exec(val);
    let rebuilt = balanced_base16_recompose_exec(dig);
    assert(rebuilt == val);
    rebuilt
}

}

fn main() {}
