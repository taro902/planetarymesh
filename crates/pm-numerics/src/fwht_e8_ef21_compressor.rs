use alloc::vec;
use alloc::vec::Vec;

pub const PHILOX_MUL_A: u32 = 0xD251_1F53;
pub const PHILOX_MUL_B: u32 = 0xCD9E_8D57;
pub const PHILOX_WEYL_0: u32 = 0x9E37_79B9;
pub const PHILOX_WEYL_1: u32 = 0xBB67_AE85;

pub const Q824_ONE: i64 = 1 << 24;
pub const Q824_HALF: i64 = 1 << 23;
pub const E8_DIM: usize = 8;

pub const fn philox4x32_10_block(counter: [u32; 4], key_in: [u32; 2]) -> [u32; 4] {
    let mut c = counter;
    let mut k = key_in;
    let mut round = 0usize;
    while round < 10 {
        let p0 = (PHILOX_MUL_A as u64) * (c[0] as u64);
        let p1 = (PHILOX_MUL_B as u64) * (c[2] as u64);
        let hi0 = (p0 >> 32) as u32;
        let lo0 = p0 as u32;
        let hi1 = (p1 >> 32) as u32;
        let lo1 = p1 as u32;
        c = [hi1 ^ c[1] ^ k[0], lo1, hi0 ^ c[3] ^ k[1], lo0];
        k[0] = k[0].wrapping_add(PHILOX_WEYL_0);
        k[1] = k[1].wrapping_add(PHILOX_WEYL_1);
        round += 1;
    }
    c
}

#[inline]
fn sign_bit_from_philox(seed: u64, index: usize) -> i64 {
    let blk_idx = (index / 128) as u32;
    let bit_in_blk = index % 128;
    let word_idx = bit_in_blk / 32;
    let bit_idx = (bit_in_blk % 32) as u32;
    let key = [seed as u32, (seed >> 32) as u32];
    let out = philox4x32_10_block([blk_idx, 0, 0x504D_4538, 0], key);
    if ((out[word_idx] >> bit_idx) & 1) != 0 {
        -1
    } else {
        1
    }
}

pub fn fwht_inplace_q824(buf: &mut [i64]) -> bool {
    let n = buf.len();
    if n == 0 || !n.is_power_of_two() {
        return false;
    }
    let mut step = 1usize;
    while step < n {
        let stride = step << 1;
        let mut base = 0usize;
        while base < n {
            for j in 0..step {
                let u = buf[base + j];
                let v = buf[base + j + step];
                buf[base + j] = u.saturating_add(v);
                buf[base + j + step] = u.saturating_sub(v);
            }
            base += stride;
        }
        step = stride;
    }
    true
}

pub fn randomized_fwht_forward(buf: &mut [i64], seed: u64) -> bool {
    let n = buf.len();
    if n == 0 || !n.is_power_of_two() {
        return false;
    }
    for (idx, val) in buf.iter_mut().enumerate() {
        *val = val.saturating_mul(sign_bit_from_philox(seed, idx));
    }
    fwht_inplace_q824(buf)
}

pub fn randomized_fwht_inverse(buf: &mut [i64], seed: u64) -> bool {
    let n = buf.len();
    if n == 0 || !n.is_power_of_two() {
        return false;
    }
    if !fwht_inplace_q824(buf) {
        return false;
    }
    let log2_n = n.trailing_zeros();
    for (idx, val) in buf.iter_mut().enumerate() {
        let scaled = *val >> log2_n;
        *val = scaled.saturating_mul(sign_bit_from_philox(seed, idx));
    }
    true
}

#[inline]
const fn round_nearest_int_q824(x: i64) -> i128 {
    ((x as i128) + (Q824_HALF as i128)) >> 24
}

