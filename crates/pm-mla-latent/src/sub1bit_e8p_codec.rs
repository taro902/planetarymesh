use crate::MlaLatentError;

pub const E8P_WEIGHTS_PER_CODE: usize = 8;
pub const E8P_BITS_PER_CODE: usize = 8;
pub const E8P_CODEBOOK_SIZE: usize = 256;
pub const E8P_WEIGHTS_PER_U32: usize = 32;
pub const FP16_BITS_PER_WEIGHT: u64 = 16;
pub const E8P_COMPRESSION_VS_FP16: u64 = 16;

pub const TAB_VRAM_BUDGET_BYTES: u64 = 536_870_912;

pub const MOE_671B_TOTAL_PARAMS: u64 = 671_000_000_000;
pub const MOE_671B_ACTIVE_PARAMS: u64 = 37_000_000_000;
pub const MOE_671B_BYTES_1BIT: u64 = 83_875_000_000;
pub const MOE_671B_REQUIRED_TABS: u64 = 157;

pub const MOE_1200B_TOTAL_PARAMS: u64 = 1_200_000_000_000;
pub const MOE_1200B_ACTIVE_PARAMS: u64 = 48_000_000_000;
pub const MOE_1200B_BYTES_1BIT: u64 = 150_000_000_000;
pub const MOE_1200B_REQUIRED_TABS: u64 = 280;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoeDeploymentPlan {
    pub total_params: u64,
    pub active_params: u64,
    pub weight_bytes_1bit: u64,
    pub active_bytes_1bit: u64,
    pub fp16_bytes: u64,
    pub required_tabs: u64,
    pub compression_vs_fp16: u64,
}

pub fn pair_from_idx(idx: u8) -> (usize, usize) {
    if idx < 7 {
        (0, usize::from(idx) + 1)
    } else if idx < 13 {
        (1, usize::from(idx - 7) + 2)
    } else if idx < 18 {
        (2, usize::from(idx - 13) + 3)
    } else if idx < 22 {
        (3, usize::from(idx - 18) + 4)
    } else if idx < 25 {
        (4, usize::from(idx - 22) + 5)
    } else if idx < 27 {
        (5, usize::from(idx - 25) + 6)
    } else {
        (6, 7)
    }
}

pub fn decode_e8p_code(code: u8) -> [i8; E8P_WEIGHTS_PER_CODE] {
    let mut w = [0i8; E8P_WEIGHTS_PER_CODE];
    if code < 128 {
        let mut parity: u8 = 0;
        for (k, slot) in w[0..7].iter_mut().enumerate() {
            let bit = (code >> k) & 1;
            parity ^= bit;
            *slot = if bit == 1 { -1 } else { 1 };
        }
        w[7] = if parity == 1 { -1 } else { 1 };
    } else if code < 240 {
        let rem = code - 128;
        let pair_idx = rem >> 2;
        let s0 = rem & 1;
        let s1 = (rem >> 1) & 1;
        let (i, j) = pair_from_idx(pair_idx);
        w[i] = if s0 == 1 { -2 } else { 2 };
        w[j] = if s1 == 1 { -2 } else { 2 };
    } else if code > 240 {
        let m = code - 240;
        let lo_odd = usize::from(m & 1);
        let s0: i8 = if ((m >> 1) & 1) == 1 { -1 } else { 1 };
        let s1: i8 = if ((m >> 2) & 1) == 1 { -1 } else { 1 };
        let hi_inv: i8 = if ((m >> 3) & 1) == 1 { -1 } else { 1 };
        w[lo_odd] = s0;
        w[lo_odd + 2] = s1;
        w[4 + lo_odd] = s0 * hi_inv;
        w[6 + lo_odd] = s1 * hi_inv;
    }
    w
}

pub fn is_e8_even_sum(v: [i8; E8P_WEIGHTS_PER_CODE]) -> bool {
    let mut sum: i32 = 0;
    for coord in v {
        if !(-2..=2).contains(&coord) {
            return false;
        }
        sum += i32::from(coord);
    }
    (sum & 1) == 0
}

pub fn is_structured_2_of_4_ternary(v: [i8; E8P_WEIGHTS_PER_CODE]) -> bool {
    let mut nz_lo: usize = 0;
    let mut nz_hi: usize = 0;
    for (idx, &coord) in v.iter().enumerate() {
        if !(-1..=1).contains(&coord) {
            return false;
        }
        if coord != 0 {
            if idx < 4 {
                nz_lo += 1;
            } else {
                nz_hi += 1;
            }
        }
    }
    nz_lo <= 2 && nz_hi <= 2
}

pub fn encode_e8p_block(
    block: &[i32; E8P_WEIGHTS_PER_CODE],
    scale: i32,
) -> Result<u8, MlaLatentError> {
    if scale <= 0 {
        return Err(MlaLatentError::InvalidStepScale);
    }
    let scale64 = i64::from(scale);
    let mut best_code: u8 = 240;
    let mut best_err: u128 = u128::MAX;
    for c in 0u16..256u16 {
        let code = c as u8;
        let cand = decode_e8p_code(code);
        let mut err: u128 = 0;
        for (k, &w) in cand.iter().enumerate() {
            let target = i64::from(block[k]);
            let recon = i64::from(w) * scale64;
            let diff = i128::from(target) - i128::from(recon);
            err = err.saturating_add((diff * diff) as u128);
        }
        if err < best_err {
            best_err = err;
            best_code = code;
        }
    }
    Ok(best_code)
}

