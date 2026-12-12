use alloc::vec::Vec;

use crate::{
    BROWSER_VRAM_BUDGET_BYTES, GIB_BYTES, MODEL_70B_BROWSERS_512MIB, MODEL_70B_FP16_BYTES,
    MODEL_70B_TERNARY_BYTES, MODEL_70B_WEIGHTS, TRIT5_STATES, TRITS_PER_BYTE, TernaryKvError,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(i8)]
pub enum Trit {
    Neg = -1,
    Zero = 0,
    Pos = 1,
}

impl Trit {
    #[inline]
    pub const fn to_i8(self) -> i8 {
        match self {
            Self::Neg => -1,
            Self::Zero => 0,
            Self::Pos => 1,
        }
    }

    #[inline]
    pub const fn to_digit(self) -> u8 {
        match self {
            Self::Neg => 0,
            Self::Zero => 1,
            Self::Pos => 2,
        }
    }

    #[inline]
    pub const fn from_i8(v: i8) -> Result<Self, TernaryKvError> {
        match v {
            -1 => Ok(Self::Neg),
            0 => Ok(Self::Zero),
            1 => Ok(Self::Pos),
            _ => Err(TernaryKvError::InvalidTritValue),
        }
    }

    #[inline]
    pub const fn from_digit(d: u8) -> Result<Self, TernaryKvError> {
        match d {
            0 => Ok(Self::Neg),
            1 => Ok(Self::Zero),
            2 => Ok(Self::Pos),
            _ => Err(TernaryKvError::NonCanonicalTritByte),
        }
    }
}

#[inline]
pub const fn encode_5trits(trits: [Trit; TRITS_PER_BYTE]) -> u8 {
    let d0 = trits[0].to_digit();
    let d1 = trits[1].to_digit();
    let d2 = trits[2].to_digit();
    let d3 = trits[3].to_digit();
    let d4 = trits[4].to_digit();
    d0 + 3 * (d1 + 3 * (d2 + 3 * (d3 + 3 * d4)))
}

