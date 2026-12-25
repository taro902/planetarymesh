use crate::subnormal_ftz_nan::{
    CANONICAL_NAN_BITS, CANONICAL_ZERO_BITS, F32_EXP_BIAS, F32_FRAC_MASK, F32_MANTISSA_BITS,
    F32_SIGN_MASK, NEG_INF_BITS, POS_INF_BITS, dyadic_u128_to_f32, f32_to_q824_sat,
    ftz_canonical_bits, q824_to_f32,
};

pub const Q824_SHIFT: u32 = 24;
pub const Q824_ONE: i32 = 1 << Q824_SHIFT;
pub const Q824_HALF: i32 = 1 << (Q824_SHIFT - 1);

pub const LOG2_E_Q824: i32 = 24_204_406;
pub const LN_2_Q824: i32 = 11_629_080;
pub const SQRT_2_OVER_PI_Q824: i32 = 13_386_282;
pub const GELU_CUBIC_C_Q824: i32 = 750_193;

pub const EXP2_REMEZ_DEG5_Q824: [i32; 6] = [
    16_777_214,
    11_629_207,
    4_028_876,
    937_280,
    150_036,
    31_817,
];

pub const LOG2_S_REMEZ_DEG5_Q824: [i32; 6] = [
    -8,
    48_410_333,
    -49_276,
    16_707_284,
    -2_826_984,
    15_072_321,
];

#[must_use]
pub const fn mul_q824(a: i32, b: i32) -> i32 {
    let prod = (a as i64) * (b as i64);
    let rounded = if prod >= 0 {
        (prod + (1i64 << 23)) >> Q824_SHIFT
    } else {
        -((-prod + (1i64 << 23)) >> Q824_SHIFT)
    };
    if rounded > (i32::MAX as i64) {
        i32::MAX
    } else if rounded < (i32::MIN as i64) {
        i32::MIN
    } else {
        rounded as i32
    }
}

#[must_use]
pub const fn mul_q824_wide(a: i64, b: i64) -> i64 {
    let prod = (a as i128) * (b as i128);
    if prod >= 0 {
        ((prod + (1i128 << 23)) >> Q824_SHIFT) as i64
    } else {
        -((-prod + (1i128 << 23)) >> Q824_SHIFT) as i64
    }
}

#[must_use]
pub const fn div_q824(num: i32, den: i32) -> i32 {
    if den == 0 {
        return if num >= 0 { i32::MAX } else { i32::MIN };
    }
    let scaled = (num as i64) << Q824_SHIFT;
    let d = den as i64;
    let abs_n = scaled.unsigned_abs();
    let abs_d = d.unsigned_abs();
    let q = (abs_n + (abs_d >> 1)) / abs_d;
    let neg = (scaled < 0) != (d < 0);
    if neg {
        if q >= (i32::MIN.unsigned_abs() as u64) {
            i32::MIN
        } else {
            -(q as i32)
        }
    } else if q >= (i32::MAX as u64) {
        i32::MAX
    } else {
        q as i32
    }
}

#[must_use]
pub const fn exp2_frac_q824(f_q824: i32) -> i32 {
    let f = if f_q824 < 0 {
        0
    } else if f_q824 > Q824_ONE {
        Q824_ONE
    } else {
        f_q824
    };
    let mut acc = EXP2_REMEZ_DEG5_Q824[5];
    acc = mul_q824(acc, f) + EXP2_REMEZ_DEG5_Q824[4];
    acc = mul_q824(acc, f) + EXP2_REMEZ_DEG5_Q824[3];
    acc = mul_q824(acc, f) + EXP2_REMEZ_DEG5_Q824[2];
    acc = mul_q824(acc, f) + EXP2_REMEZ_DEG5_Q824[1];
    mul_q824(acc, f) + EXP2_REMEZ_DEG5_Q824[0]
}

