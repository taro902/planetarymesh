pub const CANONICAL_ZERO_BITS: u32 = 0x0000_0000;
pub const CANONICAL_NAN_BITS: u32 = 0x7FC0_0000;
pub const POS_INF_BITS: u32 = 0x7F80_0000;
pub const NEG_INF_BITS: u32 = 0xFF80_0000;

pub const F32_EXP_BIAS: i32 = 127;
pub const F32_MIN_NORMAL_EXP: i32 = -126;
pub const F32_MAX_NORMAL_EXP: i32 = 127;
pub const F32_MANTISSA_BITS: u32 = 23;
pub const F32_SIGNIFICAND_BITS: u32 = 24;
pub const F32_SIGN_MASK: u32 = 0x8000_0000;
pub const F32_EXP_MASK: u32 = 0x7F80_0000;
pub const F32_FRAC_MASK: u32 = 0x007F_FFFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FloatClassError {
    NaN,
    Infinity,
    ExponentOutOfRange(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExactDyadicF32 {
    pub signed_mantissa: i32,
    pub exp2: i32,
}

#[must_use]
pub const fn is_subnormal_bits(bits: u32) -> bool {
    (bits & F32_EXP_MASK) == 0 && (bits & F32_FRAC_MASK) != 0
}

#[must_use]
pub const fn is_finite_normal_or_zero(bits: u32) -> bool {
    (bits & F32_EXP_MASK) != F32_EXP_MASK
}

#[must_use]
pub const fn ftz_canonical_bits(bits: u32) -> u32 {
    let exp = (bits >> F32_MANTISSA_BITS) & 0xFF;
    let frac = bits & F32_FRAC_MASK;
    if exp == 0 {
        return CANONICAL_ZERO_BITS;
    }
    if exp == 0xFF && frac != 0 {
        return CANONICAL_NAN_BITS;
    }
    bits
}

#[must_use]
pub const fn ftz_canonical_f32(value: f32) -> f32 {
    f32::from_bits(ftz_canonical_bits(value.to_bits()))
}

#[must_use]
pub const fn f32_abs_bits(value: f32) -> u32 {
    ftz_canonical_bits(value.to_bits()) & !F32_SIGN_MASK
}

#[must_use]
pub const fn f32_abs_det(value: f32) -> f32 {
    f32::from_bits(f32_abs_bits(value))
}

pub fn sanitize_slice_in_place(values: &mut [f32]) {
    let mut i = 0;
    while i < values.len() {
        values[i] = ftz_canonical_f32(values[i]);
        i += 1;
    }
}

#[must_use]
pub const fn f32_pow2_normal(exp: i32) -> Result<f32, FloatClassError> {
    if exp < F32_MIN_NORMAL_EXP || exp > F32_MAX_NORMAL_EXP {
        return Err(FloatClassError::ExponentOutOfRange(exp));
    }
    let biased = (exp + F32_EXP_BIAS) as u32;
    Ok(f32::from_bits(biased << F32_MANTISSA_BITS))
}

#[must_use]
pub const fn extract_exact_dyadic(value: f32) -> Result<ExactDyadicF32, FloatClassError> {
    let bits = ftz_canonical_bits(value.to_bits());
    let exp_bits = (bits >> F32_MANTISSA_BITS) & 0xFF;
    let frac = bits & F32_FRAC_MASK;
    if exp_bits == 0xFF {
        if frac == 0 {
            return Err(FloatClassError::Infinity);
        }
        return Err(FloatClassError::NaN);
    }
    if exp_bits == 0 {
        return Ok(ExactDyadicF32 {
            signed_mantissa: 0,
            exp2: 0,
        });
    }
    let mag = ((1u32 << F32_MANTISSA_BITS) | frac) as i32;
    let signed_mantissa = if (bits & F32_SIGN_MASK) != 0 { -mag } else { mag };
    let exp2 = (exp_bits as i32) - F32_EXP_BIAS - (F32_MANTISSA_BITS as i32);
    Ok(ExactDyadicF32 {
        signed_mantissa,
        exp2,
    })
}

#[must_use]
pub const fn dyadic_u128_to_f32(neg: bool, mag: u128, exp2: i32) -> f32 {
    if mag == 0 {
        return f32::from_bits(CANONICAL_ZERO_BITS);
    }
    let bit_len = 128u32 - mag.leading_zeros();
    let exp_i64 = (exp2 as i64) + (bit_len as i64) - 1;
    if exp_i64 > 127 {
        return f32::from_bits(if neg { NEG_INF_BITS } else { POS_INF_BITS });
    }
    if exp_i64 < -126 {
        return f32::from_bits(CANONICAL_ZERO_BITS);
    }
    let mut exp = exp_i64 as i32;
    let mut mant: u32 = if bit_len > F32_SIGNIFICAND_BITS {
        let shift = bit_len - F32_SIGNIFICAND_BITS;
        let q = (mag >> shift) as u32;
        let rem_mask = (1u128 << shift) - 1;
        let rem = mag & rem_mask;
        let half = 1u128 << (shift - 1);
        if rem > half || (rem == half && (q & 1) != 0) {
            q + 1
        } else {
            q
        }
    } else {
        (mag << (F32_SIGNIFICAND_BITS - bit_len)) as u32
    };

    if mant >= (1u32 << F32_SIGNIFICAND_BITS) {
        mant >>= 1;
        exp += 1;
    }

    if exp > F32_MAX_NORMAL_EXP {
        return f32::from_bits(if neg { NEG_INF_BITS } else { POS_INF_BITS });
    }
    if exp < F32_MIN_NORMAL_EXP {
        return f32::from_bits(CANONICAL_ZERO_BITS);
    }

    let sign_bit = if neg { F32_SIGN_MASK } else { 0 };
    let biased = ((exp + F32_EXP_BIAS) as u32) << F32_MANTISSA_BITS;
    f32::from_bits(sign_bit | biased | (mant & F32_FRAC_MASK))
}

#[must_use]
pub const fn dyadic_i64_to_f32(signed_val: i64, exp2: i32) -> f32 {
    let neg = signed_val < 0;
    let mag = signed_val.unsigned_abs() as u128;
    dyadic_u128_to_f32(neg, mag, exp2)
}

#[must_use]
pub const fn f32_to_q824_sat(value: f32) -> i32 {
    let bits = ftz_canonical_bits(value.to_bits());
    let exp_bits = (bits >> F32_MANTISSA_BITS) & 0xFF;
    let neg = (bits & F32_SIGN_MASK) != 0;
    if exp_bits == 0 {
        return 0;
    }
    if exp_bits == 0xFF {
        let frac = bits & F32_FRAC_MASK;
        if frac != 0 {
            return 0;
        }
        return if neg { i32::MIN } else { i32::MAX };
    }
    let e_x = (exp_bits as i32) - F32_EXP_BIAS;
    let m: u64 = ((1u32 << F32_MANTISSA_BITS) | (bits & F32_FRAC_MASK)) as u64;
    let shift = e_x + 1;
    let scaled: u64 = if shift >= 32 {
        return if neg { i32::MIN } else { i32::MAX };
    } else if shift >= 0 {
        m << (shift as u32)
    } else {
        let rshift = (-shift) as u32;
        if rshift >= 64 {
            0
        } else {
            let q = m >> rshift;
            let half = 1u64 << (rshift - 1);
            let rem = m & ((1u64 << rshift) - 1);
            if rem > half || (rem == half && (q & 1) != 0) {
                q + 1
            } else {
                q
            }
        }
    };

    if neg {
        if scaled >= (i32::MIN.unsigned_abs() as u64) {
            i32::MIN
        } else {
            -(scaled as i32)
        }
    } else if scaled >= (i32::MAX as u64) {
        i32::MAX
    } else {
        scaled as i32
    }
}

#[must_use]
pub const fn q824_to_f32(q: i32) -> f32 {
    dyadic_i64_to_f32(q as i64, -24)
}

#[must_use]
pub const fn f32_total_order_key(value: f32) -> u32 {
    let bits = ftz_canonical_bits(value.to_bits());
    let mask = if (bits & F32_SIGN_MASK) != 0 {
        0xFFFF_FFFFu32
    } else {
        F32_SIGN_MASK
    };
    bits ^ mask
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ftz_and_canonical_nan_hygiene() {
        assert_eq!(ftz_canonical_bits(0x8000_0000), CANONICAL_ZERO_BITS);
        assert_eq!(ftz_canonical_bits(0x0000_0001), CANONICAL_ZERO_BITS);
        assert_eq!(ftz_canonical_bits(0x807F_FFFF), CANONICAL_ZERO_BITS);
        assert_eq!(ftz_canonical_bits(0x7F80_0001), CANONICAL_NAN_BITS);
        assert_eq!(ftz_canonical_bits(0xFFFF_FFFF), CANONICAL_NAN_BITS);
        assert_eq!(ftz_canonical_bits(POS_INF_BITS), POS_INF_BITS);
        assert_eq!(ftz_canonical_bits(NEG_INF_BITS), NEG_INF_BITS);
        assert!(is_subnormal_bits(0x0000_0001));
        assert!(!is_subnormal_bits(0x0000_0000));
    }

    #[test]
    fn dyadic_and_q824_roundtrips() {
        assert_eq!(f32_to_q824_sat(1.0), 1 << 24);
        assert_eq!(f32_to_q824_sat(-2.5), -(5 << 23));
        assert_eq!(q824_to_f32(1 << 24), 1.0);
        assert_eq!(q824_to_f32(-(5 << 23)), -2.5);
        assert_eq!(f32_pow2_normal(0), Ok(1.0));
        assert_eq!(f32_pow2_normal(-126), Ok(f32::from_bits(0x0080_0000)));
        assert!(f32_total_order_key(-2.0) < f32_total_order_key(-1.0));
        assert!(f32_total_order_key(-1.0) < f32_total_order_key(0.0));
        assert!(f32_total_order_key(0.0) < f32_total_order_key(1.0));
    }

    fn xorshift64(state: &mut u64) -> u64 {
        let mut x = *state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *state = x;
        x
    }

    #[test]
    fn prop_ftz_nan_inf_subnormal_sweep() {
        let mut rng = 0xF720_CA40_1234_5678u64;
        for _ in 0..2_048 {
            let r = xorshift64(&mut rng) as u32;
            let sign = r & F32_SIGN_MASK;
            let nan_bits = sign | POS_INF_BITS | (1u32 | (r & (F32_FRAC_MASK - 1)));
            assert_eq!(ftz_canonical_bits(nan_bits), CANONICAL_NAN_BITS);
            assert!(!is_finite_normal_or_zero(nan_bits));

            let sub_bits = sign | (1u32 | (r & (F32_FRAC_MASK - 1)));
            assert!(is_subnormal_bits(sub_bits));
            assert_eq!(ftz_canonical_bits(sub_bits), CANONICAL_ZERO_BITS);
            assert_eq!(f32_abs_bits(f32::from_bits(sub_bits)), CANONICAL_ZERO_BITS);
        }

        assert_eq!(
            f32_total_order_key(f32::from_bits(0x8000_0000)),
            f32_total_order_key(f32::from_bits(0x0000_0000))
        );
        let ordered = [
            f32::NEG_INFINITY,
            -f32::MAX,
            -1.0,
            -f32::MIN_POSITIVE,
            0.0,
            f32::MIN_POSITIVE,
            1.0,
            f32::MAX,
            f32::INFINITY,
        ];
        for w in ordered.windows(2) {
            assert!(f32_total_order_key(w[0]) < f32_total_order_key(w[1]));
        }
    }

    #[test]
    fn prop_dyadic_and_q824_roundtrip_extremes() {
        assert_eq!(f32_to_q824_sat(f32::NAN), 0);
        assert_eq!(f32_to_q824_sat(f32::INFINITY), i32::MAX);
        assert_eq!(f32_to_q824_sat(f32::NEG_INFINITY), i32::MIN);
        assert_eq!(f32_to_q824_sat(128.0), i32::MAX);
        assert_eq!(f32_to_q824_sat(-128.0), i32::MIN);
        assert_eq!(f32_to_q824_sat(f32::from_bits(0x0000_0001)), 0);
        assert_eq!(f32_to_q824_sat(f32::MIN_POSITIVE), 0);
        assert_eq!(dyadic_i64_to_f32(i64::MIN, 120).to_bits(), NEG_INF_BITS);
        assert_eq!(dyadic_i64_to_f32(i64::MAX, 120).to_bits(), POS_INF_BITS);
        assert_eq!(dyadic_i64_to_f32(1, -127).to_bits(), CANONICAL_ZERO_BITS);
        assert_eq!(dyadic_u128_to_f32(false, u128::MAX, 0).to_bits(), POS_INF_BITS);
        assert_eq!(dyadic_u128_to_f32(true, u128::MAX, -254).to_bits(), CANONICAL_ZERO_BITS);
        assert_eq!(Ok(-dyadic_u128_to_f32(true, u128::MAX, -200)), f32_pow2_normal(-72));
        assert_eq!(f32_pow2_normal(-127), Err(FloatClassError::ExponentOutOfRange(-127)));
        assert_eq!(f32_pow2_normal(128), Err(FloatClassError::ExponentOutOfRange(128)));
        assert_eq!(extract_exact_dyadic(f32::NAN), Err(FloatClassError::NaN));
        assert_eq!(extract_exact_dyadic(f32::INFINITY), Err(FloatClassError::Infinity));
    }

    #[test]
    fn adv_f32_to_q824_sat_and_subnormal_boundary_sweep() {
        for bits in [0x0000_0001u32, 0x0040_0000, 0x007F_FFFF, 0x8000_0001, 0x807F_FFFF] {
            let f = f32::from_bits(bits);
            assert_eq!(f32_to_q824_sat(f), 0);
            assert_eq!(ftz_canonical_bits(bits), CANONICAL_ZERO_BITS);
        }
        assert_eq!(f32_to_q824_sat(f32::from_bits(0x7F80_0001)), 0);
        assert_eq!(f32_to_q824_sat(f32::from_bits(0xFFC0_1234)), 0);
        assert_eq!(f32_to_q824_sat(127.999_99), 2_147_483_520);
        assert_eq!(f32_to_q824_sat(-128.000_01), i32::MIN);
        assert_eq!(f32_to_q824_sat(f32::MAX), i32::MAX);
        assert_eq!(f32_to_q824_sat(-f32::MAX), i32::MIN);
        assert_eq!(dyadic_i64_to_f32(0, 127).to_bits(), CANONICAL_ZERO_BITS);
        assert_eq!(dyadic_u128_to_f32(true, 0, 127).to_bits(), CANONICAL_ZERO_BITS);
    }
}
