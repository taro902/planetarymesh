#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod disaggregated_pool_router;
pub mod eagle3_tree_verifier;
pub mod kv_handoff_wire;

pub const SAB_TOTAL_BYTES: usize = 5_115_904;
pub const SAB_CACHE_LINE_BYTES: usize = 128;
pub const SAB_CL19_BYTE_OFFSET: usize = 2_432;
pub const SAB_CL19_I32_BASE: usize = 608;
pub const SAB_CL19_I32_WORDS: usize = 32;
pub const SAB_CL19_MAGIC: u32 = 0x504D_4547;
pub const SAB_CL19_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EagleDisaggError {
    InvalidFixedPointProbability,
    InvalidBranchCount,
    InvalidDistributionLength,
    DistributionNotNormalized,
    InvalidProposalIndex,
    DivisionByZero,
    NodeNotFound,
    NodeUnavailable,
    SessionNotFound,
    InvalidSessionTransition,
    PoolCapacityExceeded,
    WireEncodingFailed,
    WireDecodingFailed,
    ChunkSequenceMismatch,
    InvalidTelemetrySlice,
    TelemetryMagicMismatch,
    TelemetryChecksumMismatch,
    QuantizationErrorExceeded,
    InvalidQuantizationParam,
    ArithmeticOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SabCl19Telemetry {
    pub eagle3_branches_m: u32,
    pub eagle3_gamma: u32,
    pub eagle3_alpha_q24: u32,
    pub eagle3_p_eff_q24: u32,
    pub eagle3_e_tree_q24: u32,
    pub eagle3_speedup_x100: u32,
    pub residual_max_lsb_error: u32,
    pub prefill_nodes_alive: u32,
    pub decode_nodes_alive: u32,
    pub active_prefill_sessions: u32,
    pub active_handoff_sessions: u32,
    pub active_decode_sessions: u32,
    pub total_kv_pages_transferred: u32,
    pub total_kv_pages_lost: u32,
    pub total_orphan_sessions: u32,
    pub handoff_reroutes: u32,
    pub last_handoff_frames: u32,
    pub max_wire_frame_bytes: u32,
    pub invariant_check_passed: u32,
    pub epoch_id: u32,
}

impl SabCl19Telemetry {
    pub fn fnv1a_words(words: &[i32]) -> u32 {
        let mut hash: u32 = 0x811C_9DC5;
        for &w in words {
            for b in w.to_le_bytes() {
                hash ^= u32::from(b);
                hash = hash.wrapping_mul(0x0100_0193);
            }
        }
        hash
    }

    pub fn encode_to_cl19(&self, cl19: &mut [i32]) -> Result<(), EagleDisaggError> {
        if cl19.len() < SAB_CL19_I32_WORDS {
            return Err(EagleDisaggError::InvalidTelemetrySlice);
        }
        cl19[0] = SAB_CL19_MAGIC as i32;
        cl19[1] = SAB_CL19_VERSION as i32;
        cl19[2] = self.eagle3_branches_m as i32;
        cl19[3] = self.eagle3_gamma as i32;
        cl19[4] = self.eagle3_alpha_q24 as i32;
        cl19[5] = self.eagle3_p_eff_q24 as i32;
        cl19[6] = self.eagle3_e_tree_q24 as i32;
        cl19[7] = self.eagle3_speedup_x100 as i32;
        cl19[8] = self.residual_max_lsb_error as i32;
        cl19[9] = self.prefill_nodes_alive as i32;
        cl19[10] = self.decode_nodes_alive as i32;
        cl19[11] = self.active_prefill_sessions as i32;
        cl19[12] = self.active_handoff_sessions as i32;
        cl19[13] = self.active_decode_sessions as i32;
        cl19[14] = self.total_kv_pages_transferred as i32;
        cl19[15] = self.total_kv_pages_lost as i32;
        cl19[16] = self.total_orphan_sessions as i32;
        cl19[17] = self.handoff_reroutes as i32;
        cl19[18] = self.last_handoff_frames as i32;
        cl19[19] = self.max_wire_frame_bytes as i32;
        cl19[20] = self.invariant_check_passed as i32;
        cl19[21] = self.epoch_id as i32;
        let checksum = Self::fnv1a_words(&cl19[0..22]);
        cl19[22] = checksum as i32;
        for slot in &mut cl19[23..SAB_CL19_I32_WORDS] {
            *slot = 0;
        }
        Ok(())
    }

    pub fn decode_from_cl19(cl19: &[i32]) -> Result<Self, EagleDisaggError> {
        if cl19.len() < SAB_CL19_I32_WORDS {
            return Err(EagleDisaggError::InvalidTelemetrySlice);
        }
        if (cl19[0] as u32) != SAB_CL19_MAGIC || (cl19[1] as u32) != SAB_CL19_VERSION {
            return Err(EagleDisaggError::TelemetryMagicMismatch);
        }
        if (cl19[22] as u32) != Self::fnv1a_words(&cl19[0..22]) {
            return Err(EagleDisaggError::TelemetryChecksumMismatch);
        }
        Ok(Self {
            eagle3_branches_m: cl19[2] as u32,
            eagle3_gamma: cl19[3] as u32,
            eagle3_alpha_q24: cl19[4] as u32,
            eagle3_p_eff_q24: cl19[5] as u32,
            eagle3_e_tree_q24: cl19[6] as u32,
            eagle3_speedup_x100: cl19[7] as u32,
            residual_max_lsb_error: cl19[8] as u32,
            prefill_nodes_alive: cl19[9] as u32,
            decode_nodes_alive: cl19[10] as u32,
            active_prefill_sessions: cl19[11] as u32,
            active_handoff_sessions: cl19[12] as u32,
            active_decode_sessions: cl19[13] as u32,
            total_kv_pages_transferred: cl19[14] as u32,
            total_kv_pages_lost: cl19[15] as u32,
            total_orphan_sessions: cl19[16] as u32,
            handoff_reroutes: cl19[17] as u32,
            last_handoff_frames: cl19[18] as u32,
            max_wire_frame_bytes: cl19[19] as u32,
            invariant_check_passed: cl19[20] as u32,
            epoch_id: cl19[21] as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sab_cl19_alignment_and_roundtrip() -> Result<(), EagleDisaggError> {
        assert!(SAB_CL19_BYTE_OFFSET.is_multiple_of(SAB_CACHE_LINE_BYTES));
        assert_eq!(SAB_CL19_I32_BASE * 4, SAB_CL19_BYTE_OFFSET);
        assert_eq!(SAB_CL19_MAGIC, 0x504D_4547);

        let sample = SabCl19Telemetry {
            eagle3_branches_m: 4,
            eagle3_gamma: 6,
            eagle3_alpha_q24: 14_092_861,
            eagle3_p_eff_q24: 16_766_221,
            eagle3_e_tree_q24: 117_209_862,
            eagle3_speedup_x100: 563,
            residual_max_lsb_error: 0,
            prefill_nodes_alive: 2,
            decode_nodes_alive: 2,
            active_prefill_sessions: 1,
            active_handoff_sessions: 1,
            active_decode_sessions: 2,
            total_kv_pages_transferred: 128,
            total_kv_pages_lost: 0,
            total_orphan_sessions: 0,
            handoff_reroutes: 1,
            last_handoff_frames: 10,
            max_wire_frame_bytes: 1_056,
            invariant_check_passed: 1,
            epoch_id: 41,
        };
        let mut words = [0i32; SAB_CL19_I32_WORDS];
        sample.encode_to_cl19(&mut words)?;
        let decoded = SabCl19Telemetry::decode_from_cl19(&words)?;
        assert_eq!(sample, decoded);

        words[22] ^= 1;
        assert_eq!(
            SabCl19Telemetry::decode_from_cl19(&words),
            Err(EagleDisaggError::TelemetryChecksumMismatch)
        );
        Ok(())
    }

    #[test]
    fn eagle_quant_envelope_q2_half_step_and_odd_boundary() -> Result<(), EagleDisaggError> {
        assert_eq!(QuantizationErrorEnvelope::check_q2_scalar(10, 14, 8)?, 4);
        assert_eq!(
            QuantizationErrorEnvelope::check_q2_scalar(10, 15, 8),
            Err(EagleDisaggError::QuantizationErrorExceeded)
        );
        assert_eq!(QuantizationErrorEnvelope::check_q2_scalar(10, 11, 3)?, 1);
        assert_eq!(
            QuantizationErrorEnvelope::check_q2_scalar(10, 12, 3),
            Err(EagleDisaggError::QuantizationErrorExceeded)
        );
        assert_eq!(
            QuantizationErrorEnvelope::check_q2_scalar(0, 0, 0),
            Err(EagleDisaggError::InvalidQuantizationParam)
        );
        Ok(())
    }

    #[test]
    fn eagle_quant_envelope_kdim_q824_and_overflow_rejection() -> Result<(), EagleDisaggError> {
        let one = Q24_ONE as u64;
        let env = QuantizationErrorEnvelope::new(16, 64, one, one)?;
        let expected = 64u128 * ((1u128 << 23) + 1);
        assert_eq!(env.worst_case_kdim_q24, expected);
        env.verify_kdim_q824_error(expected)?;
        assert_eq!(
            env.verify_kdim_q824_error(expected + 1),
            Err(EagleDisaggError::QuantizationErrorExceeded)
        );
        assert_eq!(
            QuantizationErrorEnvelope::compute_kdim_q824_bound(u64::MAX, u64::MAX, u64::MAX),
            Err(EagleDisaggError::ArithmeticOverflow)
        );
        Ok(())
    }

    #[test]
    fn eagle_quant_envelope_s72_pre_div_and_limb_guard() -> Result<(), EagleDisaggError> {
        let max_s72 = [0x00FF_FFFF, 0x00FF_FFFF, 0x00FF_FFFF];
        let (sn, sd, shift) = QuantizationErrorEnvelope::s72_normalize_pre_div(max_s72, [10, 0, 0])?;
        assert_eq!(shift, 9);
        assert!(sn < (1u128 << 63));
        assert!(sd < (1u128 << 63));
        assert_eq!(
            QuantizationErrorEnvelope::s72_normalize_pre_div([0x0100_0000, 0, 0], [1, 0, 0]),
            Err(EagleDisaggError::InvalidQuantizationParam)
        );
        Ok(())
    }

    #[test]
    fn eagle_checked_q24_div_rejects_zero_and_u64_truncation() -> Result<(), EagleDisaggError> {
        assert_eq!(
            QuantizationErrorEnvelope::checked_q24_div(100, 0),
            Err(EagleDisaggError::DivisionByZero)
        );
        assert_eq!(
            QuantizationErrorEnvelope::checked_q24_div(u64::MAX, 1),
            Err(EagleDisaggError::ArithmeticOverflow)
        );
        let q = QuantizationErrorEnvelope::checked_q24_div(117_209_862, 20_803_750)?;
        assert_eq!(q, 94_524_072);
        assert_eq!(q, eagle3_tree_verifier::q24_div(117_209_862, 20_803_750)?);
        Ok(())
    }

    #[test]
    fn eagle_s72_checked_signed_div_no_signed_overflow() -> Result<(), EagleDisaggError> {
        let (pos, sh_pos) =
            QuantizationErrorEnvelope::s72_checked_signed_div([200, 0, 0], [50, 0, 0], false)?;
        assert_eq!((pos, sh_pos), (4, 0));
        let (neg, sh_neg) =
            QuantizationErrorEnvelope::s72_checked_signed_div([200, 0, 0], [50, 0, 0], true)?;
        assert_eq!((neg, sh_neg), (-4, 0));
        assert_eq!(
            QuantizationErrorEnvelope::s72_checked_signed_div([10, 0, 0], [0, 0, 0], false),
            Err(EagleDisaggError::DivisionByZero)
        );
        assert_eq!(
            QuantizationErrorEnvelope::s72_checked_signed_div(
                [0x00FF_FFFF, 0x00FF_FFFF, 0x00FF_FFFF],
                [1, 0, 0],
                true,
            ),
            Err(EagleDisaggError::DivisionByZero)
        );
        assert_eq!(
            QuantizationErrorEnvelope::s72_checked_signed_div(
                [0, 0, 0x0000_8000],
                [1, 0, 0],
                false,
            ),
            Err(EagleDisaggError::DivisionByZero)
        );
        Ok(())
    }
}

pub const Q24_SHIFT: u32 = pm_mla_latent::Q824_SHIFT;
pub const Q24_ONE: u128 = pm_mla_latent::Q824_ONE;

fn map_mla_err(err: pm_mla_latent::MlaLatentError) -> EagleDisaggError {
    match err {
        pm_mla_latent::MlaLatentError::QuantizationErrorExceeded => {
            EagleDisaggError::QuantizationErrorExceeded
        }
        pm_mla_latent::MlaLatentError::Overflow => EagleDisaggError::ArithmeticOverflow,
        _ => EagleDisaggError::InvalidQuantizationParam,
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

impl QuantizationErrorEnvelope {
    pub fn new(
        step_s: u64,
        dim_k: u64,
        s_x_q24: u64,
        w_max_q24: u64,
    ) -> Result<Self, EagleDisaggError> {
        let inner = pm_mla_latent::QuantizationErrorEnvelope::new(step_s, dim_k, s_x_q24, w_max_q24)
            .map_err(map_mla_err)?;
        Ok(Self {
            step_s: inner.step_s,
            dim_k: inner.dim_k,
            s_x_q24: inner.s_x_q24,
            w_max_q24: inner.w_max_q24,
            max_q2_abs_err: inner.max_q2_abs_err,
            worst_case_kdim_q24: inner.worst_case_kdim_q24,
        })
    }

    pub fn check_q2_scalar(x: i64, deq: i64, step_s: u64) -> Result<u64, EagleDisaggError> {
        pm_mla_latent::QuantizationErrorEnvelope::check_q2_scalar(x, deq, step_s)
            .map_err(map_mla_err)
    }

    pub fn compute_kdim_q824_bound(
        dim_k: u64,
        s_x_q24: u64,
        w_max_q24: u64,
    ) -> Result<u128, EagleDisaggError> {
        pm_mla_latent::QuantizationErrorEnvelope::compute_kdim_q824_bound(dim_k, s_x_q24, w_max_q24)
            .map_err(map_mla_err)
    }

    pub fn verify_kdim_q824_error(&self, observed_err_q24: u128) -> Result<(), EagleDisaggError> {
        if observed_err_q24 > self.worst_case_kdim_q24 {
            return Err(EagleDisaggError::QuantizationErrorExceeded);
        }
        Ok(())
    }

    pub const fn s72_shr1(v: [u32; 3]) -> [u32; 3] {
        pm_mla_latent::QuantizationErrorEnvelope::s72_shr1(v)
    }

    pub fn s72_normalize_pre_div(
        num: [u32; 3],
        den: [u32; 3],
    ) -> Result<(u128, u128, u32), EagleDisaggError> {
        pm_mla_latent::QuantizationErrorEnvelope::s72_normalize_pre_div(num, den)
            .map_err(map_mla_err)
    }

    pub fn checked_q24_div(num: u64, den: u64) -> Result<u64, EagleDisaggError> {
        if den == 0 {
            return Err(EagleDisaggError::DivisionByZero);
        }
        let scaled = (u128::from(num) << Q24_SHIFT) / u128::from(den);
        u64::try_from(scaled).map_err(|_| EagleDisaggError::ArithmeticOverflow)
    }

    pub fn s72_checked_signed_div(
        num_mag: [u32; 3],
        den_mag: [u32; 3],
        negative: bool,
    ) -> Result<(i64, u32), EagleDisaggError> {
        let (shifted_num, shifted_den, shift) = Self::s72_normalize_pre_div(num_mag, den_mag)?;
        if shifted_den == 0 {
            return Err(EagleDisaggError::DivisionByZero);
        }
        let q = shifted_num / shifted_den;
        if q >= (1u128 << 63) {
            return Err(EagleDisaggError::ArithmeticOverflow);
        }
        let signed = if negative { -(q as i64) } else { q as i64 };
        Ok((signed, shift))
    }
}