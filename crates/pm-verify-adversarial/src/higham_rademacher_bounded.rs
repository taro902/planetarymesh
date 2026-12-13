use pm_numerics::{f32_abs_bits, ftz_canonical_f32};
use pm_overlay_p2p::vivaldi_r4_height_coords::det_sqrt_f32;

pub const HIGHAM_C_SAFE: f32 = 8.2;
pub const HIGHAM_UNIT_ROUNDOFF_FP32: f32 = 5.960_464_5e-8;
pub const HIGHAM_UNIT_ROUNDOFF_FP16: f32 = 4.882_812_5e-4;
pub const HIGHAM_UNIT_ROUNDOFF_BF16: f32 = 3.906_25e-3;
pub const HIGHAM_MAX_DIM: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HighamError {
    InvalidDimensions,
    DimensionMismatch,
    DimensionExceedsWorkspace,
    NonFiniteEntry,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HighamCheckResult {
    pub passed: bool,
    pub violations: usize,
    pub max_residual_to_bound_ratio: f32,
}

#[must_use]
const fn rademacher_sign(index: usize, seed0: u32, seed1: u32) -> f32 {
    let mut x = ((index as u32) ^ seed0).wrapping_mul(0x27D4_EB2D);
    x = (x ^ (x >> 15) ^ seed1).wrapping_mul(0x1656_67B1);
    x ^= x >> 16;
    if (x & 1) == 0 { 1.0 } else { -1.0 }
}

#[must_use]
pub fn verify_rademacher_higham_residual(
    m: usize,
    k: usize,
    n: usize,
    a: &[f32],
    b: &[f32],
    c: &[f32],
    unit_roundoff: f32,
    seed0: u32,
    seed1: u32,
) -> Result<HighamCheckResult, HighamError> {
    if m == 0 || k == 0 || n == 0 {
        return Err(HighamError::InvalidDimensions);
    }
    if m > HIGHAM_MAX_DIM || k > HIGHAM_MAX_DIM || n > HIGHAM_MAX_DIM {
        return Err(HighamError::DimensionExceedsWorkspace);
    }
    if a.len() != m * k || b.len() != k * n || c.len() != m * n {
        return Err(HighamError::DimensionMismatch);
    }

    let mut r_vec = [0.0f32; HIGHAM_MAX_DIM];
    let mut j = 0;
    while j < n {
        r_vec[j] = rademacher_sign(j, seed0, seed1);
        j += 1;
    }

    let mut br = [0.0f32; HIGHAM_MAX_DIM];
    let mut abs_br = [0.0f32; HIGHAM_MAX_DIM];
    let mut kk = 0;
    while kk < k {
        let mut s = 0.0f32;
        let mut sa = 0.0f32;
        let mut col = 0;
        while col < n {
            let bv = ftz_canonical_f32(b[kk * n + col]);
            if !bv.is_finite() {
                return Err(HighamError::NonFiniteEntry);
            }
            s += bv * r_vec[col];
            sa += f32::from_bits(f32_abs_bits(bv));
            col += 1;
        }
        br[kk] = s;
        abs_br[kk] = sa;
        kk += 1;
    }

    let gamma_k = HIGHAM_C_SAFE * det_sqrt_f32(k as f32) * unit_roundoff;
    let mut violations = 0usize;
    let mut max_ratio = 0.0f32;

    let mut row = 0;
    while row < m {
        let mut cr = 0.0f32;
        let mut col = 0;
        while col < n {
            let cv = ftz_canonical_f32(c[row * n + col]);
            if !cv.is_finite() {
                return Err(HighamError::NonFiniteEntry);
            }
            cr += cv * r_vec[col];
            col += 1;
        }

        let mut abr = 0.0f32;
        let mut abs_ab = 0.0f32;
        let mut t = 0;
        while t < k {
            let av = ftz_canonical_f32(a[row * k + t]);
            if !av.is_finite() {
                return Err(HighamError::NonFiniteEntry);
            }
            abr += av * br[t];
            abs_ab += f32::from_bits(f32_abs_bits(av)) * abs_br[t];
            t += 1;
        }

        let residual = f32::from_bits(f32_abs_bits(abr - cr));
        let bound = (gamma_k * abs_ab).max(1e-6);
        let ratio = residual / bound;
        if ratio > max_ratio {
            max_ratio = ratio;
        }
        if residual > bound {
            violations += 1;
        }
        row += 1;
    }

    Ok(HighamCheckResult {
        passed: violations == 0,
        violations,
        max_residual_to_bound_ratio: max_ratio,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn higham_rademacher_accepts_honest_fp16_and_rejects_poisoned_output() {
        let a = [1.0f32, 2.0, 3.0, 4.0];
        let b = [0.5f32, -1.0, 1.5, 2.0];
        let c = [3.5f32, 3.0, 7.5, 5.0];
        let Ok(ok) = verify_rademacher_higham_residual(
            2,
            2,
            2,
            &a,
            &b,
            &c,
            HIGHAM_UNIT_ROUNDOFF_FP16,
            11,
            22,
        ) else {
            assert_eq!(0, 1);
            return;
        };
        assert!(ok.passed);

        let c_bad = [3.5f32, 3.0, 7.5, 9.0];
        let Ok(bad) = verify_rademacher_higham_residual(
            2,
            2,
            2,
            &a,
            &b,
            &c_bad,
            HIGHAM_UNIT_ROUNDOFF_FP16,
            11,
            22,
        ) else {
            assert_eq!(0, 1);
            return;
        };
        assert!(!bad.passed);
        assert_eq!(bad.violations, 1);
    }
}