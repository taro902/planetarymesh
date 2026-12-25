use alloc::vec;
use alloc::vec::Vec;

use pm_pcd_hypernova::blake3_hash_32;

use crate::{AJTAI_COLS, AJTAI_ROWS, DECOMP_BASIS_B, DECOMP_DIGITS, LatticePcdError, RING_N, RING_Q};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingPoly {
    pub coeffs: [u16; RING_N],
}

impl RingPoly {
    pub const fn zero() -> Self {
        Self { coeffs: [0u16; RING_N] }
    }

    pub fn from_coeffs(coeffs: [u16; RING_N]) -> Result<Self, LatticePcdError> {
        for &c in &coeffs {
            if u32::from(c) >= RING_Q {
                return Err(LatticePcdError::NonCanonicalCoeff);
            }
        }
        Ok(Self { coeffs })
    }

    pub fn is_canonical(&self) -> bool {
        for &c in &self.coeffs {
            if u32::from(c) >= RING_Q {
                return false;
            }
        }
        true
    }

    pub fn to_le_bytes(&self) -> [u8; RING_N * 2] {
        let mut out = [0u8; RING_N * 2];
        for i in 0..RING_N {
            let b = self.coeffs[i].to_le_bytes();
            out[i * 2] = b[0];
            out[i * 2 + 1] = b[1];
        }
        out
    }
}

#[inline]
pub fn mod_q_u32(v: u32) -> u16 {
    (v % RING_Q) as u16
}

#[inline]
pub fn mod_q_i64(v: i64) -> u16 {
    v.rem_euclid(i64::from(RING_Q)) as u16
}

pub fn ring_add(a: &RingPoly, b: &RingPoly) -> RingPoly {
    let mut out = [0u16; RING_N];
    for i in 0..RING_N {
        let s = u32::from(a.coeffs[i]) + u32::from(b.coeffs[i]);
        out[i] = if s >= RING_Q {
            (s - RING_Q) as u16
        } else {
            s as u16
        };
    }
    RingPoly { coeffs: out }
}

pub fn ring_sub(a: &RingPoly, b: &RingPoly) -> RingPoly {
    let mut out = [0u16; RING_N];
    for i in 0..RING_N {
        let av = u32::from(a.coeffs[i]);
        let bv = u32::from(b.coeffs[i]);
        out[i] = if av >= bv {
            (av - bv) as u16
        } else {
            (av + RING_Q - bv) as u16
        };
    }
    RingPoly { coeffs: out }
}

pub fn ring_scale(a: &RingPoly, scalar: u16) -> RingPoly {
    let s = u32::from(scalar) % RING_Q;
    let mut out = [0u16; RING_N];
    for i in 0..RING_N {
        out[i] = mod_q_u32(u32::from(a.coeffs[i]) * s);
    }
    RingPoly { coeffs: out }
}