#[inline]
pub const fn decode_5trits(byte: u8) -> Result<[Trit; TRITS_PER_BYTE], TernaryKvError> {
    if (byte as usize) >= TRIT5_STATES {
        return Err(TernaryKvError::NonCanonicalTritByte);
    }
    let q0 = byte;
    let d0 = q0 % 3;
    let q1 = q0 / 3;
    let d1 = q1 % 3;
    let q2 = q1 / 3;
    let d2 = q2 % 3;
    let q3 = q2 / 3;
    let d3 = q3 % 3;
    let d4 = q3 / 3;

    let t0 = match Trit::from_digit(d0) {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let t1 = match Trit::from_digit(d1) {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let t2 = match Trit::from_digit(d2) {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let t3 = match Trit::from_digit(d3) {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let t4 = match Trit::from_digit(d4) {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    Ok([t0, t1, t2, t3, t4])
}

pub fn pack_trit_slice(trits: &[Trit]) -> Vec<u8> {
    let num_bytes = trits.len().div_ceil(TRITS_PER_BYTE);
    let mut out = Vec::with_capacity(num_bytes);
    let mut offset = 0usize;
    while offset < trits.len() {
        let mut group = [Trit::Zero; TRITS_PER_BYTE];
        let mut k = 0usize;
        while k < TRITS_PER_BYTE && offset + k < trits.len() {
            group[k] = trits[offset + k];
            k += 1;
        }
        out.push(encode_5trits(group));
        offset += TRITS_PER_BYTE;
    }
    out
}

pub fn unpack_trit_slice(
    packed: &[u8],
    expected_weights: usize,
) -> Result<Vec<Trit>, TernaryKvError> {
    let required_bytes = expected_weights.div_ceil(TRITS_PER_BYTE);
    if packed.len() != required_bytes {
        return Err(TernaryKvError::InvalidDimension);
    }
    let mut out = Vec::with_capacity(expected_weights);
    let mut i = 0usize;
    while i < packed.len() {
        let group = decode_5trits(packed[i])?;
        let mut k = 0usize;
        while k < TRITS_PER_BYTE && out.len() < expected_weights {
            out.push(group[k]);
            k += 1;
        }
        i += 1;
    }
    Ok(out)
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ModelVramFootprint {
    pub weight_count: u64,
    pub fp16_bytes: u64,
    pub ternary_bytes: u64,
    pub fp16_gib_x100: u64,
    pub ternary_gib_x100: u64,
    pub reduction_x100: u64,
    pub browsers_at_512mib: u64,
    pub bits_per_weight_x100: u32,
}

impl ModelVramFootprint {
    pub const fn compute_70b() -> Self {
        let fp16_bytes = MODEL_70B_FP16_BYTES;
        let ternary_bytes = MODEL_70B_TERNARY_BYTES;
        let fp16_gib_x100 = (fp16_bytes * 100 + GIB_BYTES / 2) / GIB_BYTES;
        let ternary_gib_x100 = (ternary_bytes * 100 + GIB_BYTES / 2) / GIB_BYTES;
        let reduction_x100 = (fp16_bytes * 100) / ternary_bytes;
        let browsers_at_512mib = ternary_bytes.div_ceil(BROWSER_VRAM_BUDGET_BYTES);
        Self {
            weight_count: MODEL_70B_WEIGHTS,
            fp16_bytes,
            ternary_bytes,
            fp16_gib_x100,
            ternary_gib_x100,
            reduction_x100,
            browsers_at_512mib,
            bits_per_weight_x100: 160,
        }
    }

    pub const fn matches_locked_70b_target(&self) -> bool {
        self.fp16_gib_x100 == 13_039
            && self.ternary_gib_x100 == 1_304
            && self.reduction_x100 == 1_000
            && self.browsers_at_512mib == MODEL_70B_BROWSERS_512MIB
            && self.bits_per_weight_x100 == 160
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ensure(cond: bool) -> Result<(), TernaryKvError> {
        if cond {
            Ok(())
        } else {
            Err(TernaryKvError::VerificationFailed)
        }
    }

    #[test]
    fn test_5trit_bijection_exhaustive_and_reject_ge_243() -> Result<(), TernaryKvError> {
        let all = [Trit::Neg, Trit::Zero, Trit::Pos];
        let mut seen = [false; TRIT5_STATES];
        let mut i0 = 0usize;
        while i0 < 3 {
            let mut i1 = 0usize;
            while i1 < 3 {
                let mut i2 = 0usize;
                while i2 < 3 {
                    let mut i3 = 0usize;
                    while i3 < 3 {
                        let mut i4 = 0usize;
                        while i4 < 3 {
                            let trits = [all[i0], all[i1], all[i2], all[i3], all[i4]];
                            let enc = encode_5trits(trits);
                            ensure((enc as usize) < TRIT5_STATES)?;
                            ensure(!seen[enc as usize])?;
                            seen[enc as usize] = true;
                            let dec = decode_5trits(enc)?;
                            ensure(dec == trits)?;
                            i4 += 1;
                        }
                        i3 += 1;
                    }
                    i2 += 1;
                }
                i1 += 1;
            }
            i0 += 1;
        }
        let mut b = 0usize;
        while b < TRIT5_STATES {
            ensure(seen[b])?;
            b += 1;
        }
        let mut bad = 243u16;
        while bad <= 255 {
            ensure(decode_5trits(bad as u8) == Err(TernaryKvError::NonCanonicalTritByte))?;
            bad += 1;
        }
        Ok(())
    }

    #[test]
    fn test_70b_vram_reduction_and_slice_roundtrip() -> Result<(), TernaryKvError> {
        let fp = ModelVramFootprint::compute_70b();
        ensure(fp.matches_locked_70b_target())?;

        let mut weights = Vec::with_capacity(23);
        let mut i = 0usize;
        while i < 23 {
            let t = Trit::from_digit((i % 3) as u8)?;
            weights.push(t);
            i += 1;
        }
        let packed = pack_trit_slice(&weights);
        ensure(packed.len() == 5)?;
        let unpacked = unpack_trit_slice(&packed, 23)?;
        ensure(unpacked == weights)
    }
}