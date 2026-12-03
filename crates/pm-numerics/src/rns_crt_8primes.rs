use crate::garner_mrc_converter::{
    GarnerError, GarnerOutput, M8_HALF, PRIME_COUNT, PRIMES_8, encode_i64_residues,
    reconstruct_signed,
};

pub const RNS_FMA_TILE_K: usize = 1_024;
pub const RNS_CENTERED_MAX_ABS: i16 = 125;
pub const RNS_MAX_TILE_SUM: u64 = 16_000_000;
pub const RNS_SPLIT_K_MAX: usize = 8_192;
pub const RNS_MAX_MANTISSA_ABS: i32 = 1 << 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RnsError {
    LengthMismatch { a_len: usize, b_len: usize },
    TileExceedsFmaBound { len: usize, max: usize },
    SplitKExceedsCeiling { len: usize, max: usize },
    MantissaExceeds24Bit { index: usize, value: i32 },
    Garner(GarnerError),
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RnsResidues8 {
    pub residues: [u8; PRIME_COUNT],
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CenteredResidues8 {
    pub centered: [i16; PRIME_COUNT],
}

impl RnsResidues8 {
    pub const ZERO: Self = Self {
        residues: [0; PRIME_COUNT],
    };

    #[must_use]
    pub const fn from_i64(value: i64) -> Self {
        Self {
            residues: encode_i64_residues(value),
        }
    }

    #[must_use]
    pub const fn from_i32(value: i32) -> Self {
        Self::from_i64(value as i64)
    }

    #[must_use]
    pub const fn to_centered(self) -> CenteredResidues8 {
        let mut centered = [0i16; PRIME_COUNT];
        let mut i = 0;
        while i < PRIME_COUNT {
            let p = PRIMES_8[i] as i16;
            let half = (p - 1) / 2;
            let r = self.residues[i] as i16;
            centered[i] = if r > half { r - p } else { r };
            i += 1;
        }
        CenteredResidues8 { centered }
    }

    #[must_use]
    pub const fn from_centered(c: CenteredResidues8) -> Self {
        let mut residues = [0u8; PRIME_COUNT];
        let mut i = 0;
        while i < PRIME_COUNT {
            let p = PRIMES_8[i] as i32;
            residues[i] = (c.centered[i] as i32).rem_euclid(p) as u8;
            i += 1;
        }
        Self { residues }
    }

    #[must_use]
    pub const fn add(self, rhs: Self) -> Self {
        let mut out = [0u8; PRIME_COUNT];
        let mut i = 0;
        while i < PRIME_COUNT {
            let sum = (self.residues[i] as u32) + (rhs.residues[i] as u32);
            let p = PRIMES_8[i];
            out[i] = (if sum >= p { sum - p } else { sum }) as u8;
            i += 1;
        }
        Self { residues: out }
    }

    #[must_use]
    pub const fn sub(self, rhs: Self) -> Self {
        let mut out = [0u8; PRIME_COUNT];
        let mut i = 0;
        while i < PRIME_COUNT {
            let a = self.residues[i] as u32;
            let b = rhs.residues[i] as u32;
            let p = PRIMES_8[i];
            out[i] = (if a >= b { a - b } else { a + p - b }) as u8;
            i += 1;
        }
        Self { residues: out }
    }

    #[must_use]
    pub const fn mul(self, rhs: Self) -> Self {
        let mut out = [0u8; PRIME_COUNT];
        let mut i = 0;
        while i < PRIME_COUNT {
            let prod = (self.residues[i] as u32) * (rhs.residues[i] as u32);
            out[i] = (prod % PRIMES_8[i]) as u8;
            i += 1;
        }
        Self { residues: out }
    }

    #[must_use]
    pub const fn reconstruct(self) -> Result<GarnerOutput, GarnerError> {
        reconstruct_signed(self.residues)
    }
}

#[must_use]
pub const fn split_k_pass_count(total_k: usize) -> usize {
    if total_k == 0 {
        return 1;
    }
    total_k.div_ceil(RNS_SPLIT_K_MAX)
}

#[must_use]
pub fn rns_dot_tile_fp32_exact(
    a: &[CenteredResidues8],
    b: &[CenteredResidues8],
) -> Result<RnsResidues8, RnsError> {
    if a.len() != b.len() {
        return Err(RnsError::LengthMismatch {
            a_len: a.len(),
            b_len: b.len(),
        });
    }
    if a.len() > RNS_FMA_TILE_K {
        return Err(RnsError::TileExceedsFmaBound {
            len: a.len(),
            max: RNS_FMA_TILE_K,
        });
    }

    let mut fp32_acc = [0.0f32; PRIME_COUNT];
    let mut k = 0;
    while k < a.len() {
        let mut p_idx = 0;
        while p_idx < PRIME_COUNT {
            let av = a[k].centered[p_idx] as f32;
            let bv = b[k].centered[p_idx] as f32;
            fp32_acc[p_idx] += av * bv;
            p_idx += 1;
        }
        k += 1;
    }

    let mut out = [0u8; PRIME_COUNT];
    let mut p_idx = 0;
    while p_idx < PRIME_COUNT {
        let exact_int = fp32_acc[p_idx] as i32;
        let modulus = PRIMES_8[p_idx] as i32;
        out[p_idx] = exact_int.rem_euclid(modulus) as u8;
        p_idx += 1;
    }
    Ok(RnsResidues8 { residues: out })
}

#[must_use]
pub fn rns_dot_split_k(a: &[i32], b: &[i32]) -> Result<GarnerOutput, RnsError> {
    if a.len() != b.len() {
        return Err(RnsError::LengthMismatch {
            a_len: a.len(),
            b_len: b.len(),
        });
    }
    if a.len() > RNS_SPLIT_K_MAX {
        return Err(RnsError::SplitKExceedsCeiling {
            len: a.len(),
            max: RNS_SPLIT_K_MAX,
        });
    }

    let mut total_res = RnsResidues8::ZERO;
    let mut tile_start = 0;
    while tile_start < a.len() {
        let tile_end = if tile_start + RNS_FMA_TILE_K < a.len() {
            tile_start + RNS_FMA_TILE_K
        } else {
            a.len()
        };
        let mut fp32_acc = [0.0f32; PRIME_COUNT];
        let mut k = tile_start;
        while k < tile_end {
            let av_i = a[k];
            let bv_i = b[k];
            if av_i.saturating_abs() > RNS_MAX_MANTISSA_ABS {
                return Err(RnsError::MantissaExceeds24Bit {
                    index: k,
                    value: av_i,
                });
            }
            if bv_i.saturating_abs() > RNS_MAX_MANTISSA_ABS {
                return Err(RnsError::MantissaExceeds24Bit {
                    index: k,
                    value: bv_i,
                });
            }
            let ca = RnsResidues8::from_i32(av_i).to_centered();
            let cb = RnsResidues8::from_i32(bv_i).to_centered();
            let mut p_idx = 0;
            while p_idx < PRIME_COUNT {
                fp32_acc[p_idx] += (ca.centered[p_idx] as f32) * (cb.centered[p_idx] as f32);
                p_idx += 1;
            }
            k += 1;
        }
        let mut tile_res = [0u8; PRIME_COUNT];
        let mut p_idx = 0;
        while p_idx < PRIME_COUNT {
            let modulus = PRIMES_8[p_idx] as i32;
            tile_res[p_idx] = (fp32_acc[p_idx] as i32).rem_euclid(modulus) as u8;
            p_idx += 1;
        }
        total_res = total_res.add(RnsResidues8 { residues: tile_res });
        tile_start = tile_end;
    }

    match total_res.reconstruct() {
        Ok(out) => Ok(out),
        Err(err) => Err(RnsError::Garner(err)),
    }
}

const _: () = {
    assert!((RNS_FMA_TILE_K as u64) * (RNS_CENTERED_MAX_ABS as u64) * (RNS_CENTERED_MAX_ABS as u64) == RNS_MAX_TILE_SUM);
    assert!(RNS_MAX_TILE_SUM < (1u64 << 24));
    assert!((RNS_SPLIT_K_MAX as u128) * ((RNS_MAX_MANTISSA_ABS as u128) * (RNS_MAX_MANTISSA_ABS as u128)) < (M8_HALF as u128));
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rns_split_k_exact_dot_and_ceiling_enforcement() {
        let mut a = [0i32; 2_048];
        let mut b = [0i32; 2_048];
        let mut ref_sum: i64 = 0;
        let mut i = 0;
        while i < a.len() {
            let av = if i % 2 == 0 { 16_777_215 } else { -12_345_678 };
            let bv = if i % 3 == 0 { -16_777_215 } else { 9_876_543 };
            a[i] = av;
            b[i] = bv;
            ref_sum += (av as i64) * (bv as i64);
            i += 1;
        }
        let Ok(out) = rns_dot_split_k(&a, &b) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(out.signed_value, ref_sum);
        assert_eq!(split_k_pass_count(8_192), 1);
        assert_eq!(split_k_pass_count(8_193), 2);
        assert_eq!(split_k_pass_count(16_384), 2);
    }
}