pub const fn nearest_d8_q824(v: [i64; E8_DIM]) -> [i64; E8_DIM] {
    let mut rounded = [0i128; E8_DIM];
    let mut sum = 0i128;
    let mut i = 0usize;
    while i < E8_DIM {
        let r = round_nearest_int_q824(v[i]);
        rounded[i] = r;
        sum += r;
        i += 1;
    }
    if (sum & 1) != 0 {
        let mut worst_idx = 0usize;
        let mut worst_err = -1i128;
        let mut j = 0usize;
        while j < E8_DIM {
            let center = rounded[j] << 24;
            let err = ((v[j] as i128) - center).abs();
            if err > worst_err {
                worst_err = err;
                worst_idx = j;
            }
            j += 1;
        }
        if (v[worst_idx] as i128) >= (rounded[worst_idx] << 24) {
            rounded[worst_idx] += 1;
        } else {
            rounded[worst_idx] -= 1;
        }
    }
    let mut out = [0i64; E8_DIM];
    let mut k = 0usize;
    while k < E8_DIM {
        let shifted = rounded[k] << 24;
        out[k] = if shifted > (i64::MAX as i128) {
            i64::MAX
        } else if shifted < (i64::MIN as i128) {
            i64::MIN
        } else {
            shifted as i64
        };
        k += 1;
    }
    out
}

pub const fn nearest_e8_q824(v: [i64; E8_DIM]) -> [i64; E8_DIM] {
    let c0 = nearest_d8_q824(v);
    let mut shifted = [0i64; E8_DIM];
    let mut i = 0usize;
    while i < E8_DIM {
        shifted[i] = v[i].saturating_sub(Q824_HALF);
        i += 1;
    }
    let c1_base = nearest_d8_q824(shifted);
    let mut c1 = [0i64; E8_DIM];
    let mut j = 0usize;
    while j < E8_DIM {
        c1[j] = c1_base[j].saturating_add(Q824_HALF);
        j += 1;
    }
    let mut d0 = 0u128;
    let mut d1 = 0u128;
    let mut k = 0usize;
    while k < E8_DIM {
        let e0 = ((v[k] as i128) - (c0[k] as i128)).unsigned_abs();
        let e1 = ((v[k] as i128) - (c1[k] as i128)).unsigned_abs();
        d0 = d0.saturating_add(e0.saturating_mul(e0));
        d1 = d1.saturating_add(e1.saturating_mul(e1));
        k += 1;
    }
    if d0 <= d1 { c0 } else { c1 }
}