#[must_use]
pub const fn exp_f32_det(x: f32) -> f32 {
    let bits = ftz_canonical_bits(x.to_bits());
    let exp_bits = (bits >> F32_MANTISSA_BITS) & 0xFF;
    let frac = bits & F32_FRAC_MASK;
    let neg = (bits & F32_SIGN_MASK) != 0;
    if exp_bits == 0xFF {
        if frac != 0 {
            return f32::from_bits(CANONICAL_NAN_BITS);
        }
        return f32::from_bits(if neg {
            CANONICAL_ZERO_BITS
        } else {
            POS_INF_BITS
        });
    }
    if exp_bits == 0 {
        return 1.0;
    }

    let clean_x = f32::from_bits(bits);
    if clean_x > 88.722_84 {
        return f32::from_bits(POS_INF_BITS);
    }
    if clean_x < -87.336_55 {
        return f32::from_bits(CANONICAL_ZERO_BITS);
    }

    let x_q24 = f32_to_q824_sat(clean_x) as i64;
    let t_q24 = mul_q824_wide(x_q24, LOG2_E_Q824 as i64);
    let k = (t_q24 >> Q824_SHIFT) as i32;
    let f = (t_q24 - ((k as i64) << Q824_SHIFT)) as i32;
    let p = exp2_frac_q824(f);
    if p <= 0 {
        return f32::from_bits(CANONICAL_ZERO_BITS);
    }
    dyadic_u128_to_f32(false, p as u128, k - (Q824_SHIFT as i32))
}

#[must_use]
pub const fn log2_f32_det(x: f32) -> f32 {
    let bits = ftz_canonical_bits(x.to_bits());
    let exp_bits = (bits >> F32_MANTISSA_BITS) & 0xFF;
    let frac = bits & F32_FRAC_MASK;
    let neg = (bits & F32_SIGN_MASK) != 0;
    if exp_bits == 0xFF {
        if frac != 0 || neg {
            return f32::from_bits(CANONICAL_NAN_BITS);
        }
        return f32::from_bits(POS_INF_BITS);
    }
    if exp_bits == 0 {
        return f32::from_bits(NEG_INF_BITS);
    }
    if neg {
        return f32::from_bits(CANONICAL_NAN_BITS);
    }

    let k = (exp_bits as i32) - F32_EXP_BIAS;
    let m_q24 = Q824_ONE + ((frac as i32) << 1);
    let s_q24 = div_q824(m_q24 - Q824_ONE, m_q24 + Q824_ONE);
    let mut poly = LOG2_S_REMEZ_DEG5_Q824[5];
    poly = mul_q824(poly, s_q24) + LOG2_S_REMEZ_DEG5_Q824[4];
    poly = mul_q824(poly, s_q24) + LOG2_S_REMEZ_DEG5_Q824[3];
    poly = mul_q824(poly, s_q24) + LOG2_S_REMEZ_DEG5_Q824[2];
    poly = mul_q824(poly, s_q24) + LOG2_S_REMEZ_DEG5_Q824[1];
    poly = mul_q824(poly, s_q24) + LOG2_S_REMEZ_DEG5_Q824[0];

    let total_q24 = ((k as i64) << Q824_SHIFT) + (poly as i64);
    let res_neg = total_q24 < 0;
    dyadic_u128_to_f32(res_neg, total_q24.unsigned_abs() as u128, -24)
}

#[must_use]
pub const fn ln_f32_det(x: f32) -> f32 {
    let l2 = log2_f32_det(x);
    let bits = ftz_canonical_bits(l2.to_bits());
    let exp_bits = (bits >> F32_MANTISSA_BITS) & 0xFF;
    if exp_bits == 0xFF || exp_bits == 0 {
        return l2;
    }
    let l2_q24 = f32_to_q824_sat(l2) as i64;
    let ln_q24 = mul_q824_wide(l2_q24, LN_2_Q824 as i64);
    let neg = ln_q24 < 0;
    dyadic_u128_to_f32(neg, ln_q24.unsigned_abs() as u128, -24)
}

#[must_use]
const fn exp_neg_q824(non_neg_x_q24: i64) -> i32 {
    if non_neg_x_q24 <= 0 {
        return Q824_ONE;
    }
    let t = mul_q824_wide(-non_neg_x_q24, LOG2_E_Q824 as i64);
    let k = (t >> Q824_SHIFT) as i32;
    let f = (t - ((k as i64) << Q824_SHIFT)) as i32;
    let p = exp2_frac_q824(f);
    let rshift = -k;
    if rshift >= 31 {
        0
    } else if rshift <= 0 {
        p
    } else {
        p >> (rshift as u32)
    }
}