pub fn pack_e8p_u32(codes: [u8; 4]) -> u32 {
    u32::from_le_bytes(codes)
}

pub fn unpack_e8p_u32(word: u32) -> [u8; 4] {
    word.to_le_bytes()
}

pub fn gemv_e8p_row(packed_words: &[u32], activations: &[i32]) -> Result<i64, MlaLatentError> {
    let expected_len = packed_words
        .len()
        .checked_mul(E8P_WEIGHTS_PER_U32)
        .ok_or(MlaLatentError::Overflow)?;
    if activations.len() < expected_len {
        return Err(MlaLatentError::InvalidDimension);
    }
    let mut acc: i64 = 0;
    for (w_idx, &word) in packed_words.iter().enumerate() {
        let codes = unpack_e8p_u32(word);
        let word_base = w_idx * E8P_WEIGHTS_PER_U32;
        for (sub_idx, &code) in codes.iter().enumerate() {
            let weights = decode_e8p_code(code);
            let act_base = word_base + sub_idx * E8P_WEIGHTS_PER_CODE;
            for (k, &wt) in weights.iter().enumerate() {
                acc = acc.saturating_add(i64::from(wt) * i64::from(activations[act_base + k]));
            }
        }
    }
    Ok(acc)
}

pub fn plan_moe_swarm(
    total_params: u64,
    active_params: u64,
    tab_budget_bytes: u64,
) -> Result<MoeDeploymentPlan, MlaLatentError> {
    if total_params == 0 || active_params > total_params || tab_budget_bytes == 0 {
        return Err(MlaLatentError::InvalidDimension);
    }
    let weight_bytes_1bit = total_params.div_ceil(8);
    let active_bytes_1bit = active_params.div_ceil(8);
    let fp16_bytes = total_params.checked_mul(2).ok_or(MlaLatentError::Overflow)?;
    let required_tabs = weight_bytes_1bit.div_ceil(tab_budget_bytes);
    Ok(MoeDeploymentPlan {
        total_params,
        active_params,
        weight_bytes_1bit,
        active_bytes_1bit,
        fp16_bytes,
        required_tabs,
        compression_vs_fp16: E8P_COMPRESSION_VS_FP16,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_all_256_e8p_codes_unique_and_roundtrip() -> Result<(), MlaLatentError> {
        let mut decoded_all = [[0i8; 8]; 256];
        for (c, slot) in decoded_all.iter_mut().enumerate() {
            let code = c as u8;
            let v = decode_e8p_code(code);
            assert!(is_e8_even_sum(v));
            let norm_sq: i32 = v.iter().map(|&x| i32::from(x) * i32::from(x)).sum();
            if code < 240 {
                assert_eq!(norm_sq, 8);
            } else if code == 240 {
                assert_eq!(norm_sq, 0);
                assert!(is_structured_2_of_4_ternary(v));
            } else {
                assert_eq!(norm_sq, 4);
                assert!(is_structured_2_of_4_ternary(v));
            }
            let scaled = [
                i32::from(v[0]) * 16,
                i32::from(v[1]) * 16,
                i32::from(v[2]) * 16,
                i32::from(v[3]) * 16,
                i32::from(v[4]) * 16,
                i32::from(v[5]) * 16,
                i32::from(v[6]) * 16,
                i32::from(v[7]) * 16,
            ];
            let reencoded = encode_e8p_block(&scaled, 16)?;
            assert_eq!(reencoded, code);
            *slot = v;
        }
        for i in 0..256 {
            for j in (i + 1)..256 {
                assert_ne!(decoded_all[i], decoded_all[j]);
            }
        }
        Ok(())
    }

    #[test]
    fn verify_gemv_and_moe_671b_1200b_plans() -> Result<(), MlaLatentError> {
        let word = pack_e8p_u32([0, 128, 240, 241]);
        let mut acts = [0i32; 32];
        for (idx, a) in acts.iter_mut().enumerate() {
            *a = (idx as i32) + 1;
        }
        let dot = gemv_e8p_row(&[word], &acts)?;
        let expected_c0: i64 = (1..=8).sum();
        let expected_c128: i64 = 2 * 9 + 2 * 10;
        let expected_c240: i64 = 0;
        let expected_c241: i64 = 26 + 28 + 30 + 32;
        assert_eq!(dot, expected_c0 + expected_c128 + expected_c240 + expected_c241);

        let p671 = plan_moe_swarm(
            MOE_671B_TOTAL_PARAMS,
            MOE_671B_ACTIVE_PARAMS,
            TAB_VRAM_BUDGET_BYTES,
        )?;
        assert_eq!(p671.weight_bytes_1bit, MOE_671B_BYTES_1BIT);
        assert_eq!(p671.required_tabs, MOE_671B_REQUIRED_TABS);
        assert_eq!(p671.compression_vs_fp16, 16);

        let p1200 = plan_moe_swarm(
            MOE_1200B_TOTAL_PARAMS,
            MOE_1200B_ACTIVE_PARAMS,
            TAB_VRAM_BUDGET_BYTES,
        )?;
        assert_eq!(p1200.weight_bytes_1bit, MOE_1200B_BYTES_1BIT);
        assert_eq!(p1200.required_tabs, MOE_1200B_REQUIRED_TABS);
        assert_eq!(p1200.fp16_bytes, p1200.weight_bytes_1bit * 16);
        Ok(())
    }
}