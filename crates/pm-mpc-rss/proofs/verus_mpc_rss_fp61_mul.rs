use vstd::prelude::*;

verus! {

pub const P61_U64: u64 = 2305843009213693951u64;
pub const P61_U128: u128 = 2305843009213693951u128;
pub const TWO61_U64: u64 = 2305843009213693952u64;
pub const TWO61_U128: u128 = 2305843009213693952u128;
pub const P_MAX_U128: u128 = 5316911983139663482391856204266602500u128;
pub const P_HI_MAX_U64: u64 = 2305843009213693948u64;
pub const S0_MAX_U64: u64 = 4611686018427387899u64;

#[derive(Copy, Clone)]
pub struct Fp61Ext2 {
    pub c0: u64,
    pub c1: u64,
}

pub open spec fn p61() -> int {
    2305843009213693951int
}

pub open spec fn is_canonical_fp61(x: u64) -> bool {
    x < P61_U64
}

pub open spec fn is_canonical_ext2(x: Fp61Ext2) -> bool {
    is_canonical_fp61(x.c0) && is_canonical_fp61(x.c1)
}

pub open spec fn fp61_add_spec(a: int, b: int) -> int {
    (a + b) % p61()
}

pub open spec fn fp61_sub_spec(a: int, b: int) -> int {
    (a - b) % p61()
}

pub open spec fn fp61_mul_spec(a: int, b: int) -> int {
    (a * b) % p61()
}

pub open spec fn ext2_mul_c0_spec(a: Fp61Ext2, b: Fp61Ext2) -> int {
    ((a.c0 as int) * (b.c0 as int) - (a.c1 as int) * (b.c1 as int)) % p61()
}

pub open spec fn ext2_mul_c1_spec(a: Fp61Ext2, b: Fp61Ext2) -> int {
    ((a.c0 as int) * (b.c1 as int) + (a.c1 as int) * (b.c0 as int)) % p61()
}

pub open spec fn valid_spdz_mac_fp61(delta: u64, z: u64, m: u64) -> bool {
    is_canonical_fp61(delta)
        && is_canonical_fp61(z)
        && is_canonical_fp61(m)
        && (m as int) == fp61_mul_spec(delta as int, z as int)
}

pub open spec fn spdz_forgery_fp61(delta: u64, ez: u64, em: u64) -> bool {
    is_canonical_fp61(delta)
        && is_canonical_fp61(ez)
        && is_canonical_fp61(em)
        && fp61_mul_spec(delta as int, ez as int) != (em as int)
}

pub open spec fn valid_spdz_mac_ext2(delta: Fp61Ext2, z: Fp61Ext2, m: Fp61Ext2) -> bool {
    is_canonical_ext2(delta)
        && is_canonical_ext2(z)
        && is_canonical_ext2(m)
        && (m.c0 as int) == ext2_mul_c0_spec(delta, z)
        && (m.c1 as int) == ext2_mul_c1_spec(delta, z)
}

pub open spec fn spdz_forgery_ext2(delta: Fp61Ext2, ez: Fp61Ext2, em: Fp61Ext2) -> bool {
    is_canonical_ext2(delta)
        && is_canonical_ext2(ez)
        && is_canonical_ext2(em)
        && (ext2_mul_c0_spec(delta, ez) != (em.c0 as int)
            || ext2_mul_c1_spec(delta, ez) != (em.c1 as int))
}

proof fn lemma_div_mod_identity(x: int, m: int) by (nonlinear_arith)
    requires
        m > 0,
    ensures
        x == (x / m) * m + (x % m),
        0 <= x % m,
        x % m < m,
{
}

proof fn lemma_product_bound(a: u64, b: u64) by (nonlinear_arith)
    requires
        a < 2305843009213693951u64,
        b < 2305843009213693951u64,
    ensures
        (a as int) * (b as int) <= 5316911983139663482391856204266602500int,
{
}

proof fn lemma_u128_split_61(p: u128)
    requires
        p <= 5316911983139663482391856204266602500u128,
    ensures
        (p & 2305843009213693951u128) == p % 2305843009213693952u128,
        (p >> 61u128) == p / 2305843009213693952u128,
        (p & 2305843009213693951u128) <= 2305843009213693951u128,
        (p >> 61u128) <= 2305843009213693948u128,
{
    assert((p & 2305843009213693951u128) == p % 2305843009213693952u128) by (bit_vector);
    assert((p >> 61u128) == p / 2305843009213693952u128) by (bit_vector);
    assert((p & 2305843009213693951u128) <= 2305843009213693951u128) by (bit_vector);
    assert(
        p <= 5316911983139663482391856204266602500u128
            ==> (p >> 61u128) <= 2305843009213693948u128
    ) by (bit_vector);
}

proof fn lemma_u64_fold_61(s0: u64)
    requires
        s0 <= 4611686018427387899u64,
    ensures
        (s0 & 2305843009213693951u64) == s0 % 2305843009213693952u64,
        (s0 >> 61u64) == s0 / 2305843009213693952u64,
        (s0 >> 61u64) <= 1u64,
        (s0 & 2305843009213693951u64) <= 2305843009213693951u64,
        ((s0 & 2305843009213693951u64) as int) + ((s0 >> 61u64) as int)
            <= 2305843009213693951int,
{
    assert((s0 & 2305843009213693951u64) == s0 % 2305843009213693952u64) by (bit_vector);
    assert((s0 >> 61u64) == s0 / 2305843009213693952u64) by (bit_vector);
    assert(s0 <= 4611686018427387899u64 ==> (s0 >> 61u64) <= 1u64) by (bit_vector);
    assert((s0 & 2305843009213693951u64) <= 2305843009213693951u64) by (bit_vector);
    lemma_div_mod_identity(s0 as int, 2305843009213693952int);
    let lo: int = (s0 & 2305843009213693951u64) as int;
    let hi: int = (s0 >> 61u64) as int;
    assert(hi * 2305843009213693952int + lo == s0 as int);
    if hi == 0 {
        assert(lo <= 2305843009213693951int);
        assert(lo + hi <= 2305843009213693951int);
    } else {
        assert(hi == 1int);
        assert(lo == (s0 as int) - 2305843009213693952int);
        assert(lo <= 2305843009213693947int);
        assert(lo + hi <= 2305843009213693948int);
    }
}

proof fn lemma_mod_add_multiple(s: int, k: int, m: int) by (nonlinear_arith)
    requires
        m > 0,
    ensures
        (k * m + s) % m == s % m,
{
    let q = s / m;
    let r = s % m;
    let total = k * m + s;
    let q2 = total / m;
    let r2 = total % m;
    assert(s == q * m + r);
    assert(0 <= r && r < m);
    assert(total == (k + q) * m + r);
    assert(total == q2 * m + r2);
    assert(0 <= r2 && r2 < m);
    if q2 > k + q {
        assert(q2 >= k + q + 1);
        assert(q2 * m >= (k + q + 1) * m);
        assert(q2 * m + r2 >= (k + q) * m + m);
        assert(false);
    }
    if q2 < k + q {
        assert(q2 <= k + q - 1);
        assert(q2 * m <= (k + q - 1) * m);
        assert(q2 * m + r2 < (k + q) * m);
        assert(false);
    }
    assert(q2 == k + q);
    assert(r2 == r);
}

proof fn lemma_mod_small(x: int, m: int) by (nonlinear_arith)
    requires
        0 <= x,
        x < m,
    ensures
        x % m == x,
{
    let q = x / m;
    let r = x % m;
    assert(x == q * m + r);
    assert(0 <= r && r < m);
    if q >= 1 {
        assert(q * m >= m);
        assert(q * m + r >= m);
        assert(false);
    }
    if q <= -1 {
        assert(q * m <= -m);
        assert(q * m + r < 0);
        assert(false);
    }
    assert(q == 0);
    assert(r == x);
}

proof fn lemma_mersenne_fold_congruence(x: int, hi: int, lo: int)
    requires
        x == hi * 2305843009213693952int + lo,
    ensures
        x % p61() == (lo + hi) % p61(),
{
    assert(x == hi * p61() + (lo + hi));
    lemma_mod_add_multiple(lo + hi, hi, p61());
}

proof fn lemma_add_split_identity(x: int, y: int, qx: int, rx: int, qy: int, ry: int, m: int)
    by (nonlinear_arith)
    requires
        x == qx * m + rx,
        y == qy * m + ry,
    ensures
        x + y == (qx + qy) * m + (rx + ry),
{
}

proof fn lemma_sub_split_identity(x: int, y: int, qx: int, rx: int, qy: int, ry: int, m: int)
    by (nonlinear_arith)
    requires
        x == qx * m + rx,
        y == qy * m + ry,
    ensures
        x - y == (qx - qy) * m + (rx - ry),
{
}

proof fn lemma_mul_split_identity(x: int, y: int, qx: int, rx: int, qy: int, ry: int, m: int)
    requires
        x == qx * m + rx,
        y == qy * m + ry,
    ensures
        x * y == (qx * qy * m + qx * ry + qy * rx) * m + rx * ry,
{
    assert(x * y == (qx * m + rx) * (qy * m + ry)) by (nonlinear_arith)
        requires x == qx * m + rx, y == qy * m + ry;
    assert((qx * m + rx) * (qy * m + ry) == (qx * m) * (qy * m) + (qx * m) * ry + rx * (qy * m) + rx * ry) by (nonlinear_arith);
    assert((qx * m) * (qy * m) + (qx * m) * ry + rx * (qy * m) == (qx * qy * m + qx * ry + qy * rx) * m) by (nonlinear_arith);
}

proof fn lemma_mod_add_congruence(x: int, y: int, m: int)
    requires
        m > 0,
    ensures
        ((x % m) + (y % m)) % m == (x + y) % m,
{
    lemma_div_mod_identity(x, m);
    lemma_div_mod_identity(y, m);
    let qx = x / m;
    let rx = x % m;
    let qy = y / m;
    let ry = y % m;
    lemma_add_split_identity(x, y, qx, rx, qy, ry, m);
    lemma_mod_add_multiple(rx + ry, qx + qy, m);
}

proof fn lemma_mod_sub_congruence(x: int, y: int, m: int)
    requires
        m > 0,
    ensures
        ((x % m) - (y % m)) % m == (x - y) % m,
{
    lemma_div_mod_identity(x, m);
    lemma_div_mod_identity(y, m);
    let qx = x / m;
    let rx = x % m;
    let qy = y / m;
    let ry = y % m;
    lemma_sub_split_identity(x, y, qx, rx, qy, ry, m);
    lemma_mod_add_multiple(rx - ry, qx - qy, m);
}

proof fn lemma_mod_mul_congruence(x: int, y: int, m: int)
    requires
        m > 0,
    ensures
        ((x % m) * (y % m)) % m == (x * y) % m,
{
    lemma_div_mod_identity(x, m);
    lemma_div_mod_identity(y, m);
    let qx = x / m;
    let rx = x % m;
    let qy = y / m;
    let ry = y % m;
    lemma_mul_split_identity(x, y, qx, rx, qy, ry, m);
    lemma_mod_add_multiple(rx * ry, qx * qy * m + qx * ry + qy * rx, m);
}

proof fn lemma_diff_mod_zero_implies_eq(x: int, y: int, m: int)
    requires
        m > 0,
        0 <= x,
        x < m,
        0 <= y,
        y < m,
        (x - y) % m == 0,
    ensures
        x == y,
{
    if x >= y {
        assert(0 <= x - y && x - y < m);
        lemma_mod_small(x - y, m);
        assert(x - y == 0);
    } else {
        assert(0 < x - y + m && x - y + m < m);
        assert(x - y == (-1int) * m + (x - y + m));
        lemma_mod_add_multiple(x - y + m, -1int, m);
        lemma_mod_small(x - y + m, m);
        assert((x - y) % m == x - y + m);
        assert(false);
    }
}

proof fn lemma_mul_comm_int(a: int, b: int) by (nonlinear_arith)
    ensures
        a * b == b * a,
{
}

proof fn lemma_karatsuba_poly_identity(a0: int, a1: int, b0: int, b1: int) by (nonlinear_arith)
    ensures
        ((a0 + a1) * (b0 + b1) - a0 * b0) - a1 * b1 == a0 * b1 + a1 * b0,
{
}

proof fn lemma_spdz_fp61_poly_identity(delta: int, z: int, ez: int, em: int) by (nonlinear_arith)
    ensures
        (delta * z + em) - delta * (z + ez) == em - delta * ez,
{
}

proof fn lemma_spdz_ext2_poly_identity(
    d0: int,
    d1: int,
    z0: int,
    z1: int,
    ez0: int,
    ez1: int,
    em0: int,
    em1: int,
) by (nonlinear_arith)
    ensures
        ((d0 * z0 - d1 * z1) + em0) - (d0 * (z0 + ez0) - d1 * (z1 + ez1))
            == em0 - (d0 * ez0 - d1 * ez1),
        ((d0 * z1 + d1 * z0) + em1) - (d0 * (z1 + ez1) + d1 * (z0 + ez0))
            == em1 - (d0 * ez1 + d1 * ez0),
{
}

pub fn fp61_add_verified(a: u64, b: u64) -> (res: u64)
    requires
        is_canonical_fp61(a),
        is_canonical_fp61(b),
    ensures
        is_canonical_fp61(res),
        res as int == fp61_add_spec(a as int, b as int),
{
    let s: u64 = a + b;
    let res: u64 = if s >= P61_U64 { s - P61_U64 } else { s };
    proof {
        if s >= P61_U64 {
            assert(0 <= (res as int) && (res as int) < p61());
            assert((s as int) == 1int * p61() + (res as int));
            lemma_mod_add_multiple(res as int, 1int, p61());
            lemma_mod_small(res as int, p61());
        } else {
            assert(0 <= (res as int) && (res as int) < p61());
            lemma_mod_small(res as int, p61());
        }
    }
    res
}

pub fn fp61_sub_verified(a: u64, b: u64) -> (res: u64)
    requires
        is_canonical_fp61(a),
        is_canonical_fp61(b),
    ensures
        is_canonical_fp61(res),
        res as int == fp61_sub_spec(a as int, b as int),
{
    let res: u64 = if a >= b { a - b } else { a + (P61_U64 - b) };
    proof {
        if a >= b {
            assert(0 <= (res as int) && (res as int) < p61());
            lemma_mod_small(res as int, p61());
        } else {
            assert(0 <= (res as int) && (res as int) < p61());
            assert((a as int) - (b as int) == (-1int) * p61() + (res as int));
            lemma_mod_add_multiple(res as int, -1int, p61());
            lemma_mod_small(res as int, p61());
        }
    }
    res
}

pub fn fp61_mul_verified(a: u64, b: u64) -> (res: u64)
    requires
        is_canonical_fp61(a),
        is_canonical_fp61(b),
    ensures
        is_canonical_fp61(res),
        res as int == fp61_mul_spec(a as int, b as int),
{
    proof {
        lemma_product_bound(a, b);
    }
    let p: u128 = (a as u128) * (b as u128);
    proof {
        assert(p as int == (a as int) * (b as int));
        assert(p <= P_MAX_U128);
        lemma_u128_split_61(p);
        lemma_div_mod_identity(p as int, 2305843009213693952int);
    }
    let p_lo: u64 = (p & 2305843009213693951u128) as u64;
    let p_hi: u64 = (p >> 61u128) as u64;
    proof {
        assert(p_lo <= P61_U64);
        assert(p_hi <= P_HI_MAX_U64);
        assert((p_hi as int) * 2305843009213693952int + (p_lo as int) == p as int);
        assert((p_lo as int) + (p_hi as int) <= S0_MAX_U64 as int);
        lemma_mersenne_fold_congruence(p as int, p_hi as int, p_lo as int);
    }
    let s0: u64 = p_lo + p_hi;
    proof {
        assert(s0 <= S0_MAX_U64);
        assert((s0 as int) % p61() == (p as int) % p61());
        lemma_u64_fold_61(s0);
        lemma_div_mod_identity(s0 as int, 2305843009213693952int);
    }
    let s1_lo: u64 = s0 & 2305843009213693951u64;
    let s1_hi: u64 = s0 >> 61u64;
    proof {
        assert((s1_hi as int) * 2305843009213693952int + (s1_lo as int) == s0 as int);
        assert((s1_lo as int) + (s1_hi as int) <= P61_U64 as int);
        lemma_mersenne_fold_congruence(s0 as int, s1_hi as int, s1_lo as int);
    }
    let s1: u64 = s1_lo + s1_hi;
    proof {
        assert(s1 <= P61_U64);
        assert((s1 as int) % p61() == (s0 as int) % p61());
    }
    let res: u64 = if s1 == P61_U64 { 0u64 } else { s1 };
    proof {
        if s1 == P61_U64 {
            assert((s1 as int) == 1int * p61() + 0int);
            lemma_mod_add_multiple(0int, 1int, p61());
            lemma_mod_small(0int, p61());
            assert((s1 as int) % p61() == 0int);
        } else {
            assert(0 <= (s1 as int) && (s1 as int) < p61());
            lemma_mod_small(s1 as int, p61());
        }
        assert(res as int == (s1 as int) % p61());
        assert(res as int == fp61_mul_spec(a as int, b as int));
    }
    res
}

pub fn ext2_add_verified(a: Fp61Ext2, b: Fp61Ext2) -> (res: Fp61Ext2)
    requires
        is_canonical_ext2(a),
        is_canonical_ext2(b),
    ensures
        is_canonical_ext2(res),
        res.c0 as int == fp61_add_spec(a.c0 as int, b.c0 as int),
        res.c1 as int == fp61_add_spec(a.c1 as int, b.c1 as int),
{
    Fp61Ext2 {
        c0: fp61_add_verified(a.c0, b.c0),
        c1: fp61_add_verified(a.c1, b.c1),
    }
}

pub fn ext2_sub_verified(a: Fp61Ext2, b: Fp61Ext2) -> (res: Fp61Ext2)
    requires
        is_canonical_ext2(a),
        is_canonical_ext2(b),
    ensures
        is_canonical_ext2(res),
        res.c0 as int == fp61_sub_spec(a.c0 as int, b.c0 as int),
        res.c1 as int == fp61_sub_spec(a.c1 as int, b.c1 as int),
{
    Fp61Ext2 {
        c0: fp61_sub_verified(a.c0, b.c0),
        c1: fp61_sub_verified(a.c1, b.c1),
    }
}

pub fn ext2_mul_karatsuba_verified(a: Fp61Ext2, b: Fp61Ext2) -> (res: Fp61Ext2)
    requires
        is_canonical_ext2(a),
        is_canonical_ext2(b),
    ensures
        is_canonical_ext2(res),
        res.c0 as int == ext2_mul_c0_spec(a, b),
        res.c1 as int == ext2_mul_c1_spec(a, b),
{
    let t0: u64 = fp61_mul_verified(a.c0, b.c0);
    let t1: u64 = fp61_mul_verified(a.c1, b.c1);
    let sa: u64 = fp61_add_verified(a.c0, a.c1);
    let sb: u64 = fp61_add_verified(b.c0, b.c1);
    let t2: u64 = fp61_mul_verified(sa, sb);
    let c0: u64 = fp61_sub_verified(t0, t1);
    let c1_tmp: u64 = fp61_sub_verified(t2, t0);
    let c1: u64 = fp61_sub_verified(c1_tmp, t1);
    proof {
        let a0: int = a.c0 as int;
        let a1: int = a.c1 as int;
        let b0: int = b.c0 as int;
        let b1: int = b.c1 as int;
        lemma_mod_sub_congruence(a0 * b0, a1 * b1, p61());
        assert(c0 as int == ext2_mul_c0_spec(a, b));
        lemma_mod_mul_congruence(a0 + a1, b0 + b1, p61());
        assert(t2 as int == ((a0 + a1) * (b0 + b1)) % p61());
        lemma_mod_sub_congruence((a0 + a1) * (b0 + b1), a0 * b0, p61());
        assert(c1_tmp as int == ((a0 + a1) * (b0 + b1) - a0 * b0) % p61());
        lemma_mod_sub_congruence((a0 + a1) * (b0 + b1) - a0 * b0, a1 * b1, p61());
        lemma_karatsuba_poly_identity(a0, a1, b0, b1);
        assert(c1 as int == ext2_mul_c1_spec(a, b));
    }
    Fp61Ext2 { c0, c1 }
}

pub fn fp61_mul_commutativity_verified(a: u64, b: u64) -> (eq: bool)
    requires
        is_canonical_fp61(a),
        is_canonical_fp61(b),
    ensures
        eq,
{
    let ab = fp61_mul_verified(a, b);
    let ba = fp61_mul_verified(b, a);
    proof {
        lemma_mul_comm_int(a as int, b as int);
        assert(ab == ba);
    }
    ab == ba
}

pub fn ext2_mul_commutativity_verified(a: Fp61Ext2, b: Fp61Ext2) -> (eq: bool)
    requires
        is_canonical_ext2(a),
        is_canonical_ext2(b),
    ensures
        eq,
{
    let ab = ext2_mul_karatsuba_verified(a, b);
    let ba = ext2_mul_karatsuba_verified(b, a);
    proof {
        lemma_mul_comm_int(a.c0 as int, b.c0 as int);
        lemma_mul_comm_int(a.c1 as int, b.c1 as int);
        lemma_mul_comm_int(a.c0 as int, b.c1 as int);
        lemma_mul_comm_int(a.c1 as int, b.c0 as int);
        assert(ab.c0 == ba.c0);
        assert(ab.c1 == ba.c1);
    }
    ab.c0 == ba.c0 && ab.c1 == ba.c1
}

pub fn spdz_check_fp61_verified(delta: u64, z: u64, m: u64, ez: u64, em: u64) -> (residual: u64)
    requires
        valid_spdz_mac_fp61(delta, z, m),
        is_canonical_fp61(ez),
        is_canonical_fp61(em),
    ensures
        is_canonical_fp61(residual),
        residual as int == ((em as int) - (delta as int) * (ez as int)) % p61(),
        spdz_forgery_fp61(delta, ez, em) ==> residual != 0u64,
{
    let z_hat = fp61_add_verified(z, ez);
    let m_hat = fp61_add_verified(m, em);
    let dz_hat = fp61_mul_verified(delta, z_hat);
    let residual = fp61_sub_verified(m_hat, dz_hat);
    proof {
        let d_i: int = delta as int;
        let z_i: int = z as int;
        let ez_i: int = ez as int;
        let em_i: int = em as int;
        lemma_mod_small(d_i, p61());
        lemma_mod_small(em_i, p61());
        lemma_mod_mul_congruence(d_i, z_i + ez_i, p61());
        assert(dz_hat as int == (d_i * (z_i + ez_i)) % p61());
        lemma_mod_add_congruence(d_i * z_i, em_i, p61());
        assert(m_hat as int == (d_i * z_i + em_i) % p61());
        lemma_mod_sub_congruence(d_i * z_i + em_i, d_i * (z_i + ez_i), p61());
        lemma_spdz_fp61_poly_identity(d_i, z_i, ez_i, em_i);
        assert(residual as int == (em_i - d_i * ez_i) % p61());
        if spdz_forgery_fp61(delta, ez, em) {
            lemma_div_mod_identity(d_i * ez_i, p61());
            let t_i: int = (d_i * ez_i) % p61();
            assert(0 <= t_i && t_i < p61());
            lemma_mod_sub_congruence(em_i, d_i * ez_i, p61());
            assert(residual as int == (em_i - t_i) % p61());
            if residual == 0u64 {
                lemma_diff_mod_zero_implies_eq(em_i, t_i, p61());
                assert(false);
            }
        }
    }
    residual
}

pub fn spdz_check_ext2_verified(
    delta: Fp61Ext2,
    z: Fp61Ext2,
    m: Fp61Ext2,
    ez: Fp61Ext2,
    em: Fp61Ext2,
) -> (residual: Fp61Ext2)
    requires
        valid_spdz_mac_ext2(delta, z, m),
        is_canonical_ext2(ez),
        is_canonical_ext2(em),
    ensures
        is_canonical_ext2(residual),
        residual.c0 as int == ((em.c0 as int) - ext2_mul_c0_spec(delta, ez)) % p61(),
        residual.c1 as int == ((em.c1 as int) - ext2_mul_c1_spec(delta, ez)) % p61(),
        spdz_forgery_ext2(delta, ez, em) ==> (residual.c0 != 0u64 || residual.c1 != 0u64),
{
    let z_hat = ext2_add_verified(z, ez);
    let m_hat = ext2_add_verified(m, em);
    let dz_hat = ext2_mul_karatsuba_verified(delta, z_hat);
    let residual = ext2_sub_verified(m_hat, dz_hat);
    proof {
        let d0: int = delta.c0 as int;
        let d1: int = delta.c1 as int;
        let z0: int = z.c0 as int;
        let z1: int = z.c1 as int;
        let ez0: int = ez.c0 as int;
        let ez1: int = ez.c1 as int;
        let em0: int = em.c0 as int;
        let em1: int = em.c1 as int;

        lemma_mod_small(d0, p61());
        lemma_mod_small(d1, p61());
        lemma_mod_small(em0, p61());
        lemma_mod_small(em1, p61());

        lemma_mod_mul_congruence(d0, z0 + ez0, p61());
        lemma_mod_mul_congruence(d1, z1 + ez1, p61());
        lemma_mod_sub_congruence(d0 * (z_hat.c0 as int), d1 * (z_hat.c1 as int), p61());
        lemma_mod_sub_congruence(d0 * (z0 + ez0), d1 * (z1 + ez1), p61());
        assert(dz_hat.c0 as int == (d0 * (z0 + ez0) - d1 * (z1 + ez1)) % p61());

        lemma_mod_mul_congruence(d0, z1 + ez1, p61());
        lemma_mod_mul_congruence(d1, z0 + ez0, p61());
        lemma_mod_add_congruence(d0 * (z_hat.c1 as int), d1 * (z_hat.c0 as int), p61());
        lemma_mod_add_congruence(d0 * (z1 + ez1), d1 * (z0 + ez0), p61());
        assert(dz_hat.c1 as int == (d0 * (z1 + ez1) + d1 * (z0 + ez0)) % p61());

        lemma_mod_add_congruence(d0 * z0 - d1 * z1, em0, p61());
        assert(m_hat.c0 as int == ((d0 * z0 - d1 * z1) + em0) % p61());
        lemma_mod_add_congruence(d0 * z1 + d1 * z0, em1, p61());
        assert(m_hat.c1 as int == ((d0 * z1 + d1 * z0) + em1) % p61());

        lemma_mod_sub_congruence(
            (d0 * z0 - d1 * z1) + em0,
            d0 * (z0 + ez0) - d1 * (z1 + ez1),
            p61(),
        );
        lemma_mod_sub_congruence(
            (d0 * z1 + d1 * z0) + em1,
            d0 * (z1 + ez1) + d1 * (z0 + ez0),
            p61(),
        );
        lemma_spdz_ext2_poly_identity(d0, d1, z0, z1, ez0, ez1, em0, em1);

        lemma_div_mod_identity(d0 * ez0 - d1 * ez1, p61());
        lemma_div_mod_identity(d0 * ez1 + d1 * ez0, p61());
        let t0_i: int = ext2_mul_c0_spec(delta, ez);
        let t1_i: int = ext2_mul_c1_spec(delta, ez);
        assert(0 <= t0_i && t0_i < p61());
        assert(0 <= t1_i && t1_i < p61());
        lemma_mod_sub_congruence(em0, d0 * ez0 - d1 * ez1, p61());
        lemma_mod_sub_congruence(em1, d0 * ez1 + d1 * ez0, p61());
        assert(residual.c0 as int == (em0 - t0_i) % p61());
        assert(residual.c1 as int == (em1 - t1_i) % p61());

        if spdz_forgery_ext2(delta, ez, em) {
            if residual.c0 == 0u64 && residual.c1 == 0u64 {
                lemma_diff_mod_zero_implies_eq(em0, t0_i, p61());
                lemma_diff_mod_zero_implies_eq(em1, t1_i, p61());
                assert(false);
            }
        }
    }
    residual
}

}

fn main() {}