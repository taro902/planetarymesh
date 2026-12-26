#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod field_ext2;
pub mod folding_hypernova;
pub mod fri_whir_pcs;
pub mod logup_nonlinear;
pub mod multilinear_sumcheck;
pub mod transcript_blake3;

#[cfg(kani)]
mod kani_zk_sumcheck_bounds {
    include!("../proofs/kani_zk_sumcheck_bounds.rs");
}

use alloc::vec::Vec;
use field_ext2::{Ext2, INV_2_M61, P61, m61_add, m61_inv, m61_mul, m61_reduce_u64, m61_sub};
use multilinear_sumcheck::eval_mle;
use transcript_blake3::FiatShamirTranscript;

pub const WIRE_KIND_ZK_SUMCHECK: u8 = 10;
pub const MAX_WIRE_PAYLOAD_BYTES: usize = 1120;

pub const FP61_MODULUS: u64 = 2_305_843_009_213_693_951;
pub const INV_6_M61: u64 = m61_inv(6);
pub const ZK_SUMCHECK_DST: &[u8] = b"PM-ZKSC-FP61E2-v1.2";
pub const MAX_ZK_SUMCHECK_VARS: usize = 20;
pub const MAX_ZK_ROUND_DEGREE: usize = 3;
pub const MAX_RHO_RESAMPLE_ATTEMPTS: u32 = 64;
pub const MIN_SOUNDNESS_BITS_AT_V20: u32 = 116;

