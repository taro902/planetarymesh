use pm_numerics::ftz_canonical_f32;
use pm_overlay_p2p::vivaldi_r4_height_coords::det_sqrt_f32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MaskError {
    NotPowerOfTwoLength(usize),
    EmptyInput,
}

#[must_use]
const fn sign_bit(seed: u64, idx: usize) -> f32 {
    let mut z = seed ^ ((idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z ^= z >> 31;
    if (z & 1) == 0 { 1.0 } else { -1.0 }
}

fn fwht_in_place(buf: &mut [f32]) {
    let n = buf.len();
    let mut h = 1usize;
    while h < n {
        let mut i = 0usize;
        while i < n {
            let mut j = i;
            while j < i + h {
                let x = buf[j];
                let y = buf[j + h];
                buf[j] = ftz_canonical_f32(x + y);
                buf[j + h] = ftz_canonical_f32(x - y);
                j += 1;
            }
            i += h * 2;
        }
        h *= 2;
    }
}

#[must_use]
pub fn apply_signed_hadamard_mask(buf: &mut [f32], mask_seed: u64) -> Result<(), MaskError> {
    let n = buf.len();
    if n == 0 {
        return Err(MaskError::EmptyInput);
    }
    if !n.is_power_of_two() {
        return Err(MaskError::NotPowerOfTwoLength(n));
    }

    let mut i = 0;
    while i < n {
        buf[i] = ftz_canonical_f32(buf[i] * sign_bit(mask_seed, i));
        i += 1;
    }
    fwht_in_place(buf);

    let inv_sqrt_n = 1.0 / det_sqrt_f32(n as f32);
    let mut k = 0;
    while k < n {
        buf[k] = ftz_canonical_f32(buf[k] * inv_sqrt_n);
        k += 1;
    }
    Ok(())
}

#[must_use]
pub fn apply_signed_hadamard_unmask(buf: &mut [f32], mask_seed: u64) -> Result<(), MaskError> {
    let n = buf.len();
    if n == 0 {
        return Err(MaskError::EmptyInput);
    }
    if !n.is_power_of_two() {
        return Err(MaskError::NotPowerOfTwoLength(n));
    }

    fwht_in_place(buf);
    let inv_sqrt_n = 1.0 / det_sqrt_f32(n as f32);
    let mut i = 0;
    while i < n {
        buf[i] = ftz_canonical_f32(buf[i] * inv_sqrt_n * sign_bit(mask_seed, i));
        i += 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orthogonal_hadamard_mask_preserves_inner_product_and_inverts_cleanly() {
        let orig_x = [1.5f32, -2.0, 0.5, 3.0, -1.0, 2.5, 0.25, -0.75];
        let orig_y = [-0.5f32, 1.0, 2.0, -1.5, 3.0, 0.5, -2.0, 1.25];
        let mut x = orig_x;
        let mut y = orig_y;

        assert_eq!(apply_signed_hadamard_mask(&mut x, 0xCAFE_BABE), Ok(()));
        assert_eq!(apply_signed_hadamard_mask(&mut y, 0xCAFE_BABE), Ok(()));

        let mut dot_orig = 0.0f32;
        let mut dot_mask = 0.0f32;
        for i in 0..8 {
            dot_orig += orig_x[i] * orig_y[i];
            dot_mask += x[i] * y[i];
        }
        assert!((dot_orig - dot_mask).abs() < 1e-4);

        assert_eq!(apply_signed_hadamard_unmask(&mut x, 0xCAFE_BABE), Ok(()));
        for i in 0..8 {
            assert!((x[i] - orig_x[i]).abs() < 1e-4);
        }
    }
}