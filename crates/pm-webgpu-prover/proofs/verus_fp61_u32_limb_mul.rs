use vstd::prelude::*;

verus! {

#[derive(Copy, Clone)]
pub struct Fp61Limbs {
    pub lo: u32,
    pub hi: u32,
}

#[derive(Copy, Clone)]
pub struct Quad16 {
    pub l0: u32,
    pub l1: u32,
    pub l2: u32,
    pub l3: u32,
}

#[derive(Copy, Clone)]
pub struct Cols4 {
    pub c0: u32,
    pub c1: u32,
    pub c2: u32,
    pub c3: u32,
}

pub open spec fn p61_spec() -> nat {
    2_305_843_009_213_693_951nat
}

pub open spec fn b16_spec() -> nat {
    65_536nat
}

pub open spec fn b31_spec() -> nat {
    2_147_483_648nat
}

pub open spec fn b32_spec() -> nat {
    4_294_967_296nat
}

pub open spec fn b48_spec() -> nat {
    281_474_976_710_656nat
}

pub open spec fn b61_spec() -> nat {
    2_305_843_009_213_693_952nat
}

pub open spec fn b64_spec() -> nat {
    18_446_744_073_709_551_616nat
}

pub open spec fn limb_val(x: Fp61Limbs) -> nat {
    (x.lo as nat) + (x.hi as nat) * b31_spec()
}

pub open spec fn is_canonical_limb(x: Fp61Limbs) -> bool {
    x.lo < 2_147_483_648u32
        && x.hi < 1_073_741_824u32
        && limb_val(x) < p61_spec()
}

pub open spec fn quad16_val(q: Quad16) -> nat {
    (q.l0 as nat)
        + (q.l1 as nat) * b16_spec()
        + (q.l2 as nat) * b32_spec()
        + (q.l3 as nat) * b48_spec()
}

pub open spec fn cols4_val(c: Cols4) -> nat {
    (c.c0 as nat)
        + (c.c1 as nat) * b16_spec()
        + (c.c2 as nat) * b32_spec()
        + (c.c3 as nat) * b48_spec()
}

pub proof fn lemma_mod_add_multiple(x: nat, k: nat, m: nat)
    requires
        m > 0nat,
    ensures
        (x + k * m) % m == x % m,
    decreases k,
{
    if k == 0nat {
        assert(k * m == 0nat) by (nonlinear_arith) requires k == 0nat;
    } else {
        let km1: nat = (k - 1) as nat;
        lemma_mod_add_multiple(x, km1, m);
        assert(x + k * m == (x + km1 * m) + m) by (nonlinear_arith) requires k == km1 + 1nat;
        vstd::arithmetic::div_mod::lemma_mod_add_multiples_vanish((x + km1 * m) as int, m as int);
    }
}

pub proof fn lemma_row_expand(ai: nat, b: Quad16)
    ensures
        ai * quad16_val(b)
            == ai * (b.l0 as nat)
                + (ai * (b.l1 as nat)) * b16_spec()
                + (ai * (b.l2 as nat)) * b32_spec()
                + (ai * (b.l3 as nat)) * b48_spec(),
{
    let b0: nat = b.l0 as nat;
    let b1: nat = b.l1 as nat;
    let b2: nat = b.l2 as nat;
    let b3: nat = b.l3 as nat;
    let lo_part: nat = b0 + b1 * b16_spec();
    let hi_part: nat = b2 * b32_spec() + b3 * b48_spec();
    assert(ai * lo_part == ai * b0 + (ai * b1) * b16_spec()) by (nonlinear_arith) requires lo_part == b0 + b1 * b16_spec();
    assert(ai * hi_part == (ai * b2) * b32_spec() + (ai * b3) * b48_spec()) by (nonlinear_arith) requires hi_part == b2 * b32_spec() + b3 * b48_spec();
    assert(ai * (lo_part + hi_part) == ai * lo_part + ai * hi_part) by (nonlinear_arith);
}

pub proof fn lemma_poly_mul_rows(a: Quad16, bv: nat)
    ensures
        quad16_val(a) * bv
            == (a.l0 as nat) * bv
                + ((a.l1 as nat) * bv) * b16_spec()
                + ((a.l2 as nat) * bv) * b32_spec()
                + ((a.l3 as nat) * bv) * b48_spec(),
{
    let a0: nat = a.l0 as nat;
    let a1: nat = a.l1 as nat;
    let a2: nat = a.l2 as nat;
    let a3: nat = a.l3 as nat;
    let lo_a: nat = a0 + a1 * b16_spec();
    let hi_a: nat = a2 * b32_spec() + a3 * b48_spec();
    assert(lo_a * bv == a0 * bv + (a1 * bv) * b16_spec()) by (nonlinear_arith) requires lo_a == a0 + a1 * b16_spec();
    assert(hi_a * bv == (a2 * bv) * b32_spec() + (a3 * bv) * b48_spec()) by (nonlinear_arith) requires hi_a == a2 * b32_spec() + a3 * b48_spec();
    assert((lo_a + hi_a) * bv == lo_a * bv + hi_a * bv) by (nonlinear_arith);
}

pub proof fn lemma_mersenne_fold_8cols(lo4: Cols4, hi4: Cols4)
    ensures
        (cols4_val(lo4) + cols4_val(hi4) * b64_spec()) % p61_spec()
            == (cols4_val(lo4) + cols4_val(hi4) * 8nat) % p61_spec(),
{
    let lv: nat = cols4_val(lo4);
    let hv: nat = cols4_val(hi4);
    assert(b64_spec() == 8nat + 8nat * p61_spec());
    assert(lv + hv * b64_spec() == (lv + hv * 8nat) + (hv * 8nat) * p61_spec()) by (nonlinear_arith);
    lemma_mod_add_multiple(lv + hv * 8nat, hv * 8nat, p61_spec());
}

pub fn split_repack_bitvec_roundtrip(lo: u32, hi: u32) -> (res: (u32, u32))
    requires
        lo < 2_147_483_648u32,
        hi < 1_073_741_824u32,
    ensures
        res.0 == lo,
        res.1 == hi,
{
    let a0: u32 = lo & 0xFFFFu32;
    let a1: u32 = (lo >> 16u32) | ((hi & 1u32) << 15u32);
    let a2: u32 = (hi >> 1u32) & 0xFFFFu32;
    let a3: u32 = hi >> 17u32;
    let r_lo: u32 = a0 | ((a1 & 0x7FFFu32) << 16u32);
    let r_hi: u32 = (a1 >> 15u32) | (a2 << 1u32) | (a3 << 17u32);
    assert((lo < 2_147_483_648u32 && hi < 1_073_741_824u32) ==> (
        ((lo & 0xFFFFu32) | ((((lo >> 16u32) | ((hi & 1u32) << 15u32)) & 0x7FFFu32) << 16u32)) == lo
        && ((((lo >> 16u32) | ((hi & 1u32) << 15u32)) >> 15u32)
            | (((hi >> 1u32) & 0xFFFFu32) << 1u32)
            | ((hi >> 17u32) << 17u32)) == hi
    )) by (bit_vector);
    (r_lo, r_hi)
}

pub fn split_limbs_to_quad16(x: Fp61Limbs) -> (q: Quad16)
    requires
        is_canonical_limb(x),
    ensures
        q.l0 < 65_536u32,
        q.l1 < 65_536u32,
        q.l2 < 65_536u32,
        q.l3 < 8_192u32,
        quad16_val(q) == limb_val(x),
{
    let l0: u32 = x.lo % 65_536u32;
    let lo_hi: u32 = x.lo / 65_536u32;
    let hi_bit: u32 = x.hi % 2u32;
    let l1: u32 = lo_hi + hi_bit * 32_768u32;
    let hi_shr1: u32 = x.hi / 2u32;
    let l2: u32 = hi_shr1 % 65_536u32;
    let l3: u32 = hi_shr1 / 65_536u32;
    Quad16 { l0, l1, l2, l3 }
}

pub fn mul_u16_split(x: u32, y: u32) -> (lh: (u32, u32))
    requires
        x < 65_536u32,
        y < 65_536u32,
    ensures
        lh.0 < 65_536u32,
        lh.1 < 65_536u32,
        (lh.0 as nat) + (lh.1 as nat) * b16_spec() == (x as nat) * (y as nat),
{
    assert((x < 65_536u32 && y < 65_536u32) ==> ((x as nat) * (y as nat) <= 4_294_836_225nat)) by (nonlinear_arith);
    let p: u32 = x * y;
    (p % 65_536u32, p / 65_536u32)
}

pub fn mul_u13_split(x: u32, y: u32) -> (lh: (u32, u32))
    requires
        x < 8_192u32,
        y < 8_192u32,
    ensures
        lh.0 < 65_536u32,
        lh.1 < 1_024u32,
        (lh.0 as nat) + (lh.1 as nat) * b16_spec() == (x as nat) * (y as nat),
{
    assert((x < 8_192u32 && y < 8_192u32) ==> ((x as nat) * (y as nat) <= 67_092_481nat)) by (nonlinear_arith);
    let p: u32 = x * y;
    (p % 65_536u32, p / 65_536u32)
}

pub fn carry_fold_4limbs_to_fp61(s: Cols4) -> (res: Fp61Limbs)
    requires
        s.c0 <= 4_000_000u32,
        s.c1 <= 4_000_000u32,
        s.c2 <= 4_000_000u32,
        s.c3 <= 600_000u32,
    ensures
        is_canonical_limb(res),
        limb_val(res) == cols4_val(s) % p61_spec(),
{
    let t0: u32 = s.c0 % 65_536u32;
    let s1b: u32 = s.c1 + s.c0 / 65_536u32;
    let t1: u32 = s1b % 65_536u32;
    let s2b: u32 = s.c2 + s1b / 65_536u32;
    let t2: u32 = s2b % 65_536u32;
    let s3b: u32 = s.c3 + s2b / 65_536u32;
    let t3: u32 = s3b % 8_192u32;
    let top: u32 = s3b / 8_192u32;

    let ghost t_val: nat = (t0 as nat)
        + (t1 as nat) * b16_spec()
        + (t2 as nat) * b32_spec()
        + (t3 as nat) * b48_spec();
    assert(cols4_val(s) == t_val + (top as nat) * b61_spec());
    assert(b61_spec() == 1nat + p61_spec());
    assert(cols4_val(s) == (t_val + (top as nat)) + (top as nat) * p61_spec()) by (nonlinear_arith)
        requires
            cols4_val(s) == t_val + (top as nat) * b61_spec(),
            b61_spec() == 1nat + p61_spec(),
    ;
    proof {
        lemma_mod_add_multiple(t_val + (top as nat), top as nat, p61_spec());
    }

    let u0: u32 = t0 + top;
    let r0: u32 = u0 % 65_536u32;
    let u1: u32 = t1 + u0 / 65_536u32;
    let r1: u32 = u1 % 65_536u32;
    let u2: u32 = t2 + u1 / 65_536u32;
    let r2: u32 = u2 % 65_536u32;
    let u3: u32 = t3 + u2 / 65_536u32;
    let r3: u32 = u3 % 8_192u32;
    let top2: u32 = u3 / 8_192u32;

    let ghost r_val: nat = (r0 as nat)
        + (r1 as nat) * b16_spec()
        + (r2 as nat) * b32_spec()
        + (r3 as nat) * b48_spec();
    assert(top2 <= 1u32);
    assert(t_val + (top as nat) == r_val + (top2 as nat) * b61_spec());
    assert(t_val + (top as nat) == (r_val + (top2 as nat)) + (top2 as nat) * p61_spec()) by (nonlinear_arith)
        requires
            t_val + (top as nat) == r_val + (top2 as nat) * b61_spec(),
            b61_spec() == 1nat + p61_spec(),
    ;
    proof {
        lemma_mod_add_multiple(r_val + (top2 as nat), top2 as nat, p61_spec());
    }

    let lo_raw: u32 = r0 + (r1 % 32_768u32) * 65_536u32;
    let hi_raw: u32 = (r1 / 32_768u32) + r2 * 2u32 + r3 * 131_072u32;
    if top2 == 1u32 {
        assert(r1 == 0u32 && r2 == 0u32 && r3 == 0u32 && r0 <= 73u32);
        let res = Fp61Limbs { lo: lo_raw + 1u32, hi: hi_raw };
        assert(limb_val(res) == r_val + 1nat);
        res
    } else if lo_raw == 2_147_483_647u32 && hi_raw == 1_073_741_823u32 {
        let res = Fp61Limbs { lo: 0u32, hi: 0u32 };
        assert(r_val == p61_spec());
        res
    } else {
        let res = Fp61Limbs { lo: lo_raw, hi: hi_raw };
        assert(limb_val(res) == r_val);
        res
    }
}

pub fn fp61_mul_u32_verified(a: Fp61Limbs, b: Fp61Limbs) -> (res: Fp61Limbs)
    requires
        is_canonical_limb(a),
        is_canonical_limb(b),
    ensures
        is_canonical_limb(res),
        limb_val(res) == (limb_val(a) * limb_val(b)) % p61_spec(),
{
    let qa = split_limbs_to_quad16(a);
    let qb = split_limbs_to_quad16(b);

    let p00 = mul_u16_split(qa.l0, qb.l0);
    let p01 = mul_u16_split(qa.l0, qb.l1);
    let p02 = mul_u16_split(qa.l0, qb.l2);
    let p03 = mul_u16_split(qa.l0, qb.l3);

    let p10 = mul_u16_split(qa.l1, qb.l0);
    let p11 = mul_u16_split(qa.l1, qb.l1);
    let p12 = mul_u16_split(qa.l1, qb.l2);
    let p13 = mul_u16_split(qa.l1, qb.l3);

    let p20 = mul_u16_split(qa.l2, qb.l0);
    let p21 = mul_u16_split(qa.l2, qb.l1);
    let p22 = mul_u16_split(qa.l2, qb.l2);
    let p23 = mul_u16_split(qa.l2, qb.l3);

    let p30 = mul_u16_split(qa.l3, qb.l0);
    let p31 = mul_u16_split(qa.l3, qb.l1);
    let p32 = mul_u16_split(qa.l3, qb.l2);
    let p33 = mul_u13_split(qa.l3, qb.l3);

    let lo4 = Cols4 {
        c0: p00.0,
        c1: p00.1 + p01.0 + p10.0,
        c2: p01.1 + p10.1 + p02.0 + p11.0 + p20.0,
        c3: p02.1 + p11.1 + p20.1 + p03.0 + p12.0 + p21.0 + p30.0,
    };
    let hi4 = Cols4 {
        c0: p03.1 + p12.1 + p21.1 + p30.1 + p13.0 + p22.0 + p31.0,
        c1: p13.1 + p22.1 + p31.1 + p23.0 + p32.0,
        c2: p23.1 + p32.1 + p33.0,
        c3: p33.1,
    };

    proof {
        lemma_poly_mul_rows(qa, quad16_val(qb));
        lemma_row_expand(qa.l0 as nat, qb);
        lemma_row_expand(qa.l1 as nat, qb);
        lemma_row_expand(qa.l2 as nat, qb);
        lemma_row_expand(qa.l3 as nat, qb);

        let r0: nat = (p00.0 as nat) + (p00.1 as nat) * b16_spec()
            + ((p01.0 as nat) + (p01.1 as nat) * b16_spec()) * b16_spec()
            + ((p02.0 as nat) + (p02.1 as nat) * b16_spec()) * b32_spec()
            + ((p03.0 as nat) + (p03.1 as nat) * b16_spec()) * b48_spec();
        let r1: nat = (p10.0 as nat) + (p10.1 as nat) * b16_spec()
            + ((p11.0 as nat) + (p11.1 as nat) * b16_spec()) * b16_spec()
            + ((p12.0 as nat) + (p12.1 as nat) * b16_spec()) * b32_spec()
            + ((p13.0 as nat) + (p13.1 as nat) * b16_spec()) * b48_spec();
        let r2: nat = (p20.0 as nat) + (p20.1 as nat) * b16_spec()
            + ((p21.0 as nat) + (p21.1 as nat) * b16_spec()) * b16_spec()
            + ((p22.0 as nat) + (p22.1 as nat) * b16_spec()) * b32_spec()
            + ((p23.0 as nat) + (p23.1 as nat) * b16_spec()) * b48_spec();
        let r3: nat = (p30.0 as nat) + (p30.1 as nat) * b16_spec()
            + ((p31.0 as nat) + (p31.1 as nat) * b16_spec()) * b16_spec()
            + ((p32.0 as nat) + (p32.1 as nat) * b16_spec()) * b32_spec()
            + ((p33.0 as nat) + (p33.1 as nat) * b16_spec()) * b48_spec();

        assert((qa.l0 as nat) * quad16_val(qb) == r0);
        assert((qa.l1 as nat) * quad16_val(qb) == r1);
        assert((qa.l2 as nat) * quad16_val(qb) == r2);
        assert((qa.l3 as nat) * quad16_val(qb) == r3);
        assert(r0 + r1 * b16_spec() + r2 * b32_spec() + r3 * b48_spec() == cols4_val(lo4) + cols4_val(hi4) * b64_spec());
        assert(quad16_val(qa) * quad16_val(qb) == cols4_val(lo4) + cols4_val(hi4) * b64_spec());
        lemma_mersenne_fold_8cols(lo4, hi4);
    }

    let folded = Cols4 {
        c0: lo4.c0 + hi4.c0 * 8u32,
        c1: lo4.c1 + hi4.c1 * 8u32,
        c2: lo4.c2 + hi4.c2 * 8u32,
        c3: lo4.c3 + hi4.c3 * 8u32,
    };
    assert(cols4_val(folded) == cols4_val(lo4) + cols4_val(hi4) * 8nat);
    carry_fold_4limbs_to_fp61(folded)
}

}