#[must_use]
pub const fn tanh_q824(x_q824: i32) -> i32 {
    let neg = x_q824 < 0;
    let ax = (x_q824 as i64).abs();
    let res = if ax >= 10 * (Q824_ONE as i64) {
        Q824_ONE
    } else {
        let e_neg2x = exp_neg_q824(ax << 1);
        div_q824(Q824_ONE - e_neg2x, Q824_ONE + e_neg2x)
    };
    if neg { -res } else { res }
}

#[must_use]
pub const fn tanh_f32_det(x: f32) -> f32 {
    let bits = ftz_canonical_bits(x.to_bits());
    let exp_bits = (bits >> F32_MANTISSA_BITS) & 0xFF;
    let frac = bits & F32_FRAC_MASK;
    let neg = (bits & F32_SIGN_MASK) != 0;
    if exp_bits == 0xFF {
        if frac != 0 {
            return f32::from_bits(CANONICAL_NAN_BITS);
        }
        return if neg { -1.0 } else { 1.0 };
    }
    if exp_bits == 0 {
        return 0.0;
    }
    q824_to_f32(tanh_q824(f32_to_q824_sat(f32::from_bits(bits))))
}

#[must_use]
pub const fn sigmoid_q824(x_q824: i32) -> i32 {
    let neg = x_q824 < 0;
    let ax = (x_q824 as i64).abs();
    if ax >= 18 * (Q824_ONE as i64) {
        return if neg { 0 } else { Q824_ONE };
    }
    let e_neg = exp_neg_q824(ax);
    if neg {
        div_q824(e_neg, Q824_ONE + e_neg)
    } else {
        div_q824(Q824_ONE, Q824_ONE + e_neg)
    }
}

#[must_use]
pub const fn sigmoid_f32_det(x: f32) -> f32 {
    let bits = ftz_canonical_bits(x.to_bits());
    let exp_bits = (bits >> F32_MANTISSA_BITS) & 0xFF;
    let frac = bits & F32_FRAC_MASK;
    let neg = (bits & F32_SIGN_MASK) != 0;
    if exp_bits == 0xFF {
        if frac != 0 {
            return f32::from_bits(CANONICAL_NAN_BITS);
        }
        return if neg { 0.0 } else { 1.0 };
    }
    q824_to_f32(sigmoid_q824(f32_to_q824_sat(f32::from_bits(bits))))
}

#[must_use]
pub const fn silu_f32_det(x: f32) -> f32 {
    let clean = f32::from_bits(ftz_canonical_bits(x.to_bits()));
    let bits = clean.to_bits();
    if bits == NEG_INF_BITS {
        return f32::from_bits(CANONICAL_ZERO_BITS);
    }
    f32::from_bits(ftz_canonical_bits((clean * sigmoid_f32_det(clean)).to_bits()))
}

#[must_use]
pub const fn gelu_q824(x_q824: i32) -> i32 {
    if x_q824 <= -10 * Q824_ONE {
        return 0;
    }
    if x_q824 >= 10 * Q824_ONE {
        return x_q824;
    }
    let x2 = mul_q824(x_q824, x_q824);
    let x3 = mul_q824(x2, x_q824);
    let inner = mul_q824(SQRT_2_OVER_PI_Q824, x_q824 + mul_q824(GELU_CUBIC_C_Q824, x3));
    let th = tanh_q824(inner);
    mul_q824(x_q824 >> 1, Q824_ONE + th)
}

#[must_use]
pub const fn gelu_f32_det(x: f32) -> f32 {
    let bits = ftz_canonical_bits(x.to_bits());
    let exp_bits = (bits >> F32_MANTISSA_BITS) & 0xFF;
    let frac = bits & F32_FRAC_MASK;
    let neg = (bits & F32_SIGN_MASK) != 0;
    if exp_bits == 0xFF {
        if frac != 0 {
            return f32::from_bits(CANONICAL_NAN_BITS);
        }
        return if neg { 0.0 } else { f32::from_bits(POS_INF_BITS) };
    }
    if exp_bits == 0 {
        return 0.0;
    }
    let clean = f32::from_bits(bits);
    if clean >= 10.0 {
        return clean;
    }
    if clean <= -10.0 {
        return 0.0;
    }
    q824_to_f32(gelu_q824(f32_to_q824_sat(clean)))
}

