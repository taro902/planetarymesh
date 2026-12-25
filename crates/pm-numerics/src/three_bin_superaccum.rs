use crate::subnormal_ftz_nan::{
    CANONICAL_NAN_BITS, CANONICAL_ZERO_BITS, F32_EXP_BIAS, F32_FRAC_MASK, F32_MANTISSA_BITS,
    F32_SIGN_MASK, NEG_INF_BITS, POS_INF_BITS, dyadic_u128_to_f32, ftz_canonical_bits,
};

pub const SUPERACCUM_BIN_RADIX_BITS: u32 = 24;
pub const SUPERACCUM_PRECISION_BITS: u32 = 72;
const BIN_RADIX: i64 = 1i64 << SUPERACCUM_BIN_RADIX_BITS;
const BIN_MASK: i64 = BIN_RADIX - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SuperAccum3Bin {
    pub anchor_exp: i32,
    pub bins: [i64; 3],
    pub initialized: bool,
    pub has_nan: bool,
    pub has_pos_inf: bool,
    pub has_neg_inf: bool,
}

impl SuperAccum3Bin {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            anchor_exp: 0,
            bins: [0; 3],
            initialized: false,
            has_nan: false,
            has_pos_inf: false,
            has_neg_inf: false,
        }
    }

    #[must_use]
    pub const fn with_anchor(anchor_exp: i32) -> Self {
        Self {
            anchor_exp,
            bins: [0; 3],
            initialized: true,
            has_nan: false,
            has_pos_inf: false,
            has_neg_inf: false,
        }
    }

    #[must_use]
    pub const fn to_scaled_i128(&self) -> i128 {
        ((self.bins[0] as i128) << 48)
            + ((self.bins[1] as i128) << 24)
            + (self.bins[2] as i128)
    }

    pub const fn normalize(&mut self) {
        let c1 = self.bins[2].div_euclid(BIN_RADIX);
        self.bins[2] -= c1 * BIN_RADIX;
        self.bins[1] += c1;
        let c0 = self.bins[1].div_euclid(BIN_RADIX);
        self.bins[1] -= c0 * BIN_RADIX;
        self.bins[0] += c0;
    }

    const fn reanchor_upward(&mut self, new_anchor: i32) {
        if !self.initialized {
            self.anchor_exp = new_anchor;
            self.initialized = true;
            return;
        }
        if new_anchor <= self.anchor_exp {
            return;
        }
        let delta_i64 = (new_anchor as i64) - (self.anchor_exp as i64);
        if delta_i64 >= 120 {
            self.bins = [0; 3];
        } else {
            let delta = delta_i64 as u32;
            let total = self.to_scaled_i128();
            let shifted = if total >= 0 {
                total >> delta
            } else {
                -((-total) >> delta)
            };
            let b2 = shifted.rem_euclid(BIN_RADIX as i128) as i64;
            let q1 = (shifted - (b2 as i128)) >> 24;
            let b1 = q1.rem_euclid(BIN_RADIX as i128) as i64;
            let b0 = ((q1 - (b1 as i128)) >> 24) as i64;
            self.bins = [b0, b1, b2];
        }
        self.anchor_exp = new_anchor;
    }

    pub const fn add_f32(&mut self, value: f32) {
        let bits = ftz_canonical_bits(value.to_bits());
        let exp_bits = (bits >> F32_MANTISSA_BITS) & 0xFF;
        let frac = bits & F32_FRAC_MASK;
        let neg = (bits & F32_SIGN_MASK) != 0;

        if exp_bits == 0xFF {
            if frac != 0 {
                self.has_nan = true;
            } else if neg {
                self.has_neg_inf = true;
            } else {
                self.has_pos_inf = true;
            }
            return;
        }
        if exp_bits == 0 {
            return;
        }

        let e_x = (exp_bits as i32) - F32_EXP_BIAS;
        if !self.initialized || e_x > self.anchor_exp {
            self.reanchor_upward(e_x);
        }

        let mag = ((1u32 << F32_MANTISSA_BITS) | frac) as i64;
        let signed_m = if neg { -mag } else { mag };
        let shift = (e_x as i64) - (self.anchor_exp as i64) + 48;

        if shift >= 48 {
            let lshift = (shift - 48) as u32;
            self.bins[0] += signed_m << lshift;
        } else if shift >= 24 {
            let lshift = (shift - 24) as u32;
            let v = signed_m << lshift;
            let hi = v >> 24;
            let lo = v - (hi << 24);
            self.bins[0] += hi;
            self.bins[1] += lo;
        } else if shift >= 0 {
            let v = signed_m << (shift as u32);
            let hi = v >> 24;
            let lo = v - (hi << 24);
            self.bins[1] += hi;
            self.bins[2] += lo;
        } else if shift > -24 {
            let rshift = (-shift) as u32;
            let trunc_val = if signed_m >= 0 {
                signed_m >> rshift
            } else {
                -((-signed_m) >> rshift)
            };
            self.bins[2] += trunc_val;
        }
    }

    pub const fn add_dyadic_i64(&mut self, signed_val: i64, exp2: i32) {
        if signed_val == 0 {
            return;
        }
        let mag = signed_val.unsigned_abs();
        let bit_len = 64u32 - mag.leading_zeros();
        let msb_exp_i64 = (exp2 as i64) + (bit_len as i64) - 1;
        let msb_exp = if msb_exp_i64 > (i32::MAX as i64) {
            i32::MAX
        } else if msb_exp_i64 < (i32::MIN as i64) {
            i32::MIN
        } else {
            msb_exp_i64 as i32
        };
        if !self.initialized || msb_exp > self.anchor_exp {
            self.reanchor_upward(msb_exp);
        }
        let shift = (exp2 as i64) - ((self.anchor_exp as i64) - 71);
        let scaled: i128 = if shift >= 0 {
            if shift >= 72 || shift + (bit_len as i64) > 111 {
                return;
            }
            (signed_val as i128) << (shift as u32)
        } else {
            let rshift = (-shift) as u64;
            if rshift >= 64 {
                return;
            }
            if signed_val >= 0 {
                (signed_val >> (rshift as u32)) as i128
            } else {
                -((signed_val.unsigned_abs() >> (rshift as u32)) as i128)
            }
        };
        let lo24 = (scaled & (BIN_MASK as i128)) as i64;
        let q1 = (scaled - (lo24 as i128)) >> 24;
        let mid24 = (q1 & (BIN_MASK as i128)) as i64;
        let hi = ((q1 - (mid24 as i128)) >> 24) as i64;
        self.bins[2] += lo24;
        self.bins[1] += mid24;
        self.bins[0] += hi;
    }

    #[must_use]
    pub const fn merge(mut a: Self, mut b: Self) -> Self {
        let has_nan = a.has_nan || b.has_nan;
        let has_pos_inf = a.has_pos_inf || b.has_pos_inf;
        let has_neg_inf = a.has_neg_inf || b.has_neg_inf;

        if !a.initialized {
            b.has_nan = has_nan;
            b.has_pos_inf = has_pos_inf;
            b.has_neg_inf = has_neg_inf;
            return b;
        }
        if !b.initialized {
            a.has_nan = has_nan;
            a.has_pos_inf = has_pos_inf;
            a.has_neg_inf = has_neg_inf;
            return a;
        }

        if a.anchor_exp < b.anchor_exp {
            a.reanchor_upward(b.anchor_exp);
        } else if b.anchor_exp < a.anchor_exp {
            b.reanchor_upward(a.anchor_exp);
        }

        let mut merged = Self {
            anchor_exp: a.anchor_exp,
            bins: [
                a.bins[0] + b.bins[0],
                a.bins[1] + b.bins[1],
                a.bins[2] + b.bins[2],
            ],
            initialized: true,
            has_nan,
            has_pos_inf,
            has_neg_inf,
        };
        merged.normalize();
        merged
    }

    #[must_use]
    pub const fn to_f32(&self) -> f32 {
        if self.has_nan || (self.has_pos_inf && self.has_neg_inf) {
            return f32::from_bits(CANONICAL_NAN_BITS);
        }
        if self.has_pos_inf {
            return f32::from_bits(POS_INF_BITS);
        }
        if self.has_neg_inf {
            return f32::from_bits(NEG_INF_BITS);
        }
        if !self.initialized {
            return f32::from_bits(CANONICAL_ZERO_BITS);
        }

        let total = self.to_scaled_i128();
        if total == 0 {
            return f32::from_bits(CANONICAL_ZERO_BITS);
        }
        let neg = total < 0;
        let mag = total.unsigned_abs();
        dyadic_u128_to_f32(neg, mag, self.anchor_exp.saturating_sub(71))
    }
}

impl Default for SuperAccum3Bin {
    fn default() -> Self {
        Self::new()
    }
}

#[must_use]
pub fn deterministic_sum_f32(values: &[f32]) -> f32 {
    let mut max_exp: Option<i32> = None;
    let mut has_nan = false;
    let mut has_pos_inf = false;
    let mut has_neg_inf = false;

    let mut i = 0;
    while i < values.len() {
        let bits = ftz_canonical_bits(values[i].to_bits());
        let exp_bits = (bits >> F32_MANTISSA_BITS) & 0xFF;
        let frac = bits & F32_FRAC_MASK;
        let neg = (bits & F32_SIGN_MASK) != 0;
        if exp_bits == 0xFF {
            if frac != 0 {
                has_nan = true;
            } else if neg {
                has_neg_inf = true;
            } else {
                has_pos_inf = true;
            }
        } else if exp_bits != 0 {
            let e = (exp_bits as i32) - F32_EXP_BIAS;
            match max_exp {
                Some(cur) if e <= cur => {}
                _ => max_exp = Some(e),
            }
        }
        i += 1;
    }

    if has_nan || (has_pos_inf && has_neg_inf) {
        return f32::from_bits(CANONICAL_NAN_BITS);
    }
    if has_pos_inf {
        return f32::from_bits(POS_INF_BITS);
    }
    if has_neg_inf {
        return f32::from_bits(NEG_INF_BITS);
    }

    let Some(anchor) = max_exp else {
        return f32::from_bits(CANONICAL_ZERO_BITS);
    };

    let mut acc = SuperAccum3Bin::with_anchor(anchor);
    let mut k = 0;
    while k < values.len() {
        acc.add_f32(values[k]);
        k += 1;
    }
    acc.normalize();
    acc.to_f32()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_catastrophic_cancellation_and_order_permutation() {
        let tiny = f32::from_bits(((127 - 20) as u32) << 23);
        let fwd = [1.0e7f32, 0.125, -1.0e7, tiny, 3.5, -0.125];
        let rev = [-0.125f32, 3.5, tiny, -1.0e7, 0.125, 1.0e7];
        let expected = 3.5f32 + tiny;
        assert_eq!(deterministic_sum_f32(&fwd), expected);
        assert_eq!(deterministic_sum_f32(&rev), expected);
        assert_eq!(deterministic_sum_f32(&fwd).to_bits(), deterministic_sum_f32(&rev).to_bits());

        let mut left = SuperAccum3Bin::with_anchor(24);
        let mut right = SuperAccum3Bin::with_anchor(24);
        left.add_f32(fwd[0]);
        left.add_f32(fwd[1]);
        left.add_f32(fwd[2]);
        right.add_f32(fwd[3]);
        right.add_f32(fwd[4]);
        right.add_f32(fwd[5]);
        assert_eq!(SuperAccum3Bin::merge(left, right).to_f32().to_bits(), expected.to_bits());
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
    fn prop_superaccum_permutation_invariance_100_shuffles() {
        let base = [
            1.0e12f32, -1.0e12, 1.0e6, 0.25, -1.0e6, -0.125, 42.5, -17.75,
            0.0625, 1.0 / 1024.0, -0.0625, 128.0, -128.0, 3.0, -0.5, 0.000_976_562_5,
        ];
        let reference = deterministic_sum_f32(&base).to_bits();
        let mut buf = base;
        let mut rng = 0xA5A5_5A5A_1234_9876u64;
        for _ in 0..100 {
            let mut i = buf.len();
            while i > 1 {
                i -= 1;
                let j = (xorshift64(&mut rng) as usize) % (i + 1);
                buf.swap(i, j);
            }
            assert_eq!(deterministic_sum_f32(&buf).to_bits(), reference);
        }
    }

    #[test]
    fn prop_superaccum_special_values_and_dyadic_extremes() {
        assert_eq!(deterministic_sum_f32(&[]).to_bits(), CANONICAL_ZERO_BITS);
        assert_eq!(
            deterministic_sum_f32(&[f32::from_bits(0x0000_0001), f32::from_bits(0x8000_0000)]).to_bits(),
            CANONICAL_ZERO_BITS
        );
        assert_eq!(
            deterministic_sum_f32(&[1.0, f32::INFINITY, -2.0]).to_bits(),
            POS_INF_BITS
        );
        assert_eq!(
            deterministic_sum_f32(&[1.0, f32::NEG_INFINITY, 2.0]).to_bits(),
            NEG_INF_BITS
        );
        assert_eq!(
            deterministic_sum_f32(&[f32::INFINITY, f32::NEG_INFINITY]).to_bits(),
            CANONICAL_NAN_BITS
        );
        assert_eq!(
            deterministic_sum_f32(&[1.0, f32::from_bits(0x7F80_0001)]).to_bits(),
            CANONICAL_NAN_BITS
        );

        let mut acc = SuperAccum3Bin::new();
        acc.add_dyadic_i64(i64::MIN, i32::MAX);
        acc.add_dyadic_i64(i64::MAX, i32::MAX);
        acc.add_dyadic_i64(1, -126);
        assert!(acc.to_f32().is_finite() || acc.to_f32().is_infinite());

        let mut empty = SuperAccum3Bin::new();
        empty.add_f32(f32::INFINITY);
        let mut neg = SuperAccum3Bin::new();
        neg.add_f32(f32::NEG_INFINITY);
        assert_eq!(SuperAccum3Bin::merge(empty, neg).to_f32().to_bits(), CANONICAL_NAN_BITS);
    }
}
