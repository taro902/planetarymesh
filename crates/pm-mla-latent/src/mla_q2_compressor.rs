use alloc::vec::Vec;

use crate::MlaLatentError;

pub const GQA_FP16_VALUES_PER_TOKEN_LAYER: usize = 2_048;
pub const GQA_FP16_BYTES_PER_VALUE: usize = 2;
pub const GQA_FP16_BYTES_PER_TOKEN_LAYER: usize =
    GQA_FP16_VALUES_PER_TOKEN_LAYER * GQA_FP16_BYTES_PER_VALUE;

pub const MLA_LATENT_DIM: usize = 512;
pub const MLA_ROPE_DIM: usize = 64;
pub const MLA_TOTAL_VALUES_PER_TOKEN_LAYER: usize = MLA_LATENT_DIM + MLA_ROPE_DIM;
pub const MLA_Q2_BITS_PER_VALUE: usize = 2;
pub const MLA_Q2_VALUES_PER_BYTE: usize = 4;
pub const MLA_Q2_BYTES_PER_TOKEN_LAYER: usize =
    MLA_TOTAL_VALUES_PER_TOKEN_LAYER / MLA_Q2_VALUES_PER_BYTE;
pub const MLA_Q2_U32_WORDS_PER_TOKEN_LAYER: usize = MLA_Q2_BYTES_PER_TOKEN_LAYER / 4;
pub const MLA_WHT8_GROUPS: usize = MLA_TOTAL_VALUES_PER_TOKEN_LAYER / 8;

pub const MLA_COMPRESSION_RATIO_NUM: u64 = 256;
pub const MLA_COMPRESSION_RATIO_DEN: u64 = 9;
pub const DEFAULT_MODEL_LAYERS: u64 = 80;
pub const BYTES_PER_GIB: u64 = 1_073_741_824;

pub const TOKENS_128K: u64 = 131_072;
pub const TOKENS_1M: u64 = 1_048_576;
pub const TOKENS_4M: u64 = 4_194_304;
pub const TOKENS_10M: u64 = 10_485_760;