#[must_use]
pub fn softmax_det(logits: &[f32], out: &mut [f32]) -> bool {
    if logits.len() != out.len() || logits.is_empty() {
        return false;
    }
    let mut max_val = f32::from_bits(ftz_canonical_bits(logits[0].to_bits()));
    if max_val.is_nan() {
        return false;
    }
    let mut i = 1;
    while i < logits.len() {
        let v = f32::from_bits(ftz_canonical_bits(logits[i].to_bits()));
        if v.is_nan() {
            return false;
        }
        if v > max_val {
            max_val = v;
        }
        i += 1;
    }

    let mut sum = 0.0f32;
    let mut j = 0;
    while j < logits.len() {
        let shifted = f32::from_bits(ftz_canonical_bits((logits[j] - max_val).to_bits()));
        let e = exp_f32_det(shifted);
        out[j] = e;
        sum += e;
        j += 1;
    }
    if sum <= 0.0 || !sum.is_finite() {
        return false;
    }
    let mut k = 0;
    while k < out.len() {
        out[k] = f32::from_bits(ftz_canonical_bits((out[k] / sum).to_bits()));
        k += 1;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remez_q824_accuracy_and_softmax_normalization() {
        let e0 = exp_f32_det(0.0);
        assert!((e0 - 1.0).abs() < 1e-6);
        let e1 = exp_f32_det(1.0);
        assert!((e1 - core::f32::consts::E).abs() < 2e-6);
        let em2 = exp_f32_det(-2.0);
        assert!((em2 - 0.135_335_28).abs() < 2e-6);

        let l2 = log2_f32_det(8.0);
        assert!((l2 - 3.0).abs() < 2e-6);
        let lne = ln_f32_det(core::f32::consts::E);
        assert!((lne - 1.0).abs() < 2e-6);

        assert!((tanh_f32_det(0.0)).abs() < 1e-6);
        assert!((tanh_f32_det(1.0) - 0.761_594_2).abs() < 2e-6);
        assert!((sigmoid_f32_det(0.0) - 0.5).abs() < 1e-6);
        assert!((gelu_f32_det(1.0) - 0.841_192).abs() < 2e-6);

        let logits = [1.0f32, 2.0, 3.0, 0.5];
        let mut probs = [0.0f32; 4];
        assert!(softmax_det(&logits, &mut probs));
        let sum = probs[0] + probs[1] + probs[2] + probs[3];
        assert!((sum - 1.0).abs() < 1e-5);
        assert!(probs[2] > probs[1] && probs[1] > probs[0] && probs[0] > probs[3]);
    }

    #[test]
    fn prop_q824_mul_div_saturation_extremes() {
        assert_eq!(mul_q824(i32::MAX, i32::MAX), i32::MAX);
        assert_eq!(mul_q824(i32::MIN, i32::MIN), i32::MAX);
        assert_eq!(mul_q824(i32::MIN, i32::MAX), i32::MIN);
        assert_eq!(mul_q824(Q824_ONE, 123_456), 123_456);
        assert_eq!(mul_q824(-Q824_ONE, 123_456), -123_456);
        assert_eq!(div_q824(1, 0), i32::MAX);
        assert_eq!(div_q824(0, 0), i32::MAX);
        assert_eq!(div_q824(-1, 0), i32::MIN);
        assert_eq!(div_q824(i32::MIN, 1), i32::MIN);
        assert_eq!(div_q824(i32::MIN, -1), i32::MAX);
        assert_eq!(div_q824(Q824_ONE, Q824_ONE), Q824_ONE);
        assert_eq!(div_q824(3 * Q824_ONE, 2 * Q824_ONE), 3 * Q824_HALF);
    }

    #[test]
    fn prop_q824_transcendentals_monotonic_and_special_values() {
        let mut prev_ef = exp2_frac_q824(-Q824_ONE);
        let mut i = 0i32;
        while i <= Q824_ONE {
            let cur = exp2_frac_q824(i);
            assert!(cur >= prev_ef);
            prev_ef = cur;
            i += Q824_ONE / 256;
        }

        let mut prev_exp = exp_f32_det(-20.0);
        let mut prev_sig = sigmoid_f32_det(-20.0);
        let mut prev_tanh = tanh_f32_det(-20.0);
        for step in -200..=200 {
            let x = (step as f32) * 0.1;
            let e = exp_f32_det(x);
            let s = sigmoid_f32_det(x);
            let t = tanh_f32_det(x);
            assert!(e >= prev_exp);
            assert!(s >= prev_sig && (0.0..=1.0).contains(&s));
            assert!(t >= prev_tanh && (-1.0..=1.0).contains(&t));
            prev_exp = e;
            prev_sig = s;
            prev_tanh = t;
        }

        let mut prev_log = log2_f32_det(0.0625);
        for step in 1..=256 {
            let x = (step as f32) * 0.0625;
            let l = log2_f32_det(x);
            assert!(l >= prev_log);
            prev_log = l;
        }

        assert_eq!(exp_f32_det(f32::NAN).to_bits(), CANONICAL_NAN_BITS);
        assert_eq!(exp_f32_det(f32::INFINITY).to_bits(), POS_INF_BITS);
        assert_eq!(exp_f32_det(f32::NEG_INFINITY).to_bits(), CANONICAL_ZERO_BITS);
        assert_eq!(exp_f32_det(f32::from_bits(0x0000_0001)), 1.0);
        assert_eq!(log2_f32_det(-1.0).to_bits(), CANONICAL_NAN_BITS);
        assert_eq!(log2_f32_det(0.0).to_bits(), NEG_INF_BITS);
        assert_eq!(log2_f32_det(f32::from_bits(0x0000_0001)).to_bits(), NEG_INF_BITS);
        assert_eq!(ln_f32_det(f32::INFINITY).to_bits(), POS_INF_BITS);
        assert_eq!(tanh_q824(i32::MIN), -Q824_ONE);
        assert_eq!(tanh_q824(i32::MAX), Q824_ONE);
        assert_eq!(sigmoid_q824(i32::MIN), 0);
        assert_eq!(sigmoid_q824(i32::MAX), Q824_ONE);
        assert_eq!(gelu_q824(i32::MIN), 0);
        assert_eq!(gelu_q824(i32::MAX), i32::MAX);
        assert_eq!(gelu_f32_det(f32::NEG_INFINITY), 0.0);
        assert_eq!(gelu_f32_det(f32::INFINITY).to_bits(), POS_INF_BITS);
        assert_eq!(silu_f32_det(f32::NEG_INFINITY).to_bits(), CANONICAL_ZERO_BITS);
        assert_eq!(silu_f32_det(f32::INFINITY).to_bits(), POS_INF_BITS);
        assert_eq!(silu_f32_det(f32::NAN).to_bits(), CANONICAL_NAN_BITS);
    }

    #[test]
    fn prop_softmax_det_adversarial_inputs_and_shift_invariance() {
        let mut out1 = [0.0f32; 1];
        assert!(!softmax_det(&[], &mut []));
        assert!(!softmax_det(&[1.0, 2.0], &mut out1));
        assert!(!softmax_det(&[f32::NAN], &mut out1));
        assert!(!softmax_det(&[f32::INFINITY], &mut out1));
        assert!(!softmax_det(&[f32::NEG_INFINITY], &mut out1));
        assert!(softmax_det(&[f32::MAX], &mut out1));
        assert_eq!(out1[0], 1.0);

        let mut extreme = [0.0f32; 2];
        assert!(softmax_det(&[3.0e38, -3.0e38], &mut extreme));
        assert_eq!(extreme, [1.0, 0.0]);

        let base = [-1.5f32, 0.25, 2.0, -0.75, 1.25];
        let shifted = [8.5f32, 10.25, 12.0, 9.25, 11.25];
        let mut p0 = [0.0f32; 5];
        let mut p1 = [0.0f32; 5];
        assert!(softmax_det(&base, &mut p0));
        assert!(softmax_det(&shifted, &mut p1));
        for i in 0..5 {
            assert!((p0[i] - p1[i]).abs() < 1e-5);
        }
    }
}
