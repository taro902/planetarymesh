use crate::subnormal_ftz_nan::{
    F32_EXP_BIAS, F32_FRAC_MASK, F32_MANTISSA_BITS, F32_SIGN_MASK, FloatClassError,
    dyadic_i64_to_f32, f32_pow2_normal, ftz_canonical_bits, ftz_canonical_f32,
};

pub const OZAKI_FMA_TILE_K: usize = 256;
pub const OZAKI_MAX_DIGIT: i8 = 127;
pub const OZAKI_MAX_TILE_SUM: u64 = 4_129_024;
pub const OZAKI_MIN_ANCHOR_EXP: i32 = -120;
pub const OZAKI_MAX_ANCHOR_EXP: i32 = 127;
pub const OZAKI_SLICES_EXACT_F32: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OzakiError {
    NonFiniteInput,
    AnchorExponentOutOfRange(i32),
    LengthMismatch { a_len: usize, b_len: usize },
    TileExceedsFmaBound { len: usize, max: usize },
    DigitOutOfRange { index: usize, value: i8 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OzakiSliceStep {
    pub digit: i8,
    pub delta_exp2: i32,
    pub extracted_term: f32,
    pub residual: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OzakiExactDecomposition {
    pub base_anchor_exp: i32,
    pub digits: [i8; OZAKI_SLICES_EXACT_F32],
    pub delta_exps: [i32; OZAKI_SLICES_EXACT_F32],
    pub final_residual: f32,
}

#[must_use]
pub const fn extract_slice_step(value: f32, anchor_exp: i32) -> Result<OzakiSliceStep, OzakiError> {
    if anchor_exp < OZAKI_MIN_ANCHOR_EXP || anchor_exp > OZAKI_MAX_ANCHOR_EXP {
        return Err(OzakiError::AnchorExponentOutOfRange(anchor_exp));
    }
    let bits = ftz_canonical_bits(value.to_bits());
    let exp_bits = (bits >> F32_MANTISSA_BITS) & 0xFF;
    if exp_bits == 0xFF {
        return Err(OzakiError::NonFiniteInput);
    }
    let delta_exp2 = anchor_exp - 6;
    if exp_bits == 0 {
        return Ok(OzakiSliceStep {
            digit: 0,
            delta_exp2,
            extracted_term: 0.0,
            residual: 0.0,
        });
    }

    let neg = (bits & F32_SIGN_MASK) != 0;
    let e_x = (exp_bits as i32) - F32_EXP_BIAS;
    let m = (1u32 << F32_MANTISSA_BITS) | (bits & F32_FRAC_MASK);

    let shift = e_x - anchor_exp - 17;
    let q_mag: u32 = if e_x < delta_exp2 {
        0
    } else if shift >= 0 {
        OZAKI_MAX_DIGIT as u32
    } else {
        let rshift = (-shift) as u32;
        if rshift >= 32 {
            0
        } else {
            let raw_q = m >> rshift;
            if raw_q > (OZAKI_MAX_DIGIT as u32) {
                OZAKI_MAX_DIGIT as u32
            } else {
                raw_q
            }
        }
    };

    let digit = if neg {
        -(q_mag as i8)
    } else {
        q_mag as i8
    };
    let extracted_term = dyadic_i64_to_f32(digit as i64, delta_exp2);
    let clean_x = f32::from_bits(bits);
    let residual = ftz_canonical_f32(clean_x - extracted_term);

    Ok(OzakiSliceStep {
        digit,
        delta_exp2,
        extracted_term,
        residual,
    })
}

#[must_use]
pub const fn max_normal_exponent(values: &[f32]) -> Result<Option<i32>, OzakiError> {
    let mut found = false;
    let mut max_exp = i32::MIN;
    let mut i = 0;
    while i < values.len() {
        let bits = ftz_canonical_bits(values[i].to_bits());
        let exp_bits = (bits >> F32_MANTISSA_BITS) & 0xFF;
        if exp_bits == 0xFF {
            return Err(OzakiError::NonFiniteInput);
        }
        if exp_bits != 0 {
            let e = (exp_bits as i32) - F32_EXP_BIAS;
            if !found || e > max_exp {
                max_exp = e;
                found = true;
            }
        }
        i += 1;
    }
    if found {
        Ok(Some(max_exp))
    } else {
        Ok(None)
    }
}

#[must_use]
pub fn ozaki_extract_slice_vector(
    residuals: &mut [f32],
    out_digits: &mut [i8],
) -> Result<Option<i32>, OzakiError> {
    if residuals.len() != out_digits.len() {
        return Err(OzakiError::LengthMismatch {
            a_len: residuals.len(),
            b_len: out_digits.len(),
        });
    }
    let Some(raw_max_exp) = max_normal_exponent(residuals)? else {
        out_digits.fill(0);
        return Ok(None);
    };
    let anchor_exp = if raw_max_exp < OZAKI_MIN_ANCHOR_EXP {
        OZAKI_MIN_ANCHOR_EXP
    } else {
        raw_max_exp
    };
    let mut i = 0;
    while i < residuals.len() {
        let step = extract_slice_step(residuals[i], anchor_exp)?;
        out_digits[i] = step.digit;
        residuals[i] = step.residual;
        i += 1;
    }
    Ok(Some(anchor_exp - 6))
}

#[must_use]
pub const fn ozaki_decompose_f32_exact(value: f32) -> Result<OzakiExactDecomposition, OzakiError> {
    let bits = ftz_canonical_bits(value.to_bits());
    let exp_bits = (bits >> F32_MANTISSA_BITS) & 0xFF;
    if exp_bits == 0xFF {
        return Err(OzakiError::NonFiniteInput);
    }
    if exp_bits == 0 {
        return Ok(OzakiExactDecomposition {
            base_anchor_exp: 0,
            digits: [0; OZAKI_SLICES_EXACT_F32],
            delta_exps: [0; OZAKI_SLICES_EXACT_F32],
            final_residual: 0.0,
        });
    }
    let e0 = (exp_bits as i32) - F32_EXP_BIAS;
    if e0 < -99 {
        return Err(OzakiError::AnchorExponentOutOfRange(e0));
    }

    let mut digits = [0i8; OZAKI_SLICES_EXACT_F32];
    let mut delta_exps = [0i32; OZAKI_SLICES_EXACT_F32];
    let mut rem = f32::from_bits(bits);
    let mut s = 0;
    while s < OZAKI_SLICES_EXACT_F32 {
        let e_p = e0 - 7 * (s as i32);
        let step = match extract_slice_step(rem, e_p) {
            Ok(st) => st,
            Err(err) => return Err(err),
        };
        digits[s] = step.digit;
        delta_exps[s] = step.delta_exp2;
        rem = step.residual;
        s += 1;
    }

    Ok(OzakiExactDecomposition {
        base_anchor_exp: e0,
        digits,
        delta_exps,
        final_residual: rem,
    })
}

#[must_use]
pub fn ozaki_dot_tile_exact_i32(a: &[i8], b: &[i8]) -> Result<i32, OzakiError> {
    if a.len() != b.len() {
        return Err(OzakiError::LengthMismatch {
            a_len: a.len(),
            b_len: b.len(),
        });
    }
    if a.len() > OZAKI_FMA_TILE_K {
        return Err(OzakiError::TileExceedsFmaBound {
            len: a.len(),
            max: OZAKI_FMA_TILE_K,
        });
    }
    let mut fp32_acc = 0.0f32;
    let mut k = 0;
    while k < a.len() {
        if a[k] == i8::MIN {
            return Err(OzakiError::DigitOutOfRange {
                index: k,
                value: a[k],
            });
        }
        if b[k] == i8::MIN {
            return Err(OzakiError::DigitOutOfRange {
                index: k,
                value: b[k],
            });
        }
        fp32_acc += (a[k] as f32) * (b[k] as f32);
        k += 1;
    }
    Ok(fp32_acc as i32)
}

#[must_use]
pub const fn delta_scale_f32(anchor_exp: i32) -> Result<f32, FloatClassError> {
    f32_pow2_normal(anchor_exp - 6)
}

const _: () = {
    assert!((OZAKI_FMA_TILE_K as u64) * (OZAKI_MAX_DIGIT as u64) * (OZAKI_MAX_DIGIT as u64) == OZAKI_MAX_TILE_SUM);
    assert!(OZAKI_MAX_TILE_SUM < (1u64 << 22));
    assert!(OZAKI_MAX_TILE_SUM < (1u64 << 24));
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_slice_exact_zero_residual_and_outlier_extraction() {
        let samples = [1.0f32, -1.0, 3.1415927, -2.7182817, 1.9999999, 1e20, -1e-20];
        for &v in &samples {
            let Ok(dec) = ozaki_decompose_f32_exact(v) else {
                assert_eq!(0, 1);
                return;
            };
            assert_eq!(dec.final_residual, 0.0);
            let mut sum = 0.0f64;
            for s in 0..OZAKI_SLICES_EXACT_F32 {
                assert!(dec.digits[s] >= -OZAKI_MAX_DIGIT && dec.digits[s] <= OZAKI_MAX_DIGIT);
                sum += (dec.digits[s] as f64) * (dyadic_i64_to_f32(1, dec.delta_exps[s]) as f64);
            }
            assert_eq!(sum as f32, v);
        }

        let mut vec = [1.0e12f32, 0.25f32, -3.5f32, 1.0e-6f32];
        let mut digits = [0i8; 4];
        let Ok(Some(_)) = ozaki_extract_slice_vector(&mut vec, &mut digits) else {
            assert_eq!(0, 1);
            return;
        };
        assert_ne!(digits[0], 0);
        assert_eq!(digits[1], 0);
        assert_eq!(vec[1], 0.25f32);
    }

    #[test]
    fn ozaki_tile_fma_max_bound_exact() {
        let a = [OZAKI_MAX_DIGIT; OZAKI_FMA_TILE_K];
        let b = [OZAKI_MAX_DIGIT; OZAKI_FMA_TILE_K];
        assert_eq!(ozaki_dot_tile_exact_i32(&a, &b), Ok(OZAKI_MAX_TILE_SUM as i32));
    }
}