pub fn ring_mul_negacyclic(a: &RingPoly, b: &RingPoly) -> RingPoly {
    let mut acc = [0i64; RING_N];
    for i in 0..RING_N {
        let ai = i64::from(a.coeffs[i]);
        if ai == 0 {
            continue;
        }
        for j in 0..RING_N {
            let prod = ai * i64::from(b.coeffs[j]);
            let idx = i + j;
            if idx < RING_N {
                acc[idx] += prod;
            } else {
                acc[idx - RING_N] -= prod;
            }
        }
    }
    let mut out = [0u16; RING_N];
    for k in 0..RING_N {
        out[k] = mod_q_i64(acc[k]);
    }
    RingPoly { coeffs: out }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AjtaiMatrix {
    pub entries: Vec<RingPoly>,
}

impl AjtaiMatrix {
    pub fn expand_from_seed(seed: &[u8; 32]) -> Self {
        let mut entries = Vec::with_capacity(AJTAI_ROWS * AJTAI_COLS);
        let mut in_buf = [0u8; 36];
        in_buf[0..32].copy_from_slice(seed);
        in_buf[35] = 0xA1;
        for row in 0..AJTAI_ROWS {
            in_buf[32] = row as u8;
            for col in 0..AJTAI_COLS {
                in_buf[33] = col as u8;
                let mut coeffs = [0u16; RING_N];
                for blk in 0..(RING_N / 16) {
                    in_buf[34] = blk as u8;
                    let digest = blake3_hash_32(&in_buf);
                    for j in 0..16 {
                        let raw = u16::from_le_bytes([digest[j * 2], digest[j * 2 + 1]]);
                        coeffs[blk * 16 + j] = mod_q_u32(u32::from(raw));
                    }
                }
                entries.push(RingPoly { coeffs });
            }
        }
        Self { entries }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AjtaiWitness {
    pub polys: Vec<RingPoly>,
}

impl AjtaiWitness {
    pub fn new(polys: Vec<RingPoly>) -> Result<Self, LatticePcdError> {
        if polys.len() != AJTAI_COLS {
            return Err(LatticePcdError::InvalidDecomposition);
        }
        for p in &polys {
            if !p.is_canonical() {
                return Err(LatticePcdError::NonCanonicalCoeff);
            }
        }
        Ok(Self { polys })
    }

    pub fn linear_comb(
        a: u16,
        x: &Self,
        b: u16,
        y: &Self,
    ) -> Result<Self, LatticePcdError> {
        if x.polys.len() != AJTAI_COLS || y.polys.len() != AJTAI_COLS {
            return Err(LatticePcdError::InvalidDecomposition);
        }
        for p in &x.polys {
            if !p.is_canonical() {
                return Err(LatticePcdError::NonCanonicalCoeff);
            }
        }
        for p in &y.polys {
            if !p.is_canonical() {
                return Err(LatticePcdError::NonCanonicalCoeff);
            }
        }
        let mut polys = Vec::with_capacity(AJTAI_COLS);
        for c in 0..AJTAI_COLS {
            let ax = ring_scale(&x.polys[c], a);
            let by = ring_scale(&y.polys[c], b);
            polys.push(ring_add(&ax, &by));
        }
        Ok(Self { polys })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AjtaiCommitment {
    pub polys: [RingPoly; AJTAI_ROWS],
}

impl AjtaiCommitment {
    pub const fn zero() -> Self {
        Self {
            polys: [RingPoly::zero(); AJTAI_ROWS],
        }
    }

    pub fn add(&self, rhs: &Self) -> Self {
        let mut polys = [RingPoly::zero(); AJTAI_ROWS];
        for r in 0..AJTAI_ROWS {
            polys[r] = ring_add(&self.polys[r], &rhs.polys[r]);
        }
        Self { polys }
    }

    pub fn scale(&self, scalar: u16) -> Self {
        let mut polys = [RingPoly::zero(); AJTAI_ROWS];
        for r in 0..AJTAI_ROWS {
            polys[r] = ring_scale(&self.polys[r], scalar);
        }
        Self { polys }
    }

    pub fn is_canonical(&self) -> bool {
        for r in 0..AJTAI_ROWS {
            if !self.polys[r].is_canonical() {
                return false;
            }
        }
        true
    }

    pub fn digest32(&self) -> [u8; 32] {
        let mut buf = [0u8; AJTAI_ROWS * RING_N * 2];
        for r in 0..AJTAI_ROWS {
            let b = self.polys[r].to_le_bytes();
            let off = r * RING_N * 2;
            buf[off..off + RING_N * 2].copy_from_slice(&b);
        }
        blake3_hash_32(&buf)
    }
}

pub fn commit(
    matrix: &AjtaiMatrix,
    witness: &AjtaiWitness,
) -> Result<AjtaiCommitment, LatticePcdError> {
    if matrix.entries.len() != AJTAI_ROWS * AJTAI_COLS || witness.polys.len() != AJTAI_COLS {
        return Err(LatticePcdError::InvalidDecomposition);
    }
    for p in &witness.polys {
        if !p.is_canonical() {
            return Err(LatticePcdError::NonCanonicalCoeff);
        }
    }
    for p in &matrix.entries {
        if !p.is_canonical() {
            return Err(LatticePcdError::NonCanonicalCoeff);
        }
    }
    let mut polys = [RingPoly::zero(); AJTAI_ROWS];
    for r in 0..AJTAI_ROWS {
        let mut acc = RingPoly::zero();
        let row_off = r * AJTAI_COLS;
        for c in 0..AJTAI_COLS {
            let prod = ring_mul_negacyclic(&matrix.entries[row_off + c], &witness.polys[c]);
            acc = ring_add(&acc, &prod);
        }
        polys[r] = acc;
    }
    Ok(AjtaiCommitment { polys })
}

pub fn decompose_coeff_base_b(val: u16) -> Result<[u16; DECOMP_DIGITS], LatticePcdError> {
    if u32::from(val) >= RING_Q {
        return Err(LatticePcdError::NonCanonicalCoeff);
    }
    let mask = (DECOMP_BASIS_B - 1) as u16;
    Ok([val & mask, (val >> 4) & mask, (val >> 8) & mask])
}

pub fn recompose_coeff_base_b(digits: [u16; DECOMP_DIGITS]) -> Result<u16, LatticePcdError> {
    for &d in &digits {
        if u32::from(d) >= DECOMP_BASIS_B {
            return Err(LatticePcdError::InvalidDecomposition);
        }
    }
    let combined = u32::from(digits[0])
        + u32::from(digits[1]) * DECOMP_BASIS_B
        + u32::from(digits[2]) * DECOMP_BASIS_B * DECOMP_BASIS_B;
    if combined >= RING_Q {
        return Err(LatticePcdError::NonCanonicalCoeff);
    }
    Ok(combined as u16)
}

pub fn decompose_poly_base_b(poly: &RingPoly) -> Result<[RingPoly; DECOMP_DIGITS], LatticePcdError> {
    let mut out = [RingPoly::zero(); DECOMP_DIGITS];
    for i in 0..RING_N {
        let digits = decompose_coeff_base_b(poly.coeffs[i])?;
        out[0].coeffs[i] = digits[0];
        out[1].coeffs[i] = digits[1];
        out[2].coeffs[i] = digits[2];
    }
    Ok(out)
}

pub fn recompose_poly_base_b(
    digits: &[RingPoly; DECOMP_DIGITS],
) -> Result<RingPoly, LatticePcdError> {
    let mut out = RingPoly::zero();
    for i in 0..RING_N {
        out.coeffs[i] = recompose_coeff_base_b([
            digits[0].coeffs[i],
            digits[1].coeffs[i],
            digits[2].coeffs[i],
        ])?;
    }
    Ok(out)
}

pub fn linf_norm_centered(coeff: u16) -> u16 {
    let c = if u32::from(coeff) >= RING_Q {
        mod_q_u32(u32::from(coeff))
    } else {
        coeff
    };
    let half = (RING_Q / 2) as u16;
    if c <= half {
        c
    } else {
        (RING_Q - u32::from(c)) as u16
    }
}

pub fn poly_linf_norm(poly: &RingPoly) -> u16 {
    let mut max_n = 0u16;
    for &c in &poly.coeffs {
        let n = linf_norm_centered(c);
        if n > max_n {
            max_n = n;
        }
    }
    max_n
}

pub fn witness_linf_norm(witness: &AjtaiWitness) -> Result<u16, LatticePcdError> {
    if witness.polys.len() != AJTAI_COLS {
        return Err(LatticePcdError::InvalidDecomposition);
    }
    let mut max_n = 0u16;
    for p in &witness.polys {
        if !p.is_canonical() {
            return Err(LatticePcdError::NonCanonicalCoeff);
        }
        let n = poly_linf_norm(p);
        if n > max_n {
            max_n = n;
        }
    }
    Ok(max_n)
}

pub fn check_norm_bound(witness: &AjtaiWitness, bound: u16) -> Result<(), LatticePcdError> {
    if witness_linf_norm(witness)? > bound {
        return Err(LatticePcdError::NormBoundExceeded);
    }
    Ok(())
}

pub fn zero_witness() -> AjtaiWitness {
    AjtaiWitness {
        polys: vec![RingPoly::zero(); AJTAI_COLS],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_witness(tag: u16) -> Result<AjtaiWitness, LatticePcdError> {
        let mut polys = Vec::with_capacity(AJTAI_COLS);
        for c in 0..AJTAI_COLS {
            let mut coeffs = [0u16; RING_N];
            for i in 0..RING_N {
                let raw = u32::from(tag) * 37 + (c as u32) * 19 + (i as u32) * 13;
                coeffs[i] = mod_q_u32(raw);
            }
            polys.push(RingPoly::from_coeffs(coeffs)?);
        }
        AjtaiWitness::new(polys)
    }

    #[test]
    fn test_negacyclic_wrap_and_ajtai_linear_homomorphism() -> Result<(), LatticePcdError> {
        let mut x255 = RingPoly::zero();
        x255.coeffs[RING_N - 1] = 1;
        let mut x1 = RingPoly::zero();
        x1.coeffs[1] = 1;
        let wrapped = ring_mul_negacyclic(&x255, &x1);
        assert_eq!(wrapped.coeffs[0], (RING_Q - 1) as u16);
        for &c in &wrapped.coeffs[1..RING_N] {
            assert_eq!(c, 0);
        }

        let matrix = AjtaiMatrix::expand_from_seed(&[0x46u8; 32]);
        let wx = sample_witness(5)?;
        let wy = sample_witness(11)?;
        let a = 17u16;
        let b = 29u16;

        let com_x = commit(&matrix, &wx)?;
        let com_y = commit(&matrix, &wy)?;
        let comb_w = AjtaiWitness::linear_comb(a, &wx, b, &wy)?;
        let lhs = commit(&matrix, &comb_w)?;
        let rhs = com_x.scale(a).add(&com_y.scale(b));
        assert_eq!(lhs, rhs);
        Ok(())
    }

    #[test]
    fn test_base16_decomposition_roundtrip_and_norm_bound() -> Result<(), LatticePcdError> {
        for v in 0..RING_Q {
            let digits = decompose_coeff_base_b(v as u16)?;
            for &d in &digits {
                assert!(u32::from(d) < DECOMP_BASIS_B);
            }
            let back = recompose_coeff_base_b(digits)?;
            assert_eq!(back, v as u16);
        }
        assert_eq!(
            decompose_coeff_base_b(RING_Q as u16),
            Err(LatticePcdError::NonCanonicalCoeff)
        );
        assert_eq!(
            recompose_coeff_base_b([16, 0, 0]),
            Err(LatticePcdError::InvalidDecomposition)
        );

        let mut poly = RingPoly::zero();
        for i in 0..RING_N {
            poly.coeffs[i] = mod_q_u32((i as u32) * 53 + 7);
        }
        let d_polys = decompose_poly_base_b(&poly)?;
        for dp in &d_polys {
            assert!(poly_linf_norm(dp) < DECOMP_BASIS_B as u16);
        }
        let rebuilt = recompose_poly_base_b(&d_polys)?;
        assert_eq!(rebuilt, poly);

        let mut big_w = zero_witness();
        big_w.polys[0].coeffs[0] = 200;
        assert_eq!(
            check_norm_bound(&big_w, 15),
            Err(LatticePcdError::NormBoundExceeded)
        );

        let mut bad_w = zero_witness();
        bad_w.polys[0].coeffs[0] = u16::MAX;
        assert_eq!(
            AjtaiWitness::linear_comb(1, &bad_w, 1, &zero_witness()),
            Err(LatticePcdError::NonCanonicalCoeff)
        );
        Ok(())
    }

    fn splitmix64(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn rand_poly(rng: &mut u64) -> RingPoly {
        let mut coeffs = [0u16; RING_N];
        for c in &mut coeffs {
            *c = (splitmix64(rng) % (RING_Q as u64)) as u16;
        }
        RingPoly { coeffs }
    }

    #[test]
    fn prop_ajtai_commit_linearity_and_scaling_stress() -> Result<(), LatticePcdError> {
        let mut rng = 0xA17A_1000_2233_4455u64;
        let mut seed = [0u8; 32];
        for s in 0..2u8 {
            seed[0] = s;
            let matrix = AjtaiMatrix::expand_from_seed(&seed);
            let zero_w = zero_witness();
            assert_eq!(commit(&matrix, &zero_w)?, AjtaiCommitment::zero());
            for _ in 0..4 {
                let mut px = Vec::with_capacity(AJTAI_COLS);
                let mut py = Vec::with_capacity(AJTAI_COLS);
                for _ in 0..AJTAI_COLS {
                    px.push(rand_poly(&mut rng));
                    py.push(rand_poly(&mut rng));
                }
                let wx = AjtaiWitness::new(px)?;
                let wy = AjtaiWitness::new(py)?;
                let a = (splitmix64(&mut rng) % (RING_Q as u64)) as u16;
                let b = (splitmix64(&mut rng) % (RING_Q as u64)) as u16;
                let cx = commit(&matrix, &wx)?;
                let cy = commit(&matrix, &wy)?;
                assert!(cx.is_canonical() && cy.is_canonical());
                let w_add = AjtaiWitness::linear_comb(1, &wx, 1, &wy)?;
                assert_eq!(commit(&matrix, &w_add)?, cx.add(&cy));
                let w_lin = AjtaiWitness::linear_comb(a, &wx, b, &wy)?;
                let c_lin = commit(&matrix, &w_lin)?;
                assert_eq!(c_lin, cx.scale(a).add(&cy.scale(b)));
            }
        }
        Ok(())
    }

    #[test]
    fn prop_centered_linf_norm_exact_1664_boundary() -> Result<(), LatticePcdError> {
        assert_eq!(linf_norm_centered(0), 0);
        assert_eq!(linf_norm_centered(1_664), 1_664);
        assert_eq!(linf_norm_centered(1_665), 1_664);
        assert_eq!(linf_norm_centered(3_328), 1);
        for v in 0..RING_Q {
            let neg = if v == 0 { 0 } else { RING_Q - v };
            assert_eq!(linf_norm_centered(v as u16), linf_norm_centered(neg as u16));
            assert!(linf_norm_centered(v as u16) <= 1_664);
        }
        let mut w_edge = zero_witness();
        w_edge.polys[0].coeffs[0] = 1_664;
        assert_eq!(check_norm_bound(&w_edge, 1_664), Ok(()));
        assert_eq!(
            check_norm_bound(&w_edge, 1_663),
            Err(LatticePcdError::NormBoundExceeded)
        );
        w_edge.polys[0].coeffs[0] = 1_665;
        assert_eq!(witness_linf_norm(&w_edge)?, 1_664);
        assert_eq!(check_norm_bound(&w_edge, 1_664), Ok(()));
        assert_eq!(
            RingPoly::from_coeffs([RING_Q as u16; RING_N]),
            Err(LatticePcdError::NonCanonicalCoeff)
        );
        Ok(())
    }

    #[test]
    fn prop_ring_mul_negacyclic_comm_assoc_distrib() {
        let mut rng = 0x9E6A_C1C0_3329_0256u64;
        for _ in 0..16 {
            let a = rand_poly(&mut rng);
            let b = rand_poly(&mut rng);
            let c = rand_poly(&mut rng);
            assert_eq!(ring_mul_negacyclic(&a, &b), ring_mul_negacyclic(&b, &a));
            assert_eq!(
                ring_mul_negacyclic(&ring_mul_negacyclic(&a, &b), &c),
                ring_mul_negacyclic(&a, &ring_mul_negacyclic(&b, &c))
            );
            assert_eq!(
                ring_mul_negacyclic(&a, &ring_add(&b, &c)),
                ring_add(&ring_mul_negacyclic(&a, &b), &ring_mul_negacyclic(&a, &c))
            );
            assert_eq!(ring_sub(&ring_add(&a, &b), &b), a);
        }
    }
}
