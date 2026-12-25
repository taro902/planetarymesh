use alloc::vec;
use alloc::vec::Vec;

pub const Q824_ONE: i64 = 1 << 24;
pub const LOG2_E_Q824: i64 = 24_204_406;
pub const EXP2_REMEZ_DEG5_Q824: [i64; 6] = [
    16_777_214,
    11_629_207,
    4_028_876,
    937_280,
    150_036,
    31_817,
];

const MASK24: u32 = 0x00FF_FFFF;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
#[repr(C)]
pub struct SuperAcc72 {
    pub bins: [u32; 3],
}

impl SuperAcc72 {
    pub const ZERO: Self = Self { bins: [0, 0, 0] };

    #[inline]
    pub const fn from_i64(val: i64) -> Self {
        let u = (val as i128) as u128;
        Self {
            bins: [
                (u as u32) & MASK24,
                ((u >> 24) as u32) & MASK24,
                ((u >> 48) as u32) & MASK24,
            ],
        }
    }

    #[inline]
    pub const fn add(self, rhs: Self) -> Self {
        let s0 = self.bins[0] + rhs.bins[0];
        let b0 = s0 & MASK24;
        let s1 = self.bins[1] + rhs.bins[1] + (s0 >> 24);
        let b1 = s1 & MASK24;
        let s2 = self.bins[2] + rhs.bins[2] + (s1 >> 24);
        let b2 = s2 & MASK24;
        Self { bins: [b0, b1, b2] }
    }

    #[inline]
    pub const fn to_i128(self) -> i128 {
        let u = (self.bins[0] as u128)
            | ((self.bins[1] as u128) << 24)
            | ((self.bins[2] as u128) << 48);
        if (u & (1u128 << 71)) != 0 {
            (u | (!0u128 << 72)) as i128
        } else {
            u as i128
        }
    }
}

#[inline]
pub const fn q824_mul_trunc(a: i64, b: i64) -> i64 {
    let neg = (a < 0) ^ (b < 0);
    let ua = a.unsigned_abs() as u128;
    let ub = b.unsigned_abs() as u128;
    let raw_mag = (ua * ub) >> 24;
    if neg {
        if raw_mag >= (i64::MIN.unsigned_abs() as u128) {
            i64::MIN
        } else {
            -(raw_mag as i64)
        }
    } else if raw_mag >= (i64::MAX as u128) {
        i64::MAX
    } else {
        raw_mag as i64
    }
}

#[inline]
pub const fn eval_exp2_unit_q824(frac_q824: i64) -> i64 {
    let mut acc = EXP2_REMEZ_DEG5_Q824[5];
    let mut idx = 5usize;
    while idx > 0 {
        idx -= 1;
        acc = EXP2_REMEZ_DEG5_Q824[idx] + q824_mul_trunc(acc, frac_q824);
    }
    acc
}

#[inline]
pub const fn ceil_div_2pow24(x: i64) -> i32 {
    let q = if x >= 0 {
        ((x as i128) + (Q824_ONE as i128) - 1) >> 24
    } else {
        -((x.unsigned_abs() >> 24) as i128)
    };
    if q > (i32::MAX as i128) {
        i32::MAX
    } else if q < (i32::MIN as i128) {
        i32::MIN
    } else {
        q as i32
    }
}