pub const fn is_valid_e8_point_q824(pt: [i64; E8_DIM]) -> bool {
    let mut sum_half = 0i64;
    let p0 = (pt[0] >> 23) & 1;
    let mut i = 0usize;
    while i < E8_DIM {
        if (pt[i] & (Q824_HALF - 1)) != 0 {
            return false;
        }
        let h = pt[i] >> 23;
        if (h & 1) != p0 {
            return false;
        }
        sum_half += h;
        i += 1;
    }
    (sum_half & 3) == 0
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompressedE8Block {
    pub scale_q824: i64,
    pub half_coords: Vec<[i8; E8_DIM]>,
    pub subspace_divisor: usize,
    pub seed: u64,
}

pub fn compress_subspace_fwht_e8(
    input_q824: &[i64],
    subspace_divisor: usize,
    seed: u64,
) -> Option<CompressedE8Block> {
    let n = input_q824.len();
    if n < E8_DIM
        || !n.is_power_of_two()
        || subspace_divisor == 0
        || !subspace_divisor.is_power_of_two()
        || (n / subspace_divisor) < E8_DIM
    {
        return None;
    }
    let mut transformed = input_q824.to_vec();
    if !randomized_fwht_forward(&mut transformed, seed) {
        return None;
    }
    let log2_n = n.trailing_zeros();
    let keep = n / subspace_divisor;
    let mut sub = Vec::with_capacity(keep);
    let mut max_abs = 0i64;
    for idx in 0..keep {
        let v = transformed[idx] >> (log2_n / 2);
        let a = v.abs();
        if a > max_abs {
            max_abs = a;
        }
        sub.push(v);
    }
    let scale = if max_abs == 0 {
        Q824_ONE
    } else {
        let s = max_abs / 2;
        if s == 0 { 1 } else { s }
    };

    let num_groups = keep / E8_DIM;
    let mut half_coords = Vec::with_capacity(num_groups);
    for g in 0..num_groups {
        let mut vec8 = [0i64; E8_DIM];
        for i in 0..E8_DIM {
            let scaled = ((sub[g * E8_DIM + i] as i128) << 24) / (scale as i128);
            vec8[i] = scaled as i64;
        }
        let q8 = nearest_e8_q824(vec8);
        let mut packed = [0i8; E8_DIM];
        for i in 0..E8_DIM {
            let h = q8[i] >> 23;
            packed[i] = if h > 127 {
                127
            } else if h < -127 {
                -127
            } else {
                h as i8
            };
        }
        half_coords.push(packed);
    }

    Some(CompressedE8Block {
        scale_q824: scale,
        half_coords,
        subspace_divisor,
        seed,
    })
}

pub fn decompress_subspace_fwht_e8(block: &CompressedE8Block, full_dim: usize) -> Option<Vec<i64>> {
    if full_dim < E8_DIM
        || !full_dim.is_power_of_two()
        || block.subspace_divisor == 0
        || !block.subspace_divisor.is_power_of_two()
    {
        return None;
    }
    let keep = full_dim / block.subspace_divisor;
    if block.half_coords.len().checked_mul(E8_DIM) != Some(keep) {
        return None;
    }
    let log2_n = full_dim.trailing_zeros();
    let shift = log2_n / 2;
    let mut buf = vec![0i64; full_dim];
    for (g, grp) in block.half_coords.iter().enumerate() {
        for i in 0..E8_DIM {
            let q_val = ((grp[i] as i128) * (block.scale_q824 as i128)) >> 1;
            let q_i64 = i64::try_from(q_val).ok()?;
            buf[g * E8_DIM + i] = q_i64.checked_mul(1i64.checked_shl(shift)?)?;
        }
    }
    if !randomized_fwht_inverse(&mut buf, block.seed) {
        return None;
    }
    Some(buf)
}

#[derive(Clone, Debug)]
pub struct Ef21CompressorState {
    pub memory_g: Vec<i64>,
    pub step_index: u64,
    pub subspace_divisor: usize,
}

impl Ef21CompressorState {
    pub fn new(dim: usize, subspace_divisor: usize) -> Option<Self> {
        if dim < E8_DIM || !dim.is_power_of_two() || subspace_divisor == 0 || !subspace_divisor.is_power_of_two() {
            return None;
        }
        Some(Self {
            memory_g: vec![0i64; dim],
            step_index: 0,
            subspace_divisor,
        })
    }

    pub fn step_compress(&mut self, grad_q824: &[i64]) -> Option<(CompressedE8Block, Vec<i64>)> {
        if grad_q824.len() != self.memory_g.len() {
            return None;
        }
        let mut residual = Vec::with_capacity(grad_q824.len());
        for i in 0..grad_q824.len() {
            residual.push(grad_q824[i].saturating_sub(self.memory_g[i]));
        }
        let seed = self.step_index.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(1);
        let compressed = compress_subspace_fwht_e8(&residual, self.subspace_divisor, seed)?;
        let delta_hat = decompress_subspace_fwht_e8(&compressed, self.memory_g.len())?;
        for i in 0..self.memory_g.len() {
            self.memory_g[i] = self.memory_g[i].saturating_add(delta_hat[i]);
        }
        self.step_index = self.step_index.wrapping_add(1);
        Some((compressed, self.memory_g.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fwht_roundtrip_e8_membership_and_ef21_contraction() {
        let orig: Vec<i64> = (0..64).map(|i| ((i as i64) * 3 - 95) * (Q824_ONE / 16)).collect();
        let mut work = orig.clone();
        assert!(randomized_fwht_forward(&mut work, 12345));
        assert!(randomized_fwht_inverse(&mut work, 12345));
        assert_eq!(work, orig);

        let sample8 = [
            Q824_ONE + Q824_HALF / 2,
            -Q824_HALF,
            Q824_ONE / 3,
            -Q824_ONE / 5,
            2 * Q824_ONE - 1000,
            Q824_HALF + 777,
            -Q824_ONE / 7,
            Q824_ONE / 9,
        ];
        let e8_pt = nearest_e8_q824(sample8);
        assert!(is_valid_e8_point_q824(e8_pt));

        let Some(mut ef) = Ef21CompressorState::new(64, 4) else {
            assert!(core::hint::black_box(false));
            return;
        };
        let mut prev_err = u128::MAX;
        for _ in 0..8 {
            let Some((_blk, est)) = ef.step_compress(&orig) else {
                assert!(core::hint::black_box(false));
                return;
            };
            let mut err = 0u128;
            for i in 0..orig.len() {
                let d = (orig[i] - est[i]).unsigned_abs() as u128;
                err += d * d;
            }
            assert!(err <= prev_err);
            prev_err = err;
        }
    }
}