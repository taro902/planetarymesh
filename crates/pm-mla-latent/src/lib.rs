#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod mla_q2_compressor;
pub mod ring_torus_2d_overlap;
pub mod sub1bit_e8p_codec;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_mla_and_e8p_bounds.rs"]
mod kani_proofs;

pub const SAB_TOTAL_BYTES: usize = 5_115_904;
pub const SAB_CACHE_LINE_BYTES: usize = 128;
pub const SAB_CL17_BYTE_OFFSET: usize = 2_176;
pub const SAB_CL17_I32_BASE: usize = 544;
pub const SAB_CL17_I32_WORDS: usize = 32;
pub const SAB_CL17_MAGIC: u32 = 0x504D_4D4C;
pub const SAB_CL17_VERSION: u32 = 1;

pub const WIRE_HEADER_BYTES: usize = 32;
pub const WIRE_MAX_PAYLOAD_BYTES: usize = 1_120;
pub const WIRE_MAX_FRAME_BYTES: usize = 1_152;
pub const IPV6_MIN_MTU_BYTES: usize = 1_280;
pub const WIRE_KIND_EXTENSION: u8 = 14;
pub const WIRE_SUBKIND_MLA_Q2_TORUS: u8 = 0x07;

pub const Q824_SHIFT: u32 = 24;
pub const Q824_ONE: u128 = 1u128 << Q824_SHIFT;
pub const S72_LIMB_MASK: u32 = 0x00FF_FFFF;
pub const S72_SIGNED_DIV_LIMIT: u128 = 1u128 << 63;
pub const S72_MAX_PRE_DIV_SHIFT: u32 = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MlaLatentError {
    InvalidDimension,
    InvalidStepScale,
    BufferTooSmall,
    InvalidTelemetrySlice,
    TelemetryChecksumMismatch,
    TelemetryMagicMismatch,
    PayloadExceedsMtu,
    ZeroBandwidth,
    InvalidRingTopology,
    InvalidWireHeader,
    Overflow,
    QuantizationErrorExceeded,
    InvalidLimb24,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SabCl17Telemetry {
    pub active_context_k_tokens: u32,
    pub mla_latent_dim: u32,
    pub mla_rope_dim: u32,
    pub compressed_bytes_per_token_layer: u32,
    pub compression_ratio_num: u32,
    pub compression_ratio_den: u32,
    pub e8p_bits_per_weight_x100: u32,
    pub e8p_ratio_vs_fp16: u32,
    pub moe_total_params_b: u32,
    pub moe_active_params_b: u32,
    pub moe_required_512mib_tabs: u32,
    pub block_tokens: u32,
    pub block_bytes: u32,
    pub t_comm_us: u32,
    pub t_comp_us: u32,
    pub overlap_headroom_x100: u32,
    pub overlap_hidden_flag: u32,
    pub torus_rows: u32,
    pub torus_cols: u32,
    pub packets_in_flight: u32,
}

impl SabCl17Telemetry {
    pub fn fnv1a_words(words: &[i32]) -> u32 {
        let mut hash: u32 = 0x811C_9DC5;
        for &w in words {
            let bytes = w.to_le_bytes();
            for b in bytes {
                hash ^= u32::from(b);
                hash = hash.wrapping_mul(0x0100_0193);
            }
        }
        hash
    }

    pub fn encode_to_cl17(&self, cl17: &mut [i32]) -> Result<(), MlaLatentError> {
        if cl17.len() < SAB_CL17_I32_WORDS {
            return Err(MlaLatentError::InvalidTelemetrySlice);
        }
        cl17[0] = SAB_CL17_MAGIC as i32;
        cl17[1] = SAB_CL17_VERSION as i32;
        cl17[2] = self.active_context_k_tokens as i32;
        cl17[3] = self.mla_latent_dim as i32;
        cl17[4] = self.mla_rope_dim as i32;
        cl17[5] = self.compressed_bytes_per_token_layer as i32;
        cl17[6] = self.compression_ratio_num as i32;
        cl17[7] = self.compression_ratio_den as i32;
        cl17[8] = self.e8p_bits_per_weight_x100 as i32;
        cl17[9] = self.e8p_ratio_vs_fp16 as i32;
        cl17[10] = self.moe_total_params_b as i32;
        cl17[11] = self.moe_active_params_b as i32;
        cl17[12] = self.moe_required_512mib_tabs as i32;
        cl17[13] = self.block_tokens as i32;
        cl17[14] = self.block_bytes as i32;
        cl17[15] = self.t_comm_us as i32;
        cl17[16] = self.t_comp_us as i32;
        cl17[17] = self.overlap_headroom_x100 as i32;
        cl17[18] = self.overlap_hidden_flag as i32;
        cl17[19] = self.torus_rows as i32;
        cl17[20] = self.torus_cols as i32;
        cl17[21] = self.packets_in_flight as i32;
        let checksum = Self::fnv1a_words(&cl17[0..22]);
        cl17[22] = checksum as i32;
        for slot in &mut cl17[23..SAB_CL17_I32_WORDS] {
            *slot = 0;
        }
        Ok(())
    }

    pub fn decode_from_cl17(cl17: &[i32]) -> Result<Self, MlaLatentError> {
        if cl17.len() < SAB_CL17_I32_WORDS {
            return Err(MlaLatentError::InvalidTelemetrySlice);
        }
        if (cl17[0] as u32) != SAB_CL17_MAGIC || (cl17[1] as u32) != SAB_CL17_VERSION {
            return Err(MlaLatentError::TelemetryMagicMismatch);
        }
        let computed = Self::fnv1a_words(&cl17[0..22]);
        if (cl17[22] as u32) != computed {
            return Err(MlaLatentError::TelemetryChecksumMismatch);
        }
        Ok(Self {
            active_context_k_tokens: cl17[2] as u32,
            mla_latent_dim: cl17[3] as u32,
            mla_rope_dim: cl17[4] as u32,
            compressed_bytes_per_token_layer: cl17[5] as u32,
            compression_ratio_num: cl17[6] as u32,
            compression_ratio_den: cl17[7] as u32,
            e8p_bits_per_weight_x100: cl17[8] as u32,
            e8p_ratio_vs_fp16: cl17[9] as u32,
            moe_total_params_b: cl17[10] as u32,
            moe_active_params_b: cl17[11] as u32,
            moe_required_512mib_tabs: cl17[12] as u32,
            block_tokens: cl17[13] as u32,
            block_bytes: cl17[14] as u32,
            t_comm_us: cl17[15] as u32,
            t_comp_us: cl17[16] as u32,
            overlap_headroom_x100: cl17[17] as u32,
            overlap_hidden_flag: cl17[18] as u32,
            torus_rows: cl17[19] as u32,
            torus_cols: cl17[20] as u32,
            packets_in_flight: cl17[21] as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sab_cl17_alignment_and_roundtrip() -> Result<(), MlaLatentError> {
        assert!(SAB_CL17_BYTE_OFFSET.is_multiple_of(SAB_CACHE_LINE_BYTES));
        assert_eq!(SAB_CL17_I32_BASE * 4, SAB_CL17_BYTE_OFFSET);
        assert_eq!(WIRE_HEADER_BYTES + WIRE_MAX_PAYLOAD_BYTES, WIRE_MAX_FRAME_BYTES);
        const { assert!(WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES); }

        let sample = SabCl17Telemetry {
            active_context_k_tokens: 1_024,
            mla_latent_dim: 512,
            mla_rope_dim: 64,
            compressed_bytes_per_token_layer: 144,
            compression_ratio_num: 256,
            compression_ratio_den: 9,
            e8p_bits_per_weight_x100: 100,
            e8p_ratio_vs_fp16: 16,
            moe_total_params_b: 1_200,
            moe_active_params_b: 48,
            moe_required_512mib_tabs: 280,
            block_tokens: 4_096,
            block_bytes: 589_824,
            t_comm_us: 119_372,
            t_comp_us: 1_099_511,
            overlap_headroom_x100: 921,
            overlap_hidden_flag: 1,
            torus_rows: 16,
            torus_cols: 18,
            packets_in_flight: 586,
        };
        let mut buf = [0i32; SAB_CL17_I32_WORDS];
        sample.encode_to_cl17(&mut buf)?;
        let decoded = SabCl17Telemetry::decode_from_cl17(&buf)?;
        assert_eq!(sample, decoded);

        buf[22] ^= 1;
        assert_eq!(
            SabCl17Telemetry::decode_from_cl17(&buf),
            Err(MlaLatentError::TelemetryChecksumMismatch)
        );
        Ok(())
    }

    #[test]
    fn quant_envelope_q2_exact_half_step_and_reject_above() -> Result<(), MlaLatentError> {
        assert_eq!(QuantizationErrorEnvelope::check_q2_scalar(10, 14, 8)?, 4);
        assert_eq!(QuantizationErrorEnvelope::check_q2_scalar(-10, -14, 8)?, 4);
        assert_eq!(
            QuantizationErrorEnvelope::check_q2_scalar(10, 15, 8),
            Err(MlaLatentError::QuantizationErrorExceeded)
        );
        assert_eq!(QuantizationErrorEnvelope::check_q2_scalar(10, 11, 3)?, 1);
        assert_eq!(
            QuantizationErrorEnvelope::check_q2_scalar(10, 12, 3),
            Err(MlaLatentError::QuantizationErrorExceeded)
        );
        assert_eq!(
            QuantizationErrorEnvelope::check_q2_scalar(0, 0, 0),
            Err(MlaLatentError::InvalidStepScale)
        );
        assert_eq!(
            QuantizationErrorEnvelope::check_q2_scalar(i64::MIN, i64::MAX, u64::MAX),
            Err(MlaLatentError::QuantizationErrorExceeded)
        );
        Ok(())
    }

    #[test]
    fn quant_envelope_mla_q2_token_within_bound() -> Result<(), MlaLatentError> {
        let mla_step: i32 = 16;
        let step_s = QuantizationErrorEnvelope::q2_step_s_from_mla_step(mla_step)?;
        assert_eq!(step_s, 32);
        let samples = [-64, -33, -32, -1, 0, 1, 31, 32, 64];
        for x in samples {
            let code = mla_q2_compressor::quantize_q2_scalar(x, mla_step)?;
            let deq = mla_q2_compressor::dequantize_q2_level(code) * mla_step;
            let err = QuantizationErrorEnvelope::check_q2_scalar(i64::from(x), i64::from(deq), step_s)?;
            assert!(err <= step_s / 2);
        }
        let code_hi = mla_q2_compressor::quantize_q2_scalar(65, mla_step)?;
        let deq_hi = mla_q2_compressor::dequantize_q2_level(code_hi) * mla_step;
        assert_eq!(
            QuantizationErrorEnvelope::check_q2_scalar(65, i64::from(deq_hi), step_s),
            Err(MlaLatentError::QuantizationErrorExceeded)
        );
        assert_eq!(
            QuantizationErrorEnvelope::q2_step_s_from_mla_step(0),
            Err(MlaLatentError::InvalidStepScale)
        );
        Ok(())
    }

    #[test]
    fn quant_envelope_kdim_q824_bound_exact_and_overflow_safe() -> Result<(), MlaLatentError> {
        let one_q24 = Q824_ONE as u64;
        let env = QuantizationErrorEnvelope::new(32, 576, one_q24, one_q24)?;
        let expected = 576u128 * ((1u128 << 23) + 1);
        assert_eq!(env.worst_case_kdim_q24, expected);
        env.verify_kdim_q824_error(expected)?;
        assert_eq!(
            env.verify_kdim_q824_error(expected + 1),
            Err(MlaLatentError::QuantizationErrorExceeded)
        );
        assert_eq!(
            QuantizationErrorEnvelope::compute_kdim_q824_bound(576, one_q24, 0)?,
            576
        );
        assert_eq!(
            QuantizationErrorEnvelope::compute_kdim_q824_bound(1, 1, 1)?,
            2
        );
        assert_eq!(
            QuantizationErrorEnvelope::compute_kdim_q824_bound(0, one_q24, one_q24),
            Err(MlaLatentError::InvalidDimension)
        );
        assert_eq!(
            QuantizationErrorEnvelope::compute_kdim_q824_bound(1, 0, one_q24),
            Err(MlaLatentError::InvalidStepScale)
        );
        assert_eq!(
            QuantizationErrorEnvelope::compute_kdim_q824_bound(u64::MAX, u64::MAX, u64::MAX),
            Err(MlaLatentError::Overflow)
        );
        Ok(())
    }

    #[test]
    fn quant_envelope_s72_shr1_pre_div_bounds_and_exact_shifts() -> Result<(), MlaLatentError> {
        let below = [S72_LIMB_MASK, S72_LIMB_MASK, 0x0000_7FFF];
        let (bn, bd, bshift) = QuantizationErrorEnvelope::s72_normalize_pre_div(below, [1, 0, 0])?;
        assert_eq!(bshift, 0);
        assert_eq!(bn, (1u128 << 63) - 1);
        assert_eq!(bd, 1);

        let at_limit = [0, 0, 0x0000_8000];
        let (an, ad, ashift) = QuantizationErrorEnvelope::s72_normalize_pre_div(at_limit, [2, 0, 0])?;
        assert_eq!(ashift, 1);
        assert_eq!(an, 1u128 << 62);
        assert_eq!(ad, 1);

        let max_s72 = [S72_LIMB_MASK, S72_LIMB_MASK, S72_LIMB_MASK];
        let (mn, md, mshift) = QuantizationErrorEnvelope::s72_normalize_pre_div(max_s72, max_s72)?;
        assert_eq!(mshift, S72_MAX_PRE_DIV_SHIFT);
        assert_eq!(mn, QuantizationErrorEnvelope::s72_to_u128(max_s72) >> 9);
        assert_eq!(md, mn);
        assert!(mn < S72_SIGNED_DIV_LIMIT);

        let (zn, zd, zshift) = QuantizationErrorEnvelope::s72_normalize_pre_div([12, 0, 0], max_s72)?;
        assert_eq!(zshift, 9);
        assert_eq!(zn, 0);
        assert!(zd < S72_SIGNED_DIV_LIMIT);

        let (dn, dd, dshift) = QuantizationErrorEnvelope::s72_normalize_pre_div(max_s72, [0, 0, 0])?;
        assert_eq!(dshift, 9);
        assert!(dn < S72_SIGNED_DIV_LIMIT);
        assert_eq!(dd, 0);

        assert_eq!(
            QuantizationErrorEnvelope::s72_normalize_pre_div([S72_LIMB_MASK + 1, 0, 0], [1, 0, 0]),
            Err(MlaLatentError::InvalidLimb24)
        );
        Ok(())
    }

    #[test]
    fn quant_envelope_q2_slice_checks_length_and_elements() -> Result<(), MlaLatentError> {
        let orig = [-4, 0, 7, 12];
        let deq = [-2, 1, 5, 16];
        assert_eq!(QuantizationErrorEnvelope::check_q2_slice(&orig, &deq, 8)?, 4);
        assert_eq!(
            QuantizationErrorEnvelope::check_q2_slice(&[], &[], 8),
            Err(MlaLatentError::InvalidDimension)
        );
        assert_eq!(
            QuantizationErrorEnvelope::check_q2_slice(&orig, &[0, 0], 8),
            Err(MlaLatentError::InvalidDimension)
        );
        assert_eq!(
            QuantizationErrorEnvelope::check_q2_slice(&orig, &[-2, 1, 5, 17], 8),
            Err(MlaLatentError::QuantizationErrorExceeded)
        );
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantizationErrorEnvelope {
    pub step_s: u64,
    pub dim_k: u64,
    pub s_x_q24: u64,
    pub w_max_q24: u64,
    pub max_q2_abs_err: u64,
    pub worst_case_kdim_q24: u128,
}

const _: () = {
    assert!(Q824_SHIFT == 24);
    assert!(Q824_ONE == 16_777_216);
    assert!(S72_LIMB_MASK == 0x00FF_FFFF);
    assert!(S72_MAX_PRE_DIV_SHIFT == 9);
};

impl QuantizationErrorEnvelope {
    pub fn new(
        step_s: u64,
        dim_k: u64,
        s_x_q24: u64,
        w_max_q24: u64,
    ) -> Result<Self, MlaLatentError> {
        if step_s == 0 {
            return Err(MlaLatentError::InvalidStepScale);
        }
        let worst_case_kdim_q24 = Self::compute_kdim_q824_bound(dim_k, s_x_q24, w_max_q24)?;
        Ok(Self {
            step_s,
            dim_k,
            s_x_q24,
            w_max_q24,
            max_q2_abs_err: step_s / 2,
            worst_case_kdim_q24,
        })
    }

    pub fn q2_step_s_from_mla_step(mla_step: i32) -> Result<u64, MlaLatentError> {
        if mla_step <= 0 {
            return Err(MlaLatentError::InvalidStepScale);
        }
        let step_u64 = u64::try_from(mla_step).map_err(|_| MlaLatentError::InvalidStepScale)?;
        step_u64.checked_mul(2).ok_or(MlaLatentError::Overflow)
    }

    pub fn check_q2_scalar(x: i64, deq: i64, step_s: u64) -> Result<u64, MlaLatentError> {
        if step_s == 0 {
            return Err(MlaLatentError::InvalidStepScale);
        }
        let abs_diff = u128::from(x.abs_diff(deq));
        let twice_diff = abs_diff.checked_mul(2).ok_or(MlaLatentError::Overflow)?;
        if twice_diff > u128::from(step_s) {
            return Err(MlaLatentError::QuantizationErrorExceeded);
        }
        u64::try_from(abs_diff).map_err(|_| MlaLatentError::QuantizationErrorExceeded)
    }

    pub fn check_q2_slice(orig: &[i64], deq: &[i64], step_s: u64) -> Result<u64, MlaLatentError> {
        if orig.is_empty() || orig.len() != deq.len() {
            return Err(MlaLatentError::InvalidDimension);
        }
        let mut max_err: u64 = 0;
        for (&x, &q) in orig.iter().zip(deq.iter()) {
            let err = Self::check_q2_scalar(x, q, step_s)?;
            if err > max_err {
                max_err = err;
            }
        }
        Ok(max_err)
    }

    pub fn compute_kdim_q824_bound(
        dim_k: u64,
        s_x_q24: u64,
        w_max_q24: u64,
    ) -> Result<u128, MlaLatentError> {
        if dim_k == 0 {
            return Err(MlaLatentError::InvalidDimension);
        }
        if s_x_q24 == 0 {
            return Err(MlaLatentError::InvalidStepScale);
        }
        let prod = u128::from(s_x_q24)
            .checked_mul(u128::from(w_max_q24))
            .ok_or(MlaLatentError::Overflow)?;
        let half_term = prod.div_ceil(1u128 << (Q824_SHIFT + 1));
        let per_dim = half_term.checked_add(1).ok_or(MlaLatentError::Overflow)?;
        u128::from(dim_k)
            .checked_mul(per_dim)
            .ok_or(MlaLatentError::Overflow)
    }

    pub fn verify_kdim_q824_error(&self, observed_err_q24: u128) -> Result<(), MlaLatentError> {
        if observed_err_q24 > self.worst_case_kdim_q24 {
            return Err(MlaLatentError::QuantizationErrorExceeded);
        }
        Ok(())
    }

    pub const fn s72_shr1(v: [u32; 3]) -> [u32; 3] {
        [
            (v[0] >> 1) | ((v[1] & 1) << 23),
            (v[1] >> 1) | ((v[2] & 1) << 23),
            v[2] >> 1,
        ]
    }

    pub const fn s72_to_u128(v: [u32; 3]) -> u128 {
        (v[0] as u128) | ((v[1] as u128) << 24) | ((v[2] as u128) << 48)
    }

    pub fn s72_normalize_pre_div(
        num: [u32; 3],
        den: [u32; 3],
    ) -> Result<(u128, u128, u32), MlaLatentError> {
        if (num[0] | num[1] | num[2] | den[0] | den[1] | den[2]) > S72_LIMB_MASK {
            return Err(MlaLatentError::InvalidLimb24);
        }
        let mut n = num;
        let mut d = den;
        let mut shift: u32 = 0;
        while ((n[2] >> 15) != 0 || (d[2] >> 15) != 0) && shift < S72_MAX_PRE_DIV_SHIFT {
            n = Self::s72_shr1(n);
            d = Self::s72_shr1(d);
            shift += 1;
        }
        let shifted_num = Self::s72_to_u128(n);
        let shifted_den = Self::s72_to_u128(d);
        if shifted_num >= S72_SIGNED_DIV_LIMIT || shifted_den >= S72_SIGNED_DIV_LIMIT {
            return Err(MlaLatentError::Overflow);
        }
        Ok((shifted_num, shifted_den, shift))
    }
}