pub const MLA_BLOCK_TOKENS: u64 = 4_096;
pub const MLA_BLOCK_BYTES: u64 = MLA_BLOCK_TOKENS * (MLA_Q2_BYTES_PER_TOKEN_LAYER as u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MlaQ2TokenLatent {
    pub packed: [u8; MLA_Q2_BYTES_PER_TOKEN_LAYER],
}

impl MlaQ2TokenLatent {
    pub fn zeroed() -> Self {
        Self {
            packed: [0u8; MLA_Q2_BYTES_PER_TOKEN_LAYER],
        }
    }

    pub fn to_u32_words(&self) -> [u32; MLA_Q2_U32_WORDS_PER_TOKEN_LAYER] {
        let mut words = [0u32; MLA_Q2_U32_WORDS_PER_TOKEN_LAYER];
        for (idx, word) in words.iter_mut().enumerate() {
            let base = idx * 4;
            *word = u32::from_le_bytes([
                self.packed[base],
                self.packed[base + 1],
                self.packed[base + 2],
                self.packed[base + 3],
            ]);
        }
        words
    }

    pub fn from_u32_words(words: &[u32; MLA_Q2_U32_WORDS_PER_TOKEN_LAYER]) -> Self {
        let mut packed = [0u8; MLA_Q2_BYTES_PER_TOKEN_LAYER];
        for (idx, &word) in words.iter().enumerate() {
            let base = idx * 4;
            packed[base..base + 4].copy_from_slice(&word.to_le_bytes());
        }
        Self { packed }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MlaQ2ContextBudget {
    pub tokens: u64,
    pub layers: u64,
    pub mla_q2_bytes: u64,
    pub gqa_fp16_bytes: u64,
    pub mla_gib_x100: u64,
}

pub fn verify_28_44x_exact_ratio() -> bool {
    (GQA_FP16_BYTES_PER_TOKEN_LAYER as u64) * MLA_COMPRESSION_RATIO_DEN
        == (MLA_Q2_BYTES_PER_TOKEN_LAYER as u64) * MLA_COMPRESSION_RATIO_NUM
}

pub fn compute_context_budget(tokens: u64, layers: u64) -> Result<MlaQ2ContextBudget, MlaLatentError> {
    let token_layers = tokens.checked_mul(layers).ok_or(MlaLatentError::Overflow)?;
    let mla_q2_bytes = token_layers
        .checked_mul(MLA_Q2_BYTES_PER_TOKEN_LAYER as u64)
        .ok_or(MlaLatentError::Overflow)?;
    let gqa_fp16_bytes = token_layers
        .checked_mul(GQA_FP16_BYTES_PER_TOKEN_LAYER as u64)
        .ok_or(MlaLatentError::Overflow)?;
    let scaled_num = u128::from(mla_q2_bytes) * 100u128 + u128::from(BYTES_PER_GIB / 2);
    let mla_gib_x100 = (scaled_num / u128::from(BYTES_PER_GIB)) as u64;
    Ok(MlaQ2ContextBudget {
        tokens,
        layers,
        mla_q2_bytes,
        gqa_fp16_bytes,
        mla_gib_x100,
    })
}

pub fn wht8_forward(x: [i32; 8]) -> [i32; 8] {
    let a0 = x[0].wrapping_add(x[1]);
    let a1 = x[0].wrapping_sub(x[1]);
    let a2 = x[2].wrapping_add(x[3]);
    let a3 = x[2].wrapping_sub(x[3]);
    let a4 = x[4].wrapping_add(x[5]);
    let a5 = x[4].wrapping_sub(x[5]);
    let a6 = x[6].wrapping_add(x[7]);
    let a7 = x[6].wrapping_sub(x[7]);

    let b0 = a0.wrapping_add(a2);
    let b1 = a1.wrapping_add(a3);
    let b2 = a0.wrapping_sub(a2);
    let b3 = a1.wrapping_sub(a3);
    let b4 = a4.wrapping_add(a6);
    let b5 = a5.wrapping_add(a7);
    let b6 = a4.wrapping_sub(a6);
    let b7 = a5.wrapping_sub(a7);

    [
        b0.wrapping_add(b4),
        b1.wrapping_add(b5),
        b2.wrapping_add(b6),
        b3.wrapping_add(b7),
        b0.wrapping_sub(b4),
        b1.wrapping_sub(b5),
        b2.wrapping_sub(b6),
        b3.wrapping_sub(b7),
    ]
}

pub fn wht8_inverse_div8(y: [i32; 8]) -> [i32; 8] {
    let raw = wht8_forward(y);
    [
        raw[0] / 8,
        raw[1] / 8,
        raw[2] / 8,
        raw[3] / 8,
        raw[4] / 8,
        raw[5] / 8,
        raw[6] / 8,
        raw[7] / 8,
    ]
}

pub fn quantize_q2_scalar(val: i32, step: i32) -> Result<u8, MlaLatentError> {
    if step <= 0 {
        return Err(MlaLatentError::InvalidStepScale);
    }
    let twice = i64::from(step) * 2;
    let v = i64::from(val);
    if v < -twice {
        Ok(0)
    } else if v < 0 {
        Ok(1)
    } else if v < twice {
        Ok(2)
    } else {
        Ok(3)
    }
}

pub fn dequantize_q2_level(code: u8) -> i32 {
    2 * i32::from(code & 3) - 3
}

pub fn pack_q2_quad(q0: u8, q1: u8, q2: u8, q3: u8) -> u8 {
    (q0 & 3) | ((q1 & 3) << 2) | ((q2 & 3) << 4) | ((q3 & 3) << 6)
}

pub fn unpack_q2_quad(byte: u8) -> [u8; 4] {
    [byte & 3, (byte >> 2) & 3, (byte >> 4) & 3, (byte >> 6) & 3]
}

pub fn rotate_mla_vector_wht8(
    values: &[i32; MLA_TOTAL_VALUES_PER_TOKEN_LAYER],
) -> [i32; MLA_TOTAL_VALUES_PER_TOKEN_LAYER] {
    let mut rotated = [0i32; MLA_TOTAL_VALUES_PER_TOKEN_LAYER];
    for g in 0..MLA_WHT8_GROUPS {
        let base = g * 8;
        let block = [
            values[base],
            values[base + 1],
            values[base + 2],
            values[base + 3],
            values[base + 4],
            values[base + 5],
            values[base + 6],
            values[base + 7],
        ];
        let h = wht8_forward(block);
        rotated[base..base + 8].copy_from_slice(&h);
    }
    rotated
}

pub fn compress_mla_token_q2(
    values: &[i32; MLA_TOTAL_VALUES_PER_TOKEN_LAYER],
    step: i32,
) -> Result<MlaQ2TokenLatent, MlaLatentError> {
    if step <= 0 {
        return Err(MlaLatentError::InvalidStepScale);
    }
    let rotated = rotate_mla_vector_wht8(values);
    let mut packed = [0u8; MLA_Q2_BYTES_PER_TOKEN_LAYER];
    for (byte_idx, out_byte) in packed.iter_mut().enumerate() {
        let base = byte_idx * 4;
        let q0 = quantize_q2_scalar(rotated[base], step)?;
        let q1 = quantize_q2_scalar(rotated[base + 1], step)?;
        let q2 = quantize_q2_scalar(rotated[base + 2], step)?;
        let q3 = quantize_q2_scalar(rotated[base + 3], step)?;
        *out_byte = pack_q2_quad(q0, q1, q2, q3);
    }
    Ok(MlaQ2TokenLatent { packed })
}

pub fn decompress_mla_token_q2(
    latent: &MlaQ2TokenLatent,
    step: i32,
) -> Result<[i32; MLA_TOTAL_VALUES_PER_TOKEN_LAYER], MlaLatentError> {
    if step <= 0 {
        return Err(MlaLatentError::InvalidStepScale);
    }
    let mut rotated = [0i32; MLA_TOTAL_VALUES_PER_TOKEN_LAYER];
    for (byte_idx, &byte) in latent.packed.iter().enumerate() {
        let quads = unpack_q2_quad(byte);
        let base = byte_idx * 4;
        for (lane, &q) in quads.iter().enumerate() {
            rotated[base + lane] = dequantize_q2_level(q).saturating_mul(step);
        }
    }
    let mut out = [0i32; MLA_TOTAL_VALUES_PER_TOKEN_LAYER];
    for g in 0..MLA_WHT8_GROUPS {
        let base = g * 8;
        let block = [
            rotated[base],
            rotated[base + 1],
            rotated[base + 2],
            rotated[base + 3],
            rotated[base + 4],
            rotated[base + 5],
            rotated[base + 6],
            rotated[base + 7],
        ];
        let inv = wht8_inverse_div8(block);
        out[base..base + 8].copy_from_slice(&inv);
    }
    Ok(out)
}

pub fn mla_q2_rotated_dot(
    query_rotated: &[i32; MLA_TOTAL_VALUES_PER_TOKEN_LAYER],
    kv_latent: &MlaQ2TokenLatent,
) -> i64 {
    let mut acc: i64 = 0;
    for (byte_idx, &byte) in kv_latent.packed.iter().enumerate() {
        let quads = unpack_q2_quad(byte);
        let base = byte_idx * 4;
        for (lane, &q) in quads.iter().enumerate() {
            let level = i64::from(dequantize_q2_level(q));
            acc = acc.saturating_add(i64::from(query_rotated[base + lane]) * level);
        }
    }
    acc
}

pub fn compress_mla_block_flat(
    tokens: &[[i32; MLA_TOTAL_VALUES_PER_TOKEN_LAYER]],
    step: i32,
) -> Result<Vec<u8>, MlaLatentError> {
    let total_bytes = tokens
        .len()
        .checked_mul(MLA_Q2_BYTES_PER_TOKEN_LAYER)
        .ok_or(MlaLatentError::Overflow)?;
    let mut out = Vec::with_capacity(total_bytes);
    for token in tokens {
        let compressed = compress_mla_token_q2(token, step)?;
        out.extend_from_slice(&compressed.packed);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_mla_28_44x_and_context_footprints() -> Result<(), MlaLatentError> {
        assert!(verify_28_44x_exact_ratio());
        assert_eq!(MLA_TOTAL_VALUES_PER_TOKEN_LAYER, 576);
        assert_eq!(MLA_Q2_BYTES_PER_TOKEN_LAYER, 144);
        assert_eq!(MLA_Q2_U32_WORDS_PER_TOKEN_LAYER, 36);
        assert_eq!(MLA_BLOCK_BYTES, 589_824);

        let b128k = compute_context_budget(TOKENS_128K, DEFAULT_MODEL_LAYERS)?;
        let b1m = compute_context_budget(TOKENS_1M, DEFAULT_MODEL_LAYERS)?;
        let b4m = compute_context_budget(TOKENS_4M, DEFAULT_MODEL_LAYERS)?;
        let b10m = compute_context_budget(TOKENS_10M, DEFAULT_MODEL_LAYERS)?;

        assert_eq!(b128k.mla_gib_x100, 141);
        assert_eq!(b1m.mla_gib_x100, 1_125);
        assert_eq!(b4m.mla_gib_x100, 4_500);
        assert_eq!(b10m.mla_gib_x100, 11_250);
        assert_eq!(b10m.gqa_fp16_bytes * 9, b10m.mla_q2_bytes * 256);
        Ok(())
    }

    #[test]
    fn verify_wht8_and_q2_pack_dot_consistency() -> Result<(), MlaLatentError> {
        let v = [12, -24, 36, -48, 60, -72, 84, -96];
        let h = wht8_forward(v);
        let rec = wht8_inverse_div8(h);
        assert_eq!(rec, v);

        let mut token = [0i32; MLA_TOTAL_VALUES_PER_TOKEN_LAYER];
        for (idx, slot) in token.iter_mut().enumerate() {
            let signed = if idx.is_multiple_of(2) { 16 } else { -16 };
            *slot = signed * ((idx % 4) as i32 + 1);
        }
        let packed = compress_mla_token_q2(&token, 32)?;
        let words = packed.to_u32_words();
        assert_eq!(MlaQ2TokenLatent::from_u32_words(&words), packed);

        let q_rot = rotate_mla_vector_wht8(&token);
        let score = mla_q2_rotated_dot(&q_rot, &packed);
        assert!(score > 0);

        let decomp = decompress_mla_token_q2(&packed, 32)?;
        let mut flat = [0i32; MLA_TOTAL_VALUES_PER_TOKEN_LAYER];
        flat.copy_from_slice(&decomp);
        let batch = compress_mla_block_flat(&[token, flat], 32)?;
        assert_eq!(batch.len(), 2 * MLA_Q2_BYTES_PER_TOKEN_LAYER);
        Ok(())
    }
}