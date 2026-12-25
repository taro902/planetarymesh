use alloc::vec;
use alloc::vec::Vec;

use crate::ternary_5trit_codec::{Trit, unpack_trit_slice};
use crate::{LUT4_ENTRIES, LUT4_GROUP_SIZE, TernaryKvError};

#[inline]
pub const fn encode_4trit_lut_index(w: [Trit; LUT4_GROUP_SIZE]) -> u8 {
    let d0 = w[0].to_digit();
    let d1 = w[1].to_digit();
    let d2 = w[2].to_digit();
    let d3 = w[3].to_digit();
    d0 + 3 * (d1 + 3 * (d2 + 3 * d3))
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TmacLut4 {
    pub entries: [i32; LUT4_ENTRIES],
}

impl TmacLut4 {
    pub const fn build_add_sub_only(act: [i32; LUT4_GROUP_SIZE]) -> Self {
        let a0 = act[0];
        let a1 = act[1];
        let a2 = act[2];
        let a3 = act[3];

        let t1 = [a0.wrapping_neg(), 0, a0];

        let mut t2 = [0i32; 9];
        let mut i = 0usize;
        while i < 3 {
            t2[i] = t1[i].wrapping_sub(a1);
            t2[3 + i] = t1[i];
            t2[6 + i] = t1[i].wrapping_add(a1);
            i += 1;
        }

        let mut t3 = [0i32; 27];
        let mut j = 0usize;
        while j < 9 {
            t3[j] = t2[j].wrapping_sub(a2);
            t3[9 + j] = t2[j];
            t3[18 + j] = t2[j].wrapping_add(a2);
            j += 1;
        }

        let mut entries = [0i32; LUT4_ENTRIES];
        let mut k = 0usize;
        while k < 27 {
            entries[k] = t3[k].wrapping_sub(a3);
            entries[27 + k] = t3[k];
            entries[54 + k] = t3[k].wrapping_add(a3);
            k += 1;
        }

        Self { entries }
    }

    #[inline]
    pub const fn lookup(&self, lut_idx: u8) -> Result<i32, TernaryKvError> {
        if (lut_idx as usize) >= LUT4_ENTRIES {
            return Err(TernaryKvError::InvalidLutIndex);
        }
        Ok(self.entries[lut_idx as usize])
    }
}

pub fn build_activation_luts(activations: &[i32]) -> Result<Vec<TmacLut4>, TernaryKvError> {
    if activations.is_empty() || !activations.len().is_multiple_of(LUT4_GROUP_SIZE) {
        return Err(TernaryKvError::InvalidDimension);
    }
    let groups = activations.len() / LUT4_GROUP_SIZE;
    let mut out = Vec::with_capacity(groups);
    let mut g = 0usize;
    while g < groups {
        let base = g * LUT4_GROUP_SIZE;
        let act = [
            activations[base],
            activations[base + 1],
            activations[base + 2],
            activations[base + 3],
        ];
        out.push(TmacLut4::build_add_sub_only(act));
        g += 1;
    }
    Ok(out)
}

pub fn trits_to_lut4_indices(trits: &[Trit]) -> Result<Vec<u8>, TernaryKvError> {
    if trits.is_empty() || !trits.len().is_multiple_of(LUT4_GROUP_SIZE) {
        return Err(TernaryKvError::InvalidDimension);
    }
    let groups = trits.len() / LUT4_GROUP_SIZE;
    let mut out = Vec::with_capacity(groups);
    let mut g = 0usize;
    while g < groups {
        let base = g * LUT4_GROUP_SIZE;
        out.push(encode_4trit_lut_index([
            trits[base],
            trits[base + 1],
            trits[base + 2],
            trits[base + 3],
        ]));
        g += 1;
    }
    Ok(out)
}

pub fn packed_5trit_row_to_lut4_indices(
    packed: &[u8],
    cols: usize,
) -> Result<Vec<u8>, TernaryKvError> {
    if cols == 0 || !cols.is_multiple_of(LUT4_GROUP_SIZE) {
        return Err(TernaryKvError::InvalidDimension);
    }
    let trits = unpack_trit_slice(packed, cols)?;
    trits_to_lut4_indices(&trits)
}

pub fn tmac_lut4_dot_i32(
    row_lut_indices: &[u8],
    act_luts: &[TmacLut4],
) -> Result<i32, TernaryKvError> {
    if row_lut_indices.len() != act_luts.len() {
        return Err(TernaryKvError::InvalidDimension);
    }
    let mut acc = 0i32;
    let mut g = 0usize;
    while g < act_luts.len() {
        acc = acc.wrapping_add(act_luts[g].lookup(row_lut_indices[g])?);
        g += 1;
    }
    Ok(acc)
}

pub fn tmac_lut4_gemv_i32(
    rows: usize,
    cols: usize,
    weight_lut_indices: &[u8],
    activations: &[i32],
) -> Result<Vec<i32>, TernaryKvError> {
    if rows == 0 || cols == 0 || !cols.is_multiple_of(LUT4_GROUP_SIZE) {
        return Err(TernaryKvError::InvalidDimension);
    }
    let groups = cols / LUT4_GROUP_SIZE;
    let expected_weights = rows
        .checked_mul(groups)
        .ok_or(TernaryKvError::InvalidDimension)?;
    if weight_lut_indices.len() != expected_weights || activations.len() != cols {
        return Err(TernaryKvError::InvalidDimension);
    }
    let act_luts = build_activation_luts(activations)?;
    let mut out = vec![0i32; rows];
    let mut r = 0usize;
    while r < rows {
        let start = r * groups;
        out[r] = tmac_lut4_dot_i32(&weight_lut_indices[start..start + groups], &act_luts)?;
        r += 1;
    }
    Ok(out)
}

pub fn reference_ternary_dot_i32(
    weights: &[Trit],
    activations: &[i32],
) -> Result<i32, TernaryKvError> {
    if weights.len() != activations.len() {
        return Err(TernaryKvError::InvalidDimension);
    }
    let mut acc = 0i32;
    let mut i = 0usize;
    while i < weights.len() {
        let prod = (weights[i].to_i8() as i32).wrapping_mul(activations[i]);
        acc = acc.wrapping_add(prod);
        i += 1;
    }
    Ok(acc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ternary_5trit_codec::pack_trit_slice;

    fn ensure(cond: bool) -> Result<(), TernaryKvError> {
        if cond {
            Ok(())
        } else {
            Err(TernaryKvError::VerificationFailed)
        }
    }

    #[test]
    fn test_lut4_81_entries_bit_exact_no_mul() -> Result<(), TernaryKvError> {
        let act = [-127i32, 43, -19, 125];
        let lut = TmacLut4::build_add_sub_only(act);
        let all = [Trit::Neg, Trit::Zero, Trit::Pos];
        let mut i0 = 0usize;
        while i0 < 3 {
            let mut i1 = 0usize;
            while i1 < 3 {
                let mut i2 = 0usize;
                while i2 < 3 {
                    let mut i3 = 0usize;
                    while i3 < 3 {
                        let w = [all[i0], all[i1], all[i2], all[i3]];
                        let idx = encode_4trit_lut_index(w);
                        let got = lut.lookup(idx)?;
                        let expected = reference_ternary_dot_i32(&w, &act)?;
                        ensure(got == expected)?;
                        i3 += 1;
                    }
                    i2 += 1;
                }
                i1 += 1;
            }
            i0 += 1;
        }
        ensure(lut.lookup(81) == Err(TernaryKvError::InvalidLutIndex))
    }

    #[test]
    fn test_tmac_gemv_matches_reference_from_5trit_packed() -> Result<(), TernaryKvError> {
        let rows = 8usize;
        let cols = 64usize;
        let mut activations = Vec::with_capacity(cols);
        let mut j = 0usize;
        while j < cols {
            activations.push(((j as i32) * 17 - 512) % 127);
            j += 1;
        }
        let mut all_lut_indices = Vec::with_capacity(rows * (cols / 4));
        let mut ref_out = Vec::with_capacity(rows);
        let mut r = 0usize;
        while r < rows {
            let mut row_trits = Vec::with_capacity(cols);
            let mut c = 0usize;
            while c < cols {
                let d = ((r * 7 + c * 5 + 1) % 3) as u8;
                row_trits.push(Trit::from_digit(d)?);
                c += 1;
            }
            ref_out.push(reference_ternary_dot_i32(&row_trits, &activations)?);
            let packed = pack_trit_slice(&row_trits);
            let lut_row = packed_5trit_row_to_lut4_indices(&packed, cols)?;
            all_lut_indices.extend_from_slice(&lut_row);
            r += 1;
        }
        let got = tmac_lut4_gemv_i32(rows, cols, &all_lut_indices, &activations)?;
        ensure(got == ref_out)
    }

    #[test]
    fn test_tmac_lut4_handles_extreme_i32_and_huge_rows() -> Result<(), TernaryKvError> {
        let act = [i32::MIN, i32::MAX, -1, 1];
        let lut = TmacLut4::build_add_sub_only(act);
        let w = [Trit::Neg, Trit::Pos, Trit::Neg, Trit::Pos];
        let idx = encode_4trit_lut_index(w);
        ensure(lut.lookup(idx)? == reference_ternary_dot_i32(&w, &act)?)?;
        ensure(
            tmac_lut4_gemv_i32(usize::MAX, 8, &[], &[0; 8]) == Err(TernaryKvError::InvalidDimension)
        )
    }
}