#[inline]
pub const fn eval_exp2_nonpositive_q824(u_q824: i64) -> i64 {
    if u_q824 >= 0 {
        return EXP2_REMEZ_DEG5_Q824[0];
    }
    let floor_int = u_q824 >> 24;
    let neg_shift = -floor_int;
    if neg_shift >= 30 {
        return 0;
    }
    let frac = u_q824 - (floor_int << 24);
    let base_val = eval_exp2_unit_q824(frac);
    base_val >> (neg_shift as u32)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttentionBlockPartial {
    pub global_max_exp: i32,
    pub denom: SuperAcc72,
    pub num: Vec<SuperAcc72>,
}

impl AttentionBlockPartial {
    pub fn zero(global_max_exp: i32, head_dim: usize) -> Self {
        Self {
            global_max_exp,
            denom: SuperAcc72::ZERO,
            num: vec![SuperAcc72::ZERO; head_dim],
        }
    }

    pub fn merge_exact(&self, rhs: &Self) -> Option<Self> {
        if self.global_max_exp != rhs.global_max_exp || self.num.len() != rhs.num.len() {
            return None;
        }
        let mut out_num = Vec::with_capacity(self.num.len());
        for i in 0..self.num.len() {
            out_num.push(self.num[i].add(rhs.num[i]));
        }
        Some(Self {
            global_max_exp: self.global_max_exp,
            denom: self.denom.add(rhs.denom),
            num: out_num,
        })
    }

    pub fn finalize_q824(&self) -> Option<Vec<i32>> {
        let den = self.denom.to_i128();
        if den <= 0 {
            return None;
        }
        let mut out = Vec::with_capacity(self.num.len());
        for &acc in self.num.iter() {
            let num_val = acc.to_i128();
            let q = num_val / den;
            let clamped = if q > (i32::MAX as i128) {
                i32::MAX
            } else if q < (i32::MIN as i128) {
                i32::MIN
            } else {
                q as i32
            };
            out.push(clamped);
        }
        Some(out)
    }
}

pub fn compute_block_max_exp(
    query_q824: &[i32],
    keys_q824: &[i32],
    inv_sqrt_d_q824: i64,
    head_dim: usize,
) -> Option<i32> {
    if head_dim == 0 || query_q824.len() != head_dim || !keys_q824.len().is_multiple_of(head_dim) {
        return None;
    }
    let seq_len = keys_q824.len() / head_dim;
    if seq_len == 0 {
        return None;
    }
    let mut max_exp = i32::MIN;
    for t in 0..seq_len {
        let mut dot = SuperAcc72::ZERO;
        let base = t * head_dim;
        for d in 0..head_dim {
            let prod = q824_mul_trunc(query_q824[d] as i64, keys_q824[base + d] as i64);
            dot = dot.add(SuperAcc72::from_i64(prod));
        }
        let score = q824_mul_trunc(dot.to_i128() as i64, inv_sqrt_d_q824);
        let score_log2 = q824_mul_trunc(score, LOG2_E_Q824);
        let e = ceil_div_2pow24(score_log2);
        if e > max_exp {
            max_exp = e;
        }
    }
    Some(max_exp)
}

pub fn accumulate_attention_block(
    query_q824: &[i32],
    keys_q824: &[i32],
    values_q824: &[i32],
    inv_sqrt_d_q824: i64,
    head_dim: usize,
    global_max_exp: i32,
) -> Option<AttentionBlockPartial> {
    if head_dim == 0
        || query_q824.len() != head_dim
        || keys_q824.len() != values_q824.len()
        || !keys_q824.len().is_multiple_of(head_dim)
    {
        return None;
    }
    let seq_len = keys_q824.len() / head_dim;
    let mut partial = AttentionBlockPartial::zero(global_max_exp, head_dim);
    let max_log2_q824 = (global_max_exp as i64) << 24;

    for t in 0..seq_len {
        let mut dot = SuperAcc72::ZERO;
        let base = t * head_dim;
        for d in 0..head_dim {
            let prod = q824_mul_trunc(query_q824[d] as i64, keys_q824[base + d] as i64);
            dot = dot.add(SuperAcc72::from_i64(prod));
        }
        let score = q824_mul_trunc(dot.to_i128() as i64, inv_sqrt_d_q824);
        let score_log2 = q824_mul_trunc(score, LOG2_E_Q824);
        let u = score_log2.saturating_sub(max_log2_q824);
        let w = eval_exp2_nonpositive_q824(u);
        partial.denom = partial.denom.add(SuperAcc72::from_i64(w));
        for d in 0..head_dim {
            let wv = (w as i128) * (values_q824[base + d] as i128);
            partial.num[d] = partial.num[d].add(SuperAcc72::from_i64(wv as i64));
        }
    }
    Some(partial)
}

pub fn deterministic_flash_attention_row(
    query_q824: &[i32],
    keys_q824: &[i32],
    values_q824: &[i32],
    inv_sqrt_d_q824: i64,
    head_dim: usize,
    block_tokens: usize,
) -> Option<Vec<i32>> {
    if block_tokens == 0 || head_dim == 0 || keys_q824.len() != values_q824.len() {
        return None;
    }
    if !keys_q824.len().is_multiple_of(head_dim) {
        return None;
    }
    let seq_len = keys_q824.len() / head_dim;
    if seq_len == 0 {
        return None;
    }
    let mut global_max = i32::MIN;
    let mut start = 0usize;
    while start < seq_len {
        let end = if start + block_tokens < seq_len {
            start + block_tokens
        } else {
            seq_len
        };
        let b_max = compute_block_max_exp(
            query_q824,
            &keys_q824[start * head_dim..end * head_dim],
            inv_sqrt_d_q824,
            head_dim,
        )?;
        if b_max > global_max {
            global_max = b_max;
        }
        start = end;
    }

    let mut total = AttentionBlockPartial::zero(global_max, head_dim);
    start = 0;
    while start < seq_len {
        let end = if start + block_tokens < seq_len {
            start + block_tokens
        } else {
            seq_len
        };
        let partial = accumulate_attention_block(
            query_q824,
            &keys_q824[start * head_dim..end * head_dim],
            &values_q824[start * head_dim..end * head_dim],
            inv_sqrt_d_q824,
            head_dim,
            global_max,
        )?;
        total = total.merge_exact(&partial)?;
        start = end;
    }
    total.finalize_q824()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flash_attention_bit_identical_under_all_block_permutations() {
        let head_dim = 4usize;
        let seq_len = 16usize;
        let inv_sqrt_d = Q824_ONE / 2;
        let q = [Q824_ONE as i32 / 2, -(Q824_ONE as i32 / 4), Q824_ONE as i32 / 8, Q824_ONE as i32 / 3];
        let mut keys = Vec::with_capacity(seq_len * head_dim);
        let mut vals = Vec::with_capacity(seq_len * head_dim);
        for t in 0..seq_len {
            for d in 0..head_dim {
                let kv = (((t * 7 + d * 13) % 19) as i32 - 9) * (Q824_ONE as i32 / 8);
                let vv = (((t * 11 + d * 5) % 17) as i32 - 8) * (Q824_ONE as i32 / 4);
                keys.push(kv);
                vals.push(vv);
            }
        }

        let Some(ref_out) = deterministic_flash_attention_row(&q, &keys, &vals, inv_sqrt_d, head_dim, 4) else {
            assert!(core::hint::black_box(false));
            return;
        };
        let Some(single_blk) = deterministic_flash_attention_row(&q, &keys, &vals, inv_sqrt_d, head_dim, 16) else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert_eq!(ref_out, single_blk);

        let Some(g_max) = compute_block_max_exp(&q, &keys, inv_sqrt_d, head_dim) else {
            assert!(core::hint::black_box(false));
            return;
        };
        let mut partials = Vec::new();
        for blk in 0..4 {
            let lo = blk * 4 * head_dim;
            let hi = (blk + 1) * 4 * head_dim;
            let Some(p) = accumulate_attention_block(&q, &keys[lo..hi], &vals[lo..hi], inv_sqrt_d, head_dim, g_max) else {
                assert!(core::hint::black_box(false));
                return;
            };
            partials.push(p);
        }

        let perm = [2usize, 0, 3, 1];
        let mut merged = AttentionBlockPartial::zero(g_max, head_dim);
        for &idx in perm.iter() {
            let Some(next) = merged.merge_exact(&partials[idx]) else {
                assert!(core::hint::black_box(false));
                return;
            };
            merged = next;
        }
        assert_eq!(merged.finalize_q824(), Some(ref_out));
    }

    #[test]
    fn prop_ceil_div_2pow24_extremes_and_attention_edges() {
        assert_eq!(ceil_div_2pow24(0), 0);
        assert_eq!(ceil_div_2pow24(1), 1);
        assert_eq!(ceil_div_2pow24(-1), 0);
        assert_eq!(ceil_div_2pow24(Q824_ONE), 1);
        assert_eq!(ceil_div_2pow24(Q824_ONE + 1), 2);
        assert_eq!(ceil_div_2pow24(-Q824_ONE), -1);
        assert_eq!(ceil_div_2pow24(-Q824_ONE - 1), -1);
        assert_eq!(ceil_div_2pow24(i64::MIN), i32::MIN);
        assert_eq!(ceil_div_2pow24(i64::MAX), i32::MAX);
        let q = [Q824_ONE as i32, 0];
        let k = [Q824_ONE as i32, 0, -(Q824_ONE as i32), 0];
        let v = [Q824_ONE as i32, -Q824_ONE as i32, 0, Q824_ONE as i32];
        assert!(deterministic_flash_attention_row(&q, &k, &v, Q824_ONE, 2, 1).is_some());
        assert_eq!(deterministic_flash_attention_row(&q, &k, &v, Q824_ONE, 0, 1), None);
        assert_eq!(deterministic_flash_attention_row(&q, &k, &v, Q824_ONE, 2, 0), None);
        assert_eq!(q824_mul_trunc(-(1i64 << 62), 1i64 << 25), i64::MIN);
        assert_eq!(q824_mul_trunc(1i64 << 62, 1i64 << 25), i64::MAX);
        assert_eq!(q824_mul_trunc(i64::MIN, i64::MIN), i64::MAX);
    }
}