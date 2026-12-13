use vstd::prelude::*;

verus! {

pub spec const LORA_RANK: nat = 16;
pub spec const Q824_FRAC_BITS: nat = 24;
pub spec const Q824_ONE: nat = 16_777_216;
pub spec const PIR_MAX_SHARDS: nat = 64;
pub spec const PIR_VECTOR_DIM: nat = 16;
pub spec const PIR_DIGEST_U32_WORDS: nat = 8;
pub spec const DCF_DOMAIN_SIZE: nat = 16_384;
pub spec const P61: nat = 2_305_843_009_213_693_951;

#[derive(Copy, Clone)]
pub struct LoraRank16ShapeSpec {
    pub in_dim: u32,
    pub out_dim: u32,
    pub rank: u32,
    pub frac_bits: u32,
}

#[derive(Copy, Clone)]
pub struct PirQueryBoundsSpec {
    pub target_idx: u16,
    pub num_shards: u16,
    pub vector_dim: u16,
}

pub open spec fn fp_add_spec(a: nat, b: nat) -> nat {
    (a + b) % P61
}

pub open spec fn fp_neg_spec(a: nat) -> nat {
    let r = a % P61;
    if r == 0nat { 0nat } else { (P61 - r) as nat }
}

pub open spec fn fp_sub_spec(a: nat, b: nat) -> nat {
    fp_add_spec(a, fp_neg_spec(b))
}

pub open spec fn ind_lt_spec(x: nat, alpha: nat) -> int {
    if x < alpha { 1int } else { 0int }
}

pub open spec fn point_eq_spec(x: nat, target: nat) -> int {
    if x == target { 1int } else { 0int }
}

pub proof fn lemma_mod_add_multiple_p61(x: nat, k: nat)
    ensures
        (x + k * P61) % P61 == x % P61,
{
    let m: nat = P61;
    vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(k as int, x as int, m as int);
    assert((k as int) * (m as int) + (x as int) == (x + k * m) as int) by (nonlinear_arith);
}

pub proof fn lemma_mod_reduce_add_p61(a: nat, b: nat)
    ensures
        ((a % P61) + b) % P61 == (a + b) % P61,
        (b + (a % P61)) % P61 == (b + a) % P61,
{
    let m: nat = P61;
    let q: nat = a / m;
    let r: nat = a % m;
    assert((m > 0nat && q == a / m && r == a % m) ==> (a == q * m + r && r < m))
        by (nonlinear_arith);
    assert(a + b == (r + b) + q * m);
    lemma_mod_add_multiple_p61(r + b, q);
    assert(b + (a % m) == (a % m) + b);
    assert(b + a == a + b);
}

pub proof fn lemma_lora_rank16_matrix_flattening_bounds(
    r: nat,
    c: nat,
    o: nat,
    d_in: nat,
    d_out: nat,
)
    requires
        r < LORA_RANK,
        c < d_in,
        o < d_out,
    ensures
        r * d_in + c < LORA_RANK * d_in,
        o * LORA_RANK + r < d_out * LORA_RANK,
        LORA_RANK == 16nat,
        Q824_FRAC_BITS == 24nat,
        Q824_ONE == 16_777_216nat,
{
    assert((r + 1nat) * d_in <= 16nat * d_in) by (nonlinear_arith)
        requires
            r + 1nat <= 16nat,
    ;
    assert(r * d_in + d_in == (r + 1nat) * d_in) by (nonlinear_arith);
}

pub proof fn lemma_frozen_base_lut4_group_flattening_bounds(
    o: nat,
    g: nat,
    lane: nat,
    d_out: nat,
    groups: nat,
)
    requires
        o < d_out,
        g < groups,
        lane < 4nat,
    ensures
        o * groups + g < d_out * groups,
        o * (groups * 4nat) + g * 4nat + lane < d_out * (groups * 4nat),
{
    assert((o + 1nat) * groups <= d_out * groups) by (nonlinear_arith)
        requires
            o + 1nat <= d_out,
    ;
    assert(o * groups + groups == (o + 1nat) * groups) by (nonlinear_arith);
    let d_in: nat = groups * 4nat;
    let col: nat = g * 4nat + lane;
    assert(col < d_in);
    assert((o + 1nat) * d_in <= d_out * d_in) by (nonlinear_arith)
        requires
            o + 1nat <= d_out,
    ;
    assert(o * d_in + d_in == (o + 1nat) * d_in) by (nonlinear_arith);
}

pub proof fn lemma_pir_shard_and_vector_bounds(
    target: nat,
    num_shards: nat,
    dim_idx: nat,
    digest_word_idx: nat,
)
    requires
        0nat < num_shards,
        num_shards <= PIR_MAX_SHARDS,
        target < num_shards,
        dim_idx < PIR_VECTOR_DIM,
        digest_word_idx < PIR_DIGEST_U32_WORDS,
    ensures
        0nat <= target,
        target < PIR_MAX_SHARDS,
        target + 1nat <= PIR_MAX_SHARDS,
        target + 1nat < DCF_DOMAIN_SIZE,
        dim_idx < 16nat,
        digest_word_idx * 4nat + 4nat <= 32nat,
{
}

pub proof fn lemma_dpf_point_indicator_exact(x: nat, t: nat)
    requires
        x < DCF_DOMAIN_SIZE,
        t + 1nat < DCF_DOMAIN_SIZE,
    ensures
        ind_lt_spec(x, t + 1nat) - ind_lt_spec(x, t) == point_eq_spec(x, t),
{
    if x < t {
        assert(ind_lt_spec(x, t + 1nat) == 1int);
        assert(ind_lt_spec(x, t) == 1int);
        assert(point_eq_spec(x, t) == 0int);
    } else if x == t {
        assert(ind_lt_spec(x, t + 1nat) == 1int);
        assert(ind_lt_spec(x, t) == 0int);
        assert(point_eq_spec(x, t) == 1int);
    } else {
        assert(ind_lt_spec(x, t + 1nat) == 0int);
        assert(ind_lt_spec(x, t) == 0int);
        assert(point_eq_spec(x, t) == 0int);
    }
}

pub proof fn lemma_fp61_additive_share_reconstruction(secret: nat, mask: nat)
    requires
        secret < P61,
        mask < P61,
    ensures
        fp_add_spec(mask, fp_sub_spec(secret, mask)) == secret,
{
    let m: nat = P61;
    let nm: nat = fp_neg_spec(mask);
    let km: nat = if mask == 0nat { 0nat } else { 1nat };
    assert(mask + nm == km * m);
    let s1: nat = fp_sub_spec(secret, mask);
    assert(s1 == (secret + nm) % m);
    lemma_mod_reduce_add_p61(secret + nm, mask);
    assert((mask + s1) % m == (mask + (secret + nm)) % m);
    assert(mask + (secret + nm) == secret + km * m);
    lemma_mod_add_multiple_p61(secret, km);
    assert(secret % m == secret);
}

#[verifier::rlimit(30)]
pub proof fn lemma_dpf_two_party_fp61_point_share_reconstruction(
    x: nat,
    t: nat,
    n0: nat,
    n1: nat,
    c0: nat,
    c1: nat,
)
    requires
        x < DCF_DOMAIN_SIZE,
        t + 1nat < DCF_DOMAIN_SIZE,
        n0 < P61,
        n1 < P61,
        c0 < P61,
        c1 < P61,
        fp_add_spec(n0, n1) == (if x < t + 1nat { 1nat } else { 0nat }),
        fp_add_spec(c0, c1) == (if x < t { 1nat } else { 0nat }),
    ensures
        fp_add_spec(fp_sub_spec(n0, c0), fp_sub_spec(n1, c1))
            == (if x == t { 1nat } else { 0nat }),
{
    let m: nat = P61;
    let ind_n: nat = if x < t + 1nat { 1nat } else { 0nat };
    let ind_c: nat = if x < t { 1nat } else { 0nat };
    let pt: nat = if x == t { 1nat } else { 0nat };
    assert(ind_n == ind_c + pt);

    let kn: nat = if n0 + n1 < m { 0nat } else { 1nat };
    assert(n0 + n1 == ind_n + kn * m);
    let kc: nat = if c0 + c1 < m { 0nat } else { 1nat };
    assert(c0 + c1 == ind_c + kc * m);

    let nc0: nat = fp_neg_spec(c0);
    let nc1: nat = fp_neg_spec(c1);
    let w0: nat = fp_sub_spec(n0, c0);
    let w1: nat = fp_sub_spec(n1, c1);
    lemma_mod_reduce_add_p61(n0 + nc0, w1);
    assert((w0 + w1) % m == (w1 + (n0 + nc0)) % m);
    lemma_mod_reduce_add_p61(n1 + nc1, n0 + nc0);
    let total: nat = n1 + nc1 + (n0 + nc0);
    assert((w0 + w1) % m == total % m);

    if c0 == 0nat && c1 == 0nat {
        assert(nc0 == 0nat && nc1 == 0nat && ind_c == 0nat);
        assert(total == pt + kn * m);
        lemma_mod_add_multiple_p61(pt, kn);
    } else if c0 == 0nat && c1 > 0nat {
        assert(kc == 0nat && c1 == 1nat && ind_c == 1nat);
        assert(nc0 == 0nat && nc1 == (m - 1nat) as nat);
        assert(total == pt + (kn + 1nat) * m);
        lemma_mod_add_multiple_p61(pt, kn + 1nat);
    } else if c0 > 0nat && c1 == 0nat {
        assert(kc == 0nat && c0 == 1nat && ind_c == 1nat);
        assert(nc1 == 0nat && nc0 == (m - 1nat) as nat);
        assert(total == pt + (kn + 1nat) * m);
        lemma_mod_add_multiple_p61(pt, kn + 1nat);
    } else {
        assert(c0 + c1 >= 2nat);
        assert(kc == 1nat);
        assert(c0 + c1 == ind_c + m);
        assert(nc0 + nc1 == (m - ind_c) as nat);
        assert(total == pt + (kn + 1nat) * m);
        lemma_mod_add_multiple_p61(pt, kn + 1nat);
    }
    assert(pt < m);
    assert(pt % m == pt);
}

proof fn lemma_sq_mul_comm(u: nat, v: nat)
    ensures
        (u * v) * (u * v) == (u * u) * (v * v),
{
    assert((u * v) * (u * v) == (u * u) * (v * v)) by (nonlinear_arith);
}

proof fn lemma_monotone_sq(a: nat, b: nat)
    requires
        a <= b,
    ensures
        a * a <= b * b,
{
    assert((a <= b) ==> a * a <= b * b) by (nonlinear_arith);
}

proof fn lemma_cancel_pos_factor(a: nat, b: nat, k: nat)
    requires
        k > 0nat,
        a * k <= k * b,
    ensures
        a <= b,
{
    assert((k > 0nat && a * k <= k * b) ==> a <= b) by (nonlinear_arith);
}

pub proof fn lemma_byzantine_clip_coord_sq_bound(
    mag: nat,
    max_norm: nat,
    norm_ceil: nat,
)
    requires
        norm_ceil > 0nat,
    ensures
        ({
            let cl: nat = (mag * max_norm) / norm_ceil;
            (cl * cl) * (norm_ceil * norm_ceil) <= (mag * mag) * (max_norm * max_norm)
        }),
{
    let prod: nat = mag * max_norm;
    let cl: nat = prod / norm_ceil;
    assert((norm_ceil > 0nat && cl == prod / norm_ceil) ==> cl * norm_ceil <= prod)
        by (nonlinear_arith);
    lemma_monotone_sq(cl * norm_ceil, prod);
    lemma_sq_mul_comm(cl, norm_ceil);
    lemma_sq_mul_comm(mag, max_norm);
}

pub proof fn lemma_byzantine_l2_clip_bound_preserved_4d(
    g0: nat,
    g1: nat,
    g2: nat,
    g3: nat,
    max_l2_norm_sq: nat,
    max_norm: nat,
    norm_ceil: nat,
)
    requires
        max_l2_norm_sq > 0nat,
        norm_ceil > 0nat,
        max_norm * max_norm <= max_l2_norm_sq,
        g0 * g0 + g1 * g1 + g2 * g2 + g3 * g3 > max_l2_norm_sq,
        norm_ceil * norm_ceil >= g0 * g0 + g1 * g1 + g2 * g2 + g3 * g3,
    ensures
        ({
            let c0: nat = (g0 * max_norm) / norm_ceil;
            let c1: nat = (g1 * max_norm) / norm_ceil;
            let c2: nat = (g2 * max_norm) / norm_ceil;
            let c3: nat = (g3 * max_norm) / norm_ceil;
            c0 * c0 + c1 * c1 + c2 * c2 + c3 * c3 <= max_l2_norm_sq
        }),
{
    let norm_sq: nat = g0 * g0 + g1 * g1 + g2 * g2 + g3 * g3;
    let ceil_sq: nat = norm_ceil * norm_ceil;
    let cap_sq: nat = max_norm * max_norm;

    let c0: nat = (g0 * max_norm) / norm_ceil;
    let c1: nat = (g1 * max_norm) / norm_ceil;
    let c2: nat = (g2 * max_norm) / norm_ceil;
    let c3: nat = (g3 * max_norm) / norm_ceil;
    let cl_sq: nat = c0 * c0 + c1 * c1 + c2 * c2 + c3 * c3;

    lemma_byzantine_clip_coord_sq_bound(g0, max_norm, norm_ceil);
    lemma_byzantine_clip_coord_sq_bound(g1, max_norm, norm_ceil);
    lemma_byzantine_clip_coord_sq_bound(g2, max_norm, norm_ceil);
    lemma_byzantine_clip_coord_sq_bound(g3, max_norm, norm_ceil);

    let s0: nat = c0 * c0;
    let s1: nat = c1 * c1;
    let s2: nat = c2 * c2;
    let s3: nat = c3 * c3;
    let r0: nat = g0 * g0;
    let r1: nat = g1 * g1;
    let r2: nat = g2 * g2;
    let r3: nat = g3 * g3;

    assert((s0 + s1 + s2 + s3) * ceil_sq == s0 * ceil_sq + s1 * ceil_sq + s2 * ceil_sq + s3 * ceil_sq)
        by (nonlinear_arith);
    assert((r0 + r1 + r2 + r3) * cap_sq == r0 * cap_sq + r1 * cap_sq + r2 * cap_sq + r3 * cap_sq)
        by (nonlinear_arith);
    assert(cl_sq * ceil_sq <= norm_sq * cap_sq);
    assert((norm_sq <= ceil_sq) ==> cl_sq * norm_sq <= cl_sq * ceil_sq) by (nonlinear_arith);
    assert((cap_sq <= max_l2_norm_sq) ==> norm_sq * cap_sq <= norm_sq * max_l2_norm_sq)
        by (nonlinear_arith);
    assert(cl_sq * norm_sq <= norm_sq * max_l2_norm_sq);
    lemma_cancel_pos_factor(cl_sq, max_l2_norm_sq, norm_sq);
}

pub fn exec_q824_wrapping_share_roundtrip(secret: u64, mask: u64) -> (recon: u64)
    ensures
        recon == secret,
{
    let share1: u64 = secret.wrapping_sub(mask);
    mask.wrapping_add(share1)
}

pub fn exec_validate_pir_query_and_cl24_wire(
    target_idx: u16,
    num_shards: u16,
    body_len: u16,
) -> (res: (bool, u16))
    requires
        body_len <= 1056u16,
    ensures
        res.0 == (num_shards > 0u16 && num_shards <= 64u16 && target_idx < num_shards),
        res.0 ==> (
            (target_idx as nat) < PIR_MAX_SHARDS
            && (target_idx as nat) + 1nat < DCF_DOMAIN_SIZE
        ),
        res.1 <= 1152u16,
        res.1 < 1280u16,
        3072int % 128int == 0int,
        768int * 4int == 3072int,
        3072int + 128int == 3200int,
{
    let valid_pir: bool = num_shards > 0u16 && num_shards <= 64u16 && target_idx < num_shards;
    let payload_len: u16 = 64u16 + body_len;
    let frame_len: u16 = 32u16 + payload_len;
    (valid_pir, frame_len)
}

}

fn main() {}