const _: () = {
    assert!(FP61_MODULUS == P61);
    assert!(FP61_MODULUS == (1u64 << 61) - 1);
    assert!(m61_mul(2, INV_2_M61) == 1);
    assert!(m61_mul(6, INV_6_M61) == 1);
    assert!(MAX_WIRE_PAYLOAD_BYTES == 1120);
    assert!(WIRE_KIND_ZK_SUMCHECK == 10);
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ZkSumcheckError {
    NonCanonicalFieldElement,
    InvalidNumVars,
    InvalidPolynomialLength,
    SoundnessBudgetExceeded,
    BlindingChallengeZero,
    RoundSumMismatch,
    FinalOracleMismatch,
    ContextMismatch,
    ProofShapeMismatch,
    PrefixLengthMismatch,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct Fp61(u64);

impl Fp61 {
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(1);
    pub const INV_2: Self = Self(INV_2_M61);
    pub const INV_6: Self = Self(INV_6_M61);

    #[inline]
    pub const fn from_u64_checked(v: u64) -> Result<Self, ZkSumcheckError> {
        if v >= FP61_MODULUS {
            return Err(ZkSumcheckError::NonCanonicalFieldElement);
        }
        Ok(Self(v))
    }

    #[inline]
    pub const fn from_u64_mod(v: u64) -> Self {
        Self(m61_reduce_u64(v))
    }

    #[inline]
    pub const fn value(self) -> u64 {
        self.0
    }

    #[inline]
    pub const fn is_canonical(self) -> bool {
        self.0 < FP61_MODULUS
    }

    #[inline]
    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub const fn add(self, rhs: Self) -> Self {
        Self(m61_add(self.0, rhs.0))
    }

    #[inline]
    pub const fn sub(self, rhs: Self) -> Self {
        Self(m61_sub(self.0, rhs.0))
    }

    #[inline]
    pub const fn neg(self) -> Self {
        Self(m61_sub(0, self.0))
    }

    #[inline]
    pub const fn mul(self, rhs: Self) -> Self {
        Self(m61_mul(self.0, rhs.0))
    }

    #[inline]
    pub const fn inv(self) -> Option<Self> {
        if self.0 == 0 {
            return None;
        }
        Some(Self(m61_inv(self.0)))
    }

    #[inline]
    pub const fn pow2_mod(exp: usize) -> Self {
        let shift = (exp % 61) as u32;
        Self(1u64 << shift)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct Fp61Ext2(pub Ext2);

impl Fp61Ext2 {
    pub const ZERO: Self = Self(Ext2::ZERO);
    pub const ONE: Self = Self(Ext2::ONE);

    #[inline]
    pub const fn new(c0: u64, c1: u64) -> Self {
        Self(Ext2::new(c0, c1))
    }

    #[inline]
    pub const fn from_ext2_checked(e: Ext2) -> Result<Self, ZkSumcheckError> {
        if e.c0 >= FP61_MODULUS || e.c1 >= FP61_MODULUS {
            return Err(ZkSumcheckError::NonCanonicalFieldElement);
        }
        Ok(Self(e))
    }

    #[inline]
    pub const fn from_ext2_mod(e: Ext2) -> Self {
        Self(Ext2::new(e.c0, e.c1))
    }

    #[inline]
    pub const fn from_base(c0: u64) -> Self {
        Self(Ext2::from_base(c0))
    }

    #[inline]
    pub const fn as_ext2(self) -> Ext2 {
        self.0
    }

    #[inline]
    pub const fn is_canonical(self) -> bool {
        self.0.c0 < FP61_MODULUS && self.0.c1 < FP61_MODULUS
    }

    #[inline]
    pub const fn is_zero(self) -> bool {
        self.0.is_zero()
    }

    #[inline]
    pub const fn add(self, rhs: Self) -> Self {
        Self(self.0.add(rhs.0))
    }

    #[inline]
    pub const fn sub(self, rhs: Self) -> Self {
        Self(self.0.sub(rhs.0))
    }

    #[inline]
    pub const fn neg(self) -> Self {
        Self(self.0.neg())
    }

    #[inline]
    pub const fn mul(self, rhs: Self) -> Self {
        Self(self.0.mul(rhs.0))
    }

    #[inline]
    pub const fn sqr(self) -> Self {
        Self(self.0.sqr())
    }

    #[inline]
    pub const fn scale(self, s: Fp61) -> Self {
        Self(self.0.scale(s.value()))
    }

    #[inline]
    pub const fn inv(self) -> Option<Self> {
        match self.0.inv() {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }

    #[inline]
    pub const fn to_le_bytes(self) -> [u8; 16] {
        self.0.to_le_bytes()
    }

    #[inline]
    pub const fn from_le_bytes(b: [u8; 16]) -> Result<Self, ZkSumcheckError> {
        match Ext2::from_le_bytes(b) {
            Some(v) => Ok(Self(v)),
            None => Err(ZkSumcheckError::NonCanonicalFieldElement),
        }
    }
}

#[inline]
pub const fn ext2_is_canonical(e: Ext2) -> bool {
    e.c0 < FP61_MODULUS && e.c1 < FP61_MODULUS
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SoundnessBudget {
    pub num_vars: usize,
    pub max_round_degree: usize,
    pub numerator: u128,
    pub soundness_bits: u32,
}

impl SoundnessBudget {
    pub const fn field_ext2_size() -> u128 {
        let p = FP61_MODULUS as u128;
        p * p
    }

    pub const fn error_numerator(num_vars: usize) -> Option<u128> {
        let Some(deg_sum) = (num_vars as u128).checked_mul(MAX_ZK_ROUND_DEGREE as u128) else {
            return None;
        };
        1u128.checked_add(deg_sum)
    }

    pub const fn passes_100bit_const(num_vars: usize) -> bool {
        if num_vars == 0 {
            return false;
        }
        let Some(num) = Self::error_numerator(num_vars) else {
            return false;
        };
        let Some(lhs) = num.checked_mul(1u128 << 100) else {
            return false;
        };
        lhs < Self::field_ext2_size()
    }

    pub const fn soundness_bits_const(num_vars: usize) -> u32 {
        let Some(num) = Self::error_numerator(num_vars) else {
            return 0;
        };
        let ratio = Self::field_ext2_size() / num;
        if ratio == 0 {
            return 0;
        }
        ratio.ilog2()
    }

    pub const fn for_vars(num_vars: usize) -> Result<Self, ZkSumcheckError> {
        if num_vars == 0 || num_vars > MAX_ZK_SUMCHECK_VARS {
            return Err(ZkSumcheckError::InvalidNumVars);
        }
        let Some(numerator) = Self::error_numerator(num_vars) else {
            return Err(ZkSumcheckError::SoundnessBudgetExceeded);
        };
        if !Self::passes_100bit_const(num_vars) {
            return Err(ZkSumcheckError::SoundnessBudgetExceeded);
        }
        let soundness_bits = Self::soundness_bits_const(num_vars);
        if soundness_bits < 100 {
            return Err(ZkSumcheckError::SoundnessBudgetExceeded);
        }
        Ok(Self {
            num_vars,
            max_round_degree: MAX_ZK_ROUND_DEGREE,
            numerator,
            soundness_bits,
        })
    }
}

const _: () = {
    assert!(SoundnessBudget::passes_100bit_const(1));
    assert!(SoundnessBudget::passes_100bit_const(MAX_ZK_SUMCHECK_VARS));
    assert!(SoundnessBudget::soundness_bits_const(MAX_ZK_SUMCHECK_VARS) >= MIN_SOUNDNESS_BITS_AT_V20);
    assert!(SoundnessBudget::soundness_bits_const(MAX_ZK_SUMCHECK_VARS) == 116);
    assert!(!SoundnessBudget::passes_100bit_const(0));
    assert!(!SoundnessBudget::passes_100bit_const(2_000_000));
};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct Deg3Poly {
    pub coeffs: [Ext2; 4],
}

impl Deg3Poly {
    pub const ZERO: Self = Self {
        coeffs: [Ext2::ZERO; 4],
    };

    #[inline]
    pub const fn is_canonical(&self) -> bool {
        ext2_is_canonical(self.coeffs[0])
            && ext2_is_canonical(self.coeffs[1])
            && ext2_is_canonical(self.coeffs[2])
            && ext2_is_canonical(self.coeffs[3])
    }

    #[inline]
    pub const fn eval(&self, x: Ext2) -> Ext2 {
        self.coeffs[3]
            .mul(x)
            .add(self.coeffs[2])
            .mul(x)
            .add(self.coeffs[1])
            .mul(x)
            .add(self.coeffs[0])
    }

    #[inline]
    pub const fn eval_sum_01(&self) -> Ext2 {
        self.coeffs[0]
            .add(self.coeffs[0])
            .add(self.coeffs[1])
            .add(self.coeffs[2])
            .add(self.coeffs[3])
    }

    #[inline]
    pub const fn add(&self, rhs: &Self) -> Self {
        Self {
            coeffs: [
                self.coeffs[0].add(rhs.coeffs[0]),
                self.coeffs[1].add(rhs.coeffs[1]),
                self.coeffs[2].add(rhs.coeffs[2]),
                self.coeffs[3].add(rhs.coeffs[3]),
            ],
        }
    }

    #[inline]
    pub const fn scale_ext2(&self, s: Ext2) -> Self {
        Self {
            coeffs: [
                self.coeffs[0].mul(s),
                self.coeffs[1].mul(s),
                self.coeffs[2].mul(s),
                self.coeffs[3].mul(s),
            ],
        }
    }

    #[inline]
    pub const fn from_evals_0123(y0: Ext2, y1: Ext2, y2: Ext2, y3: Ext2) -> Self {
        let two_y1 = y1.add(y1);
        let d0 = y0;
        let d1 = y1.sub(y0);
        let d2 = y2.sub(two_y1).add(y0);
        let three_y1 = two_y1.add(y1);
        let three_y2 = y2.add(y2).add(y2);
        let d3 = y3.sub(three_y2).add(three_y1).sub(y0);
        let e2 = d2.scale(INV_2_M61);
        let e3 = d3.scale(INV_6_M61);
        let two_e3 = e3.add(e3);
        let three_e3 = two_e3.add(e3);
        Self {
            coeffs: [
                d0,
                d1.sub(e2).add(two_e3),
                e2.sub(three_e3),
                e3,
            ],
        }
    }

    #[inline]
    pub const fn to_le_bytes(&self) -> [u8; 64] {
        let b0 = self.coeffs[0].to_le_bytes();
        let b1 = self.coeffs[1].to_le_bytes();
        let b2 = self.coeffs[2].to_le_bytes();
        let b3 = self.coeffs[3].to_le_bytes();
        let mut out = [0u8; 64];
        let mut i = 0usize;
        while i < 16 {
            out[i] = b0[i];
            out[16 + i] = b1[i];
            out[32 + i] = b2[i];
            out[48 + i] = b3[i];
            i += 1;
        }
        out
    }

    #[inline]
    pub fn from_le_bytes(bytes: [u8; 64]) -> Result<Self, ZkSumcheckError> {
        let mut b0 = [0u8; 16];
        let mut b1 = [0u8; 16];
        let mut b2 = [0u8; 16];
        let mut b3 = [0u8; 16];
        b0.copy_from_slice(&bytes[0..16]);
        b1.copy_from_slice(&bytes[16..32]);
        b2.copy_from_slice(&bytes[32..48]);
        b3.copy_from_slice(&bytes[48..64]);
        let c0 = Ext2::from_le_bytes(b0).ok_or(ZkSumcheckError::NonCanonicalFieldElement)?;
        let c1 = Ext2::from_le_bytes(b1).ok_or(ZkSumcheckError::NonCanonicalFieldElement)?;
        let c2 = Ext2::from_le_bytes(b2).ok_or(ZkSumcheckError::NonCanonicalFieldElement)?;
        let c3 = Ext2::from_le_bytes(b3).ok_or(ZkSumcheckError::NonCanonicalFieldElement)?;
        Ok(Self {
            coeffs: [c0, c1, c2, c3],
        })
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SeparableMaskPoly<const MAX_VARS: usize> {
    pub num_vars: usize,
    pub a0: Ext2,
    pub coeffs: [[Ext2; 3]; MAX_VARS],
}

impl<const MAX_VARS: usize> SeparableMaskPoly<MAX_VARS> {
    pub fn from_parts(
        num_vars: usize,
        a0: Ext2,
        coeffs: [[Ext2; 3]; MAX_VARS],
    ) -> Result<Self, ZkSumcheckError> {
        if num_vars == 0 || num_vars > MAX_VARS {
            return Err(ZkSumcheckError::InvalidNumVars);
        }
        if !ext2_is_canonical(a0) {
            return Err(ZkSumcheckError::NonCanonicalFieldElement);
        }
        for j in 0..num_vars {
            for k in 0..3 {
                if !ext2_is_canonical(coeffs[j][k]) {
                    return Err(ZkSumcheckError::NonCanonicalFieldElement);
                }
            }
        }
        Ok(Self {
            num_vars,
            a0,
            coeffs,
        })
    }

    pub fn from_seed(num_vars: usize, seed: &[u8; 32]) -> Result<Self, ZkSumcheckError> {
        if num_vars == 0 || num_vars > MAX_VARS {
            return Err(ZkSumcheckError::InvalidNumVars);
        }
        let num_vars_u64 = u64::try_from(num_vars).map_err(|_| ZkSumcheckError::InvalidNumVars)?;
        let mut tr = FiatShamirTranscript::new(b"PM-ZKSC-MASK-v1.2");
        tr.absorb_bytes(0x01, seed);
        tr.absorb_u64(0x02, num_vars_u64);
        let a0 = tr.challenge_ext2(0x03);
        let mut coeffs = [[Ext2::ZERO; 3]; MAX_VARS];
        for slot in coeffs.iter_mut().take(num_vars) {
            slot[0] = tr.challenge_ext2(0x04);
            slot[1] = tr.challenge_ext2(0x05);
            slot[2] = tr.challenge_ext2(0x06);
        }
        Self::from_parts(num_vars, a0, coeffs)
    }

    #[inline]
    pub const fn eval_univar_term(c: [Ext2; 3], x: Ext2) -> Ext2 {
        c[2].mul(x).add(c[1]).mul(x).add(c[0]).mul(x)
    }

    pub fn eval(&self, point: &[Ext2]) -> Result<Ext2, ZkSumcheckError> {
        if point.len() != self.num_vars {
            return Err(ZkSumcheckError::PrefixLengthMismatch);
        }
        let mut acc = self.a0;
        for (j, &rj) in point.iter().enumerate() {
            if !ext2_is_canonical(rj) {
                return Err(ZkSumcheckError::NonCanonicalFieldElement);
            }
            acc = acc.add(Self::eval_univar_term(self.coeffs[j], rj));
        }
        Ok(acc)
    }

    pub fn hypercube_sum(&self) -> Ext2 {
        if self.num_vars == 0 || self.num_vars > MAX_VARS {
            return Ext2::ZERO;
        }
        let scale_v = Fp61::pow2_mod(self.num_vars).value();
        let scale_vm1 = Fp61::pow2_mod(self.num_vars - 1).value();
        let mut coeff_sum = Ext2::ZERO;
        for j in 0..self.num_vars {
            coeff_sum = coeff_sum
                .add(self.coeffs[j][0])
                .add(self.coeffs[j][1])
                .add(self.coeffs[j][2]);
        }
        self.a0.scale(scale_v).add(coeff_sum.scale(scale_vm1))
    }

    pub fn round_poly(
        &self,
        round_idx: usize,
        prefix_challenges: &[Ext2],
    ) -> Result<Deg3Poly, ZkSumcheckError> {
        if round_idx >= self.num_vars {
            return Err(ZkSumcheckError::InvalidNumVars);
        }
        if prefix_challenges.len() != round_idx {
            return Err(ZkSumcheckError::PrefixLengthMismatch);
        }
        let rem = self.num_vars - 1 - round_idx;
        let scale_rem = Fp61::pow2_mod(rem).value();
        let mut fixed_acc = self.a0;
        for (i, &ri) in prefix_challenges.iter().enumerate() {
            if !ext2_is_canonical(ri) {
                return Err(ZkSumcheckError::NonCanonicalFieldElement);
            }
            fixed_acc = fixed_acc.add(Self::eval_univar_term(self.coeffs[i], ri));
        }
        let mut suffix_acc = Ext2::ZERO;
        for i in (round_idx + 1)..self.num_vars {
            suffix_acc = suffix_acc
                .add(self.coeffs[i][0])
                .add(self.coeffs[i][1])
                .add(self.coeffs[i][2]);
        }
        let suffix_scaled = if rem == 0 {
            Ext2::ZERO
        } else {
            suffix_acc.scale(Fp61::pow2_mod(rem - 1).value())
        };
        let c0 = fixed_acc.scale(scale_rem).add(suffix_scaled);
        let cur = self.coeffs[round_idx];
        Ok(Deg3Poly {
            coeffs: [
                c0,
                cur[0].scale(scale_rem),
                cur[1].scale(scale_rem),
                cur[2].scale(scale_rem),
            ],
        })
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ZkSumcheckContext {
    pub abi_digest_32: [u8; 32],
    pub kernel_ir_hash_32: [u8; 32],
    pub pub_io_hash_32: [u8; 32],
    pub num_vars: usize,
}

#[derive(Clone, Debug)]
pub struct ZkSumcheckTranscript {
    inner: FiatShamirTranscript,
}

impl ZkSumcheckTranscript {
    pub fn new(
        dst: &[u8],
        ctx: &ZkSumcheckContext,
        claim_h: Ext2,
        claim_g: Ext2,
    ) -> Result<Self, ZkSumcheckError> {
        let _budget = SoundnessBudget::for_vars(ctx.num_vars)?;
        if !ext2_is_canonical(claim_h) || !ext2_is_canonical(claim_g) {
            return Err(ZkSumcheckError::NonCanonicalFieldElement);
        }
        let num_vars_u64 = u64::try_from(ctx.num_vars).map_err(|_| ZkSumcheckError::InvalidNumVars)?;
        let mut inner = FiatShamirTranscript::new(dst);
        inner.absorb_root(0xA0, &ctx.abi_digest_32);
        inner.absorb_root(0xA1, &ctx.kernel_ir_hash_32);
        inner.absorb_root(0xA2, &ctx.pub_io_hash_32);
        inner.absorb_u64(0xA3, num_vars_u64);
        inner.absorb_ext2(0xA4, claim_h);
        inner.absorb_ext2(0xA5, claim_g);
        Ok(Self { inner })
    }

    pub fn resample_nonzero_rho<F>(
        max_attempts: u32,
        mut next_candidate: F,
    ) -> Result<(Ext2, u32), ZkSumcheckError>
    where
        F: FnMut(u32) -> Ext2,
    {
        for attempt in 0..max_attempts {
            let cand = next_candidate(attempt);
            if ext2_is_canonical(cand) && !cand.is_zero() {
                return Ok((cand, attempt));
            }
        }
        Err(ZkSumcheckError::BlindingChallengeZero)
    }

    pub fn derive_nonzero_rho(&mut self, max_attempts: u32) -> Result<(Ext2, u32), ZkSumcheckError> {
        Self::resample_nonzero_rho(max_attempts, |attempt| {
            self.inner.absorb_u64(0xB0, u64::from(attempt));
            self.inner.challenge_ext2(0xB1)
        })
    }

    pub fn round_challenge(&mut self, round_idx: usize, round_poly: &Deg3Poly) -> Ext2 {
        let round_idx_u64 = u64::try_from(round_idx).unwrap_or(u64::MAX);
        self.inner.absorb_u64(0xC0, round_idx_u64);
        self.inner.absorb_bytes(0xC1, &round_poly.to_le_bytes());
        self.inner.challenge_ext2(0xC2)
    }

    pub fn absorb_final_oracles(&mut self, eval_a: Ext2, eval_b: Ext2, eval_g: Ext2) {
        self.inner.absorb_ext2(0xD0, eval_a);
        self.inner.absorb_ext2(0xD1, eval_b);
        self.inner.absorb_ext2(0xD2, eval_g);
    }

    pub fn snapshot_hash(&self) -> [u8; 32] {
        let mut cloned = self.inner.clone();
        cloned.squeeze_bytes32(0xDF)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZkSumcheckProof {
    pub num_vars: usize,
    pub claim_h: Ext2,
    pub claim_g: Ext2,
    pub rho_attempt: u32,
    pub rounds: Vec<Deg3Poly>,
    pub eval_a: Ext2,
    pub eval_b: Ext2,
    pub eval_g: Ext2,
    pub transcript_digest: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZkSumcheckVerifiedClaim {
    pub challenges: Vec<Ext2>,
    pub rho: Ext2,
    pub claim_h: Ext2,
    pub claim_g: Ext2,
    pub eval_a: Ext2,
    pub eval_b: Ext2,
    pub eval_g: Ext2,
    pub transcript_digest: [u8; 32],
}

pub fn prove_zk_sumcheck_with_mask<const MAX_VARS: usize>(
    ctx: &ZkSumcheckContext,
    poly_a: &[Ext2],
    poly_b: &[Ext2],
    mask: &SeparableMaskPoly<MAX_VARS>,
    dst: &[u8],
) -> Result<ZkSumcheckProof, ZkSumcheckError> {
    let _budget = SoundnessBudget::for_vars(ctx.num_vars)?;
    let num_vars_u32 = u32::try_from(ctx.num_vars).map_err(|_| ZkSumcheckError::InvalidNumVars)?;
    let expected_len = 1usize
        .checked_shl(num_vars_u32)
        .ok_or(ZkSumcheckError::InvalidNumVars)?;
    if poly_a.len() != expected_len || poly_b.len() != expected_len {
        return Err(ZkSumcheckError::InvalidPolynomialLength);
    }
    if mask.num_vars != ctx.num_vars {
        return Err(ZkSumcheckError::InvalidNumVars);
    }
    for (&va, &vb) in poly_a.iter().zip(poly_b.iter()) {
        if !ext2_is_canonical(va) || !ext2_is_canonical(vb) {
            return Err(ZkSumcheckError::NonCanonicalFieldElement);
        }
    }

    let mut cur_a = poly_a.to_vec();
    let mut cur_b = poly_b.to_vec();
    let mut claim_h = Ext2::ZERO;
    for i in 0..expected_len {
        claim_h = claim_h.add(cur_a[i].mul(cur_b[i]));
    }
    let claim_g = mask.hypercube_sum();

    let mut transcript = ZkSumcheckTranscript::new(dst, ctx, claim_h, claim_g)?;
    let (rho, rho_attempt) = transcript.derive_nonzero_rho(MAX_RHO_RESAMPLE_ATTEMPTS)?;

    let mut challenges = Vec::with_capacity(ctx.num_vars);
    let mut rounds = Vec::with_capacity(ctx.num_vars);
    for round_idx in 0..ctx.num_vars {
        let half = cur_a.len() >> 1;
        let mut p0 = Ext2::ZERO;
        let mut p1 = Ext2::ZERO;
        let mut p2 = Ext2::ZERO;
        let mut p3 = Ext2::ZERO;
        for i in 0..half {
            let a0 = cur_a[i];
            let a1 = cur_a[i + half];
            let b0 = cur_b[i];
            let b1 = cur_b[i + half];
            let da = a1.sub(a0);
            let db = b1.sub(b0);
            p0 = p0.add(a0.mul(b0));
            p1 = p1.add(a1.mul(b1));
            let a2 = a1.add(da);
            let b2 = b1.add(db);
            p2 = p2.add(a2.mul(b2));
            let a3 = a2.add(da);
            let b3 = b2.add(db);
            p3 = p3.add(a3.mul(b3));
        }
        let p_poly = Deg3Poly::from_evals_0123(p0, p1, p2, p3);
        let g_poly = mask.round_poly(round_idx, &challenges)?;
        let s_poly = p_poly.add(&g_poly.scale_ext2(rho));
        let r = transcript.round_challenge(round_idx, &s_poly);
        challenges.push(r);
        rounds.push(s_poly);

        let one_m_r = Ext2::ONE.sub(r);
        let mut next_a = Vec::with_capacity(half);
        let mut next_b = Vec::with_capacity(half);
        for i in 0..half {
            next_a.push(cur_a[i].mul(one_m_r).add(cur_a[i + half].mul(r)));
            next_b.push(cur_b[i].mul(one_m_r).add(cur_b[i + half].mul(r)));
        }
        cur_a = next_a;
        cur_b = next_b;
    }
    let eval_a = cur_a
        .first()
        .copied()
        .ok_or(ZkSumcheckError::InvalidPolynomialLength)?;
    let eval_b = cur_b
        .first()
        .copied()
        .ok_or(ZkSumcheckError::InvalidPolynomialLength)?;
    let eval_g = mask.eval(&challenges)?;
    transcript.absorb_final_oracles(eval_a, eval_b, eval_g);
    let transcript_digest = transcript.snapshot_hash();

    Ok(ZkSumcheckProof {
        num_vars: ctx.num_vars,
        claim_h,
        claim_g,
        rho_attempt,
        rounds,
        eval_a,
        eval_b,
        eval_g,
        transcript_digest,
    })
}

pub fn prove_zk_sumcheck(
    ctx: &ZkSumcheckContext,
    poly_a: &[Ext2],
    poly_b: &[Ext2],
    mask_seed: &[u8; 32],
) -> Result<ZkSumcheckProof, ZkSumcheckError> {
    let mask = SeparableMaskPoly::<MAX_ZK_SUMCHECK_VARS>::from_seed(ctx.num_vars, mask_seed)?;
    prove_zk_sumcheck_with_mask(ctx, poly_a, poly_b, &mask, ZK_SUMCHECK_DST)
}

pub fn verify_zk_sumcheck_with_dst(
    ctx: &ZkSumcheckContext,
    proof: &ZkSumcheckProof,
    dst: &[u8],
) -> Result<ZkSumcheckVerifiedClaim, ZkSumcheckError> {
    let _budget = SoundnessBudget::for_vars(ctx.num_vars)?;
    if proof.num_vars != ctx.num_vars || proof.rounds.len() != ctx.num_vars {
        return Err(ZkSumcheckError::ProofShapeMismatch);
    }
    if !ext2_is_canonical(proof.claim_h)
        || !ext2_is_canonical(proof.claim_g)
        || !ext2_is_canonical(proof.eval_a)
        || !ext2_is_canonical(proof.eval_b)
        || !ext2_is_canonical(proof.eval_g)
    {
        return Err(ZkSumcheckError::NonCanonicalFieldElement);
    }

    let mut transcript = ZkSumcheckTranscript::new(dst, ctx, proof.claim_h, proof.claim_g)?;
    let (rho, attempt) = transcript.derive_nonzero_rho(MAX_RHO_RESAMPLE_ATTEMPTS)?;
    if rho.is_zero() {
        return Err(ZkSumcheckError::BlindingChallengeZero);
    }
    if attempt != proof.rho_attempt {
        return Err(ZkSumcheckError::ProofShapeMismatch);
    }

    let mut target = proof.claim_h.add(rho.mul(proof.claim_g));
    let mut challenges = Vec::with_capacity(ctx.num_vars);
    for (round_idx, s_poly) in proof.rounds.iter().enumerate() {
        if !s_poly.is_canonical() {
            return Err(ZkSumcheckError::NonCanonicalFieldElement);
        }
        if s_poly.eval_sum_01() != target {
            return Err(ZkSumcheckError::RoundSumMismatch);
        }
        let r = transcript.round_challenge(round_idx, s_poly);
        target = s_poly.eval(r);
        challenges.push(r);
    }

    let expected_final = proof.eval_a.mul(proof.eval_b).add(rho.mul(proof.eval_g));
    if target != expected_final {
        return Err(ZkSumcheckError::FinalOracleMismatch);
    }
    transcript.absorb_final_oracles(proof.eval_a, proof.eval_b, proof.eval_g);
    let digest = transcript.snapshot_hash();
    if digest != proof.transcript_digest {
        return Err(ZkSumcheckError::ContextMismatch);
    }
    Ok(ZkSumcheckVerifiedClaim {
        challenges,
        rho,
        claim_h: proof.claim_h,
        claim_g: proof.claim_g,
        eval_a: proof.eval_a,
        eval_b: proof.eval_b,
        eval_g: proof.eval_g,
        transcript_digest: digest,
    })
}

pub fn verify_zk_sumcheck(
    ctx: &ZkSumcheckContext,
    proof: &ZkSumcheckProof,
) -> Result<ZkSumcheckVerifiedClaim, ZkSumcheckError> {
    verify_zk_sumcheck_with_dst(ctx, proof, ZK_SUMCHECK_DST)
}

pub fn verify_zk_sumcheck_with_oracles<const MAX_VARS: usize>(
    ctx: &ZkSumcheckContext,
    proof: &ZkSumcheckProof,
    poly_a: &[Ext2],
    poly_b: &[Ext2],
    mask: &SeparableMaskPoly<MAX_VARS>,
    dst: &[u8],
) -> Result<ZkSumcheckVerifiedClaim, ZkSumcheckError> {
    let claim = verify_zk_sumcheck_with_dst(ctx, proof, dst)?;
    let exp_a = eval_mle(poly_a, &claim.challenges).ok_or(ZkSumcheckError::InvalidPolynomialLength)?;
    let exp_b = eval_mle(poly_b, &claim.challenges).ok_or(ZkSumcheckError::InvalidPolynomialLength)?;
    let exp_g = mask.eval(&claim.challenges)?;
    if exp_a != claim.eval_a || exp_b != claim.eval_b || exp_g != claim.eval_g {
        return Err(ZkSumcheckError::FinalOracleMismatch);
    }
    Ok(claim)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn sample_ctx(num_vars: usize) -> ZkSumcheckContext {
        ZkSumcheckContext {
            abi_digest_32: [0x11u8; 32],
            kernel_ir_hash_32: [0x22u8; 32],
            pub_io_hash_32: [0x33u8; 32],
            num_vars,
        }
    }

    fn sample_polys(num_vars: usize) -> (Vec<Ext2>, Vec<Ext2>) {
        let n = 1usize << num_vars;
        let mut a = Vec::with_capacity(n);
        let mut b = Vec::with_capacity(n);
        for i in 0..n {
            let k = i as u64;
            a.push(Ext2::new(k * 17 + 5, k * 23 + 9));
            b.push(Ext2::new(k * 31 + 3, k * 13 + 7));
        }
        (a, b)
    }

    #[test]
    fn fp61_and_ext2_canonical_helpers_and_inv6() -> Result<(), ZkSumcheckError> {
        let a = Fp61::from_u64_checked(FP61_MODULUS - 1)?;
        let b = Fp61::from_u64_checked(5)?;
        assert_eq!(a.add(b).value(), 4);
        assert_eq!(b.sub(a).value(), 6);
        assert_eq!(Fp61::from_u64_mod(FP61_MODULUS).value(), 0);
        assert_eq!(Fp61::from_u64_checked(6)?.mul(Fp61::INV_6), Fp61::ONE);
        assert_eq!(Fp61::from_u64_checked(2)?.mul(Fp61::INV_2), Fp61::ONE);
        let ea = Fp61Ext2::from_ext2_checked(Ext2::new(11, 29))?;
        let inv_ea = ea.inv().ok_or(ZkSumcheckError::NonCanonicalFieldElement)?;
        assert_eq!(ea.mul(inv_ea), Fp61Ext2::ONE);
        assert_eq!(Fp61Ext2::from_le_bytes(ea.to_le_bytes())?, ea);
        Ok(())
    }

    #[test]
    fn fp61_noncanonical_inputs_rejected() {
        assert_eq!(
            Fp61::from_u64_checked(FP61_MODULUS),
            Err(ZkSumcheckError::NonCanonicalFieldElement)
        );
        assert_eq!(
            Fp61Ext2::from_ext2_checked(Ext2 { c0: FP61_MODULUS, c1: 0 }),
            Err(ZkSumcheckError::NonCanonicalFieldElement)
        );
        assert_eq!(
            Fp61Ext2::from_ext2_checked(Ext2 { c0: 0, c1: FP61_MODULUS }),
            Err(ZkSumcheckError::NonCanonicalFieldElement)
        );
        let mut bad = [0u8; 16];
        bad[0..8].copy_from_slice(&FP61_MODULUS.to_le_bytes());
        assert_eq!(
            Fp61Ext2::from_le_bytes(bad),
            Err(ZkSumcheckError::NonCanonicalFieldElement)
        );
    }

    #[test]
    fn soundness_budget_v1_and_v20_exact_bits() -> Result<(), ZkSumcheckError> {
        let b1 = SoundnessBudget::for_vars(1)?;
        assert_eq!(b1.numerator, 4);
        assert_eq!(b1.soundness_bits, 119);
        let b20 = SoundnessBudget::for_vars(20)?;
        assert_eq!(b20.numerator, 61);
        assert_eq!(b20.soundness_bits, 116);
        assert!(b20.numerator * (1u128 << 100) < SoundnessBudget::field_ext2_size());
        Ok(())
    }

    #[test]
    fn soundness_budget_rejects_v0_and_overflow() {
        assert_eq!(
            SoundnessBudget::for_vars(0),
            Err(ZkSumcheckError::InvalidNumVars)
        );
        assert_eq!(
            SoundnessBudget::for_vars(MAX_ZK_SUMCHECK_VARS + 1),
            Err(ZkSumcheckError::InvalidNumVars)
        );
        assert!(!SoundnessBudget::passes_100bit_const(2_000_000));
        assert!(!SoundnessBudget::passes_100bit_const(usize::MAX));
    }

    #[test]
    fn separable_mask_round_sum_consistency_v1() -> Result<(), ZkSumcheckError> {
        let mask = SeparableMaskPoly::<4>::from_seed(1, &[0xA1u8; 32])?;
        let sum_g = mask.hypercube_sum();
        let brute = mask.eval(&[Ext2::ZERO])?.add(mask.eval(&[Ext2::ONE])?);
        assert_eq!(sum_g, brute);
        let g0 = mask.round_poly(0, &[])?;
        assert_eq!(g0.eval_sum_01(), sum_g);
        let r0 = Ext2::new(77, 13);
        assert_eq!(g0.eval(r0), mask.eval(&[r0])?);
        Ok(())
    }

    #[test]
    fn separable_mask_round_sum_consistency_v5() -> Result<(), ZkSumcheckError> {
        let mask = SeparableMaskPoly::<8>::from_seed(5, &[0x55u8; 32])?;
        let sum_g = mask.hypercube_sum();
        let mut brute = Ext2::ZERO;
        for bits in 0..32u8 {
            let pt = [
                Ext2::from_base(u64::from(bits & 1)),
                Ext2::from_base(u64::from((bits >> 1) & 1)),
                Ext2::from_base(u64::from((bits >> 2) & 1)),
                Ext2::from_base(u64::from((bits >> 3) & 1)),
                Ext2::from_base(u64::from((bits >> 4) & 1)),
            ];
            brute = brute.add(mask.eval(&pt)?);
        }
        assert_eq!(sum_g, brute);

        let mut target = sum_g;
        let mut prefix = Vec::with_capacity(5);
        for j in 0..5usize {
            let gj = mask.round_poly(j, &prefix)?;
            assert_eq!(gj.eval_sum_01(), target);
            let rj = Ext2::new((j as u64) * 19 + 3, (j as u64) * 41 + 7);
            target = gj.eval(rj);
            prefix.push(rj);
        }
        assert_eq!(target, mask.eval(&prefix)?);
        Ok(())
    }

    #[test]
    fn separable_mask_round_sum_consistency_v20() -> Result<(), ZkSumcheckError> {
        let mask = SeparableMaskPoly::<MAX_ZK_SUMCHECK_VARS>::from_seed(20, &[0x20u8; 32])?;
        let mut target = mask.hypercube_sum();
        let mut prefix = Vec::with_capacity(20);
        for j in 0..20usize {
            let gj = mask.round_poly(j, &prefix)?;
            assert_eq!(gj.eval_sum_01(), target);
            let rj = Ext2::new((j as u64) * 101 + 11, (j as u64) * 211 + 17);
            target = gj.eval(rj);
            prefix.push(rj);
        }
        assert_eq!(target, mask.eval(&prefix)?);
        Ok(())
    }

    #[test]
    fn separable_mask_rejects_mismatched_prefix_len() -> Result<(), ZkSumcheckError> {
        let mask = SeparableMaskPoly::<4>::from_seed(3, &[0x03u8; 32])?;
        assert_eq!(
            mask.round_poly(1, &[]),
            Err(ZkSumcheckError::PrefixLengthMismatch)
        );
        assert_eq!(
            mask.round_poly(3, &[Ext2::ONE; 3]),
            Err(ZkSumcheckError::InvalidNumVars)
        );
        assert_eq!(
            mask.eval(&[Ext2::ONE; 2]),
            Err(ZkSumcheckError::PrefixLengthMismatch)
        );
        let zero_mask = SeparableMaskPoly::<4> {
            num_vars: 0,
            a0: Ext2::ONE,
            coeffs: [[Ext2::ONE; 3]; 4],
        };
        assert_eq!(zero_mask.hypercube_sum(), Ext2::ZERO);
        let oob_mask = SeparableMaskPoly::<4> {
            num_vars: 5,
            a0: Ext2::ONE,
            coeffs: [[Ext2::ONE; 3]; 4],
        };
        assert_eq!(oob_mask.hypercube_sum(), Ext2::ZERO);
        Ok(())
    }

    #[test]
    fn zk_sumcheck_honest_prove_verify_and_oracle_consistency() -> Result<(), ZkSumcheckError> {
        let ctx = sample_ctx(4);
        let (a, b) = sample_polys(4);
        let mask = SeparableMaskPoly::<MAX_ZK_SUMCHECK_VARS>::from_seed(4, &[0x42u8; 32])?;
        let proof = prove_zk_sumcheck_with_mask(&ctx, &a, &b, &mask, ZK_SUMCHECK_DST)?;
        let claim = verify_zk_sumcheck_with_oracles(&ctx, &proof, &a, &b, &mask, ZK_SUMCHECK_DST)?;
        assert_eq!(claim.challenges.len(), 4);
        assert!(!claim.rho.is_zero());
        assert_eq!(claim.transcript_digest, proof.transcript_digest);
        let mut expected_h = Ext2::ZERO;
        for i in 0..a.len() {
            expected_h = expected_h.add(a[i].mul(b[i]));
        }
        assert_eq!(proof.claim_h, expected_h);
        Ok(())
    }

    #[test]
    fn zk_sumcheck_distinct_blinding_seeds_produce_distinct_transcripts()
    -> Result<(), ZkSumcheckError> {
        let ctx = sample_ctx(3);
        let (a, b) = sample_polys(3);
        let p1 = prove_zk_sumcheck(&ctx, &a, &b, &[0x01u8; 32])?;
        let p2 = prove_zk_sumcheck(&ctx, &a, &b, &[0x02u8; 32])?;
        assert_eq!(p1.claim_h, p2.claim_h);
        assert_ne!(p1.claim_g, p2.claim_g);
        assert_ne!(p1.rounds, p2.rounds);
        assert_ne!(p1.transcript_digest, p2.transcript_digest);
        let _c1 = verify_zk_sumcheck(&ctx, &p1)?;
        let _c2 = verify_zk_sumcheck(&ctx, &p2)?;
        Ok(())
    }

    #[test]
    fn zk_sumcheck_adv_tampered_round_poly_coeff_rejected() -> Result<(), ZkSumcheckError> {
        let ctx = sample_ctx(3);
        let (a, b) = sample_polys(3);
        let proof = prove_zk_sumcheck(&ctx, &a, &b, &[0x77u8; 32])?;
        for idx in 0..4usize {
            let mut bad = proof.clone();
            bad.rounds[1].coeffs[idx] = bad.rounds[1].coeffs[idx].add(Ext2::ONE);
            assert!(verify_zk_sumcheck(&ctx, &bad).is_err());
        }
        Ok(())
    }

    #[test]
    fn zk_sumcheck_adv_zero_rho_rejected_and_resampled() -> Result<(), ZkSumcheckError> {
        let (rho, attempt) = ZkSumcheckTranscript::resample_nonzero_rho(8, |i| {
            if i < 3 {
                Ext2::ZERO
            } else {
                Ext2::new(9, 4)
            }
        })?;
        assert_eq!(rho, Ext2::new(9, 4));
        assert_eq!(attempt, 3);

        let exhausted = ZkSumcheckTranscript::resample_nonzero_rho(5, |_| Ext2::ZERO);
        assert_eq!(exhausted, Err(ZkSumcheckError::BlindingChallengeZero));

        let noncanon = ZkSumcheckTranscript::resample_nonzero_rho(3, |_| Ext2 {
            c0: FP61_MODULUS,
            c1: 1,
        });
        assert_eq!(noncanon, Err(ZkSumcheckError::BlindingChallengeZero));
        Ok(())
    }

    #[test]
    fn zk_sumcheck_adv_domain_tag_mismatch_rejected() -> Result<(), ZkSumcheckError> {
        let ctx = sample_ctx(3);
        let (a, b) = sample_polys(3);
        let proof = prove_zk_sumcheck(&ctx, &a, &b, &[0x19u8; 32])?;
        assert!(verify_zk_sumcheck_with_dst(&ctx, &proof, b"PM-ZKSC-FP61E2-v1.1").is_err());
        assert!(verify_zk_sumcheck_with_dst(&ctx, &proof, b"").is_err());
        Ok(())
    }

    #[test]
    fn zk_sumcheck_adv_wrong_claim_h_or_g_rejected() -> Result<(), ZkSumcheckError> {
        let ctx = sample_ctx(3);
        let (a, b) = sample_polys(3);
        let proof = prove_zk_sumcheck(&ctx, &a, &b, &[0x31u8; 32])?;
        let mut bad_h = proof.clone();
        bad_h.claim_h = bad_h.claim_h.add(Ext2::ONE);
        assert!(verify_zk_sumcheck(&ctx, &bad_h).is_err());

        let mut bad_g = proof;
        bad_g.claim_g = bad_g.claim_g.add(Ext2::ONE);
        assert!(verify_zk_sumcheck(&ctx, &bad_g).is_err());
        Ok(())
    }

    #[test]
    fn zk_sumcheck_adv_wrong_final_oracle_rejected() -> Result<(), ZkSumcheckError> {
        let ctx = sample_ctx(3);
        let (a, b) = sample_polys(3);
        let mask = SeparableMaskPoly::<MAX_ZK_SUMCHECK_VARS>::from_seed(3, &[0x88u8; 32])?;
        let proof = prove_zk_sumcheck_with_mask(&ctx, &a, &b, &mask, ZK_SUMCHECK_DST)?;

        let mut bad_a = proof.clone();
        bad_a.eval_a = bad_a.eval_a.add(Ext2::ONE);
        assert_eq!(
            verify_zk_sumcheck(&ctx, &bad_a),
            Err(ZkSumcheckError::FinalOracleMismatch)
        );
        let mut bad_b = proof.clone();
        bad_b.eval_b = bad_b.eval_b.add(Ext2::ONE);
        assert_eq!(
            verify_zk_sumcheck(&ctx, &bad_b),
            Err(ZkSumcheckError::FinalOracleMismatch)
        );
        let mut bad_g = proof.clone();
        bad_g.eval_g = bad_g.eval_g.add(Ext2::ONE);
        assert_eq!(
            verify_zk_sumcheck(&ctx, &bad_g),
            Err(ZkSumcheckError::FinalOracleMismatch)
        );
        let mut a_tampered = a;
        a_tampered[0] = a_tampered[0].add(Ext2::ONE);
        assert_eq!(
            verify_zk_sumcheck_with_oracles(&ctx, &proof, &a_tampered, &b, &mask, ZK_SUMCHECK_DST),
            Err(ZkSumcheckError::FinalOracleMismatch)
        );
        Ok(())
    }

    #[test]
    fn zk_sumcheck_adv_abi_kernel_pub_io_context_mismatch_rejected()
    -> Result<(), ZkSumcheckError> {
        let ctx = sample_ctx(2);
        let (a, b) = sample_polys(2);
        let proof = prove_zk_sumcheck(&ctx, &a, &b, &[0x44u8; 32])?;

        let mut bad_abi = ctx;
        bad_abi.abi_digest_32[0] ^= 1;
        assert!(verify_zk_sumcheck(&bad_abi, &proof).is_err());

        let mut bad_kernel = ctx;
        bad_kernel.kernel_ir_hash_32[15] ^= 0x80;
        assert!(verify_zk_sumcheck(&bad_kernel, &proof).is_err());

        let mut bad_io = ctx;
        bad_io.pub_io_hash_32[31] ^= 1;
        assert!(verify_zk_sumcheck(&bad_io, &proof).is_err());

        let mut bad_digest = proof;
        bad_digest.transcript_digest[0] ^= 1;
        assert_eq!(
            verify_zk_sumcheck(&ctx, &bad_digest),
            Err(ZkSumcheckError::ContextMismatch)
        );
        Ok(())
    }

    #[test]
    fn zk_sumcheck_adv_noncanonical_poly_or_bad_len_rejected() -> Result<(), ZkSumcheckError> {
        let ctx = sample_ctx(2);
        let (mut a, b) = sample_polys(2);
        assert_eq!(
            prove_zk_sumcheck(&ctx, &a[..3], &b, &[0x12u8; 32]),
            Err(ZkSumcheckError::InvalidPolynomialLength)
        );
        a[2].c0 = FP61_MODULUS;
        assert_eq!(
            prove_zk_sumcheck(&ctx, &a, &b, &[0x12u8; 32]),
            Err(ZkSumcheckError::NonCanonicalFieldElement)
        );
        let (good_a, good_b) = sample_polys(2);
        let mut proof = prove_zk_sumcheck(&ctx, &good_a, &good_b, &[0x12u8; 32])?;
        proof.rounds.pop();
        assert_eq!(
            verify_zk_sumcheck(&ctx, &proof),
            Err(ZkSumcheckError::ProofShapeMismatch)
        );
        let bad_ctx = sample_ctx(0);
        assert_eq!(
            prove_zk_sumcheck(&bad_ctx, &[Ext2::ONE], &[Ext2::ONE], &[0u8; 32]),
            Err(ZkSumcheckError::InvalidNumVars)
        );
        assert_eq!(
            verify_zk_sumcheck(&ctx, &ZkSumcheckProof {
                num_vars: 2,
                claim_h: Ext2 { c0: FP61_MODULUS, c1: 0 },
                claim_g: Ext2::ZERO,
                rho_attempt: 0,
                rounds: vec![Deg3Poly::ZERO; 2],
                eval_a: Ext2::ZERO,
                eval_b: Ext2::ZERO,
                eval_g: Ext2::ZERO,
                transcript_digest: [0u8; 32],
            }),
            Err(ZkSumcheckError::NonCanonicalFieldElement)
        );
        Ok(())
    }

    #[test]
    fn zk_sumcheck_adv_deg3_eval_from_0123_and_round_bytes_exact() -> Result<(), ZkSumcheckError> {
        let p = Deg3Poly {
            coeffs: [
                Ext2::new(5, 7),
                Ext2::new(11, 13),
                Ext2::new(17, 19),
                Ext2::new(23, 29),
            ],
        };
        let y0 = p.eval(Ext2::ZERO);
        let y1 = p.eval(Ext2::ONE);
        let y2 = p.eval(Ext2::from_base(2));
        let y3 = p.eval(Ext2::from_base(3));
        let rebuilt = Deg3Poly::from_evals_0123(y0, y1, y2, y3);
        assert_eq!(rebuilt, p);
        assert_eq!(rebuilt.eval_sum_01(), y0.add(y1));
        assert_eq!(Deg3Poly::from_le_bytes(p.to_le_bytes())?, p);

        let mut bad_bytes = p.to_le_bytes();
        bad_bytes[48..56].copy_from_slice(&FP61_MODULUS.to_le_bytes());
        assert_eq!(
            Deg3Poly::from_le_bytes(bad_bytes),
            Err(ZkSumcheckError::NonCanonicalFieldElement)
        );
        Ok(())
    }
}