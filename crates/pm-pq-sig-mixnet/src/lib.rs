#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod loopix_poisson_mix;
pub mod pq_consensus_sig;

pub const SAB_TOTAL_BYTES: usize = 5_115_904;
pub const SAB_CACHE_LINE_BYTES: usize = 128;
pub const SAB_CL21_BYTE_OFFSET: usize = 2_688;
pub const SAB_CL21_I32_BASE: usize = 672;
pub const SAB_CL21_I32_WORDS: usize = 32;
pub const SAB_CL21_MAGIC: u32 = 0x504D_4453;
pub const SAB_CL21_VERSION: u32 = 1;

pub const WIRE_HEADER_BYTES: usize = 32;
pub const WIRE_MAX_PAYLOAD_BYTES: usize = 1_120;
pub const WIRE_MAX_FRAME_BYTES: usize = 1_152;
pub const IPV6_MIN_MTU_BYTES: usize = 1_280;
pub const WIRE_KIND_EXTENSION: u8 = 14;
pub const WIRE_SUBKIND_PQ_SIG_LOOPIX: u8 = 0x09;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PqSigMixnetError {
    InvalidSignatureLength,
    InvalidContextLength,
    InvalidQuorumThreshold,
    DuplicateValidatorVote,
    InvalidPoissonRate,
    InvalidUniformSample,
    MixBufferFull,
    PayloadExceedsMtu,
    InvalidWireHeader,
    FragmentSequenceMismatch,
    InvalidTelemetrySlice,
    TelemetryMagicMismatch,
    TelemetryChecksumMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SabCl21Telemetry {
    pub mldsa65_verified_count: u32,
    pub slhdsa128s_verified_count: u32,
    pub dual_pq_quorum_commits: u32,
    pub sig_verify_failures: u32,
    pub loopix_real_emitted: u32,
    pub loopix_drop_chaff_emitted: u32,
    pub loopix_loop_chaff_emitted: u32,
    pub loopix_loops_returned: u32,
    pub loopix_mix_queue_depth: u32,
    pub loopix_mean_delay_ms: u32,
    pub loopix_lambda_total_q24: u32,
    pub loopix_mu_mix_q24: u32,
    pub loopix_trickle_alarm: u32,
    pub fixed_wire_frame_bytes: u32,
    pub mldsa_q_modulus: u32,
    pub mldsa_zeta_root: u32,
    pub slhdsa_sig_bytes: u32,
    pub active_validators: u32,
    pub quorum_threshold: u32,
    pub epoch_id: u32,
}

impl SabCl21Telemetry {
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

    pub fn encode_to_cl21(&self, cl21: &mut [i32]) -> Result<(), PqSigMixnetError> {
        if cl21.len() < SAB_CL21_I32_WORDS {
            return Err(PqSigMixnetError::InvalidTelemetrySlice);
        }
        cl21[0] = SAB_CL21_MAGIC as i32;
        cl21[1] = SAB_CL21_VERSION as i32;
        cl21[2] = self.mldsa65_verified_count as i32;
        cl21[3] = self.slhdsa128s_verified_count as i32;
        cl21[4] = self.dual_pq_quorum_commits as i32;
        cl21[5] = self.sig_verify_failures as i32;
        cl21[6] = self.loopix_real_emitted as i32;
        cl21[7] = self.loopix_drop_chaff_emitted as i32;
        cl21[8] = self.loopix_loop_chaff_emitted as i32;
        cl21[9] = self.loopix_loops_returned as i32;
        cl21[10] = self.loopix_mix_queue_depth as i32;
        cl21[11] = self.loopix_mean_delay_ms as i32;
        cl21[12] = self.loopix_lambda_total_q24 as i32;
        cl21[13] = self.loopix_mu_mix_q24 as i32;
        cl21[14] = self.loopix_trickle_alarm as i32;
        cl21[15] = self.fixed_wire_frame_bytes as i32;
        cl21[16] = self.mldsa_q_modulus as i32;
        cl21[17] = self.mldsa_zeta_root as i32;
        cl21[18] = self.slhdsa_sig_bytes as i32;
        cl21[19] = self.active_validators as i32;
        cl21[20] = self.quorum_threshold as i32;
        cl21[21] = self.epoch_id as i32;
        let checksum = Self::fnv1a_words(&cl21[0..22]);
        cl21[22] = checksum as i32;
        for slot in &mut cl21[23..SAB_CL21_I32_WORDS] {
            *slot = 0;
        }
        Ok(())
    }

    pub fn decode_from_cl21(cl21: &[i32]) -> Result<Self, PqSigMixnetError> {
        if cl21.len() < SAB_CL21_I32_WORDS {
            return Err(PqSigMixnetError::InvalidTelemetrySlice);
        }
        if (cl21[0] as u32) != SAB_CL21_MAGIC || (cl21[1] as u32) != SAB_CL21_VERSION {
            return Err(PqSigMixnetError::TelemetryMagicMismatch);
        }
        if (cl21[22] as u32) != Self::fnv1a_words(&cl21[0..22]) {
            return Err(PqSigMixnetError::TelemetryChecksumMismatch);
        }
        Ok(Self {
            mldsa65_verified_count: cl21[2] as u32,
            slhdsa128s_verified_count: cl21[3] as u32,
            dual_pq_quorum_commits: cl21[4] as u32,
            sig_verify_failures: cl21[5] as u32,
            loopix_real_emitted: cl21[6] as u32,
            loopix_drop_chaff_emitted: cl21[7] as u32,
            loopix_loop_chaff_emitted: cl21[8] as u32,
            loopix_loops_returned: cl21[9] as u32,
            loopix_mix_queue_depth: cl21[10] as u32,
            loopix_mean_delay_ms: cl21[11] as u32,
            loopix_lambda_total_q24: cl21[12] as u32,
            loopix_mu_mix_q24: cl21[13] as u32,
            loopix_trickle_alarm: cl21[14] as u32,
            fixed_wire_frame_bytes: cl21[15] as u32,
            mldsa_q_modulus: cl21[16] as u32,
            mldsa_zeta_root: cl21[17] as u32,
            slhdsa_sig_bytes: cl21[18] as u32,
            active_validators: cl21[19] as u32,
            quorum_threshold: cl21[20] as u32,
            epoch_id: cl21[21] as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sab_cl21_alignment_and_roundtrip() -> Result<(), PqSigMixnetError> {
        assert!(SAB_CL21_BYTE_OFFSET.is_multiple_of(SAB_CACHE_LINE_BYTES));
        assert_eq!(SAB_CL21_I32_BASE * 4, SAB_CL21_BYTE_OFFSET);
        assert_eq!(SAB_CL21_MAGIC, 0x504D_4453);
        const { assert!(WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES); }

        let sample = SabCl21Telemetry {
            mldsa65_verified_count: 120,
            slhdsa128s_verified_count: 4,
            dual_pq_quorum_commits: 4,
            sig_verify_failures: 0,
            loopix_real_emitted: 64,
            loopix_drop_chaff_emitted: 32,
            loopix_loop_chaff_emitted: 32,
            loopix_loops_returned: 32,
            loopix_mix_queue_depth: 5,
            loopix_mean_delay_ms: 42,
            loopix_lambda_total_q24: 16_777_216,
            loopix_mu_mix_q24: 33_554_432,
            loopix_trickle_alarm: 0,
            fixed_wire_frame_bytes: 1_088,
            mldsa_q_modulus: 8_380_417,
            mldsa_zeta_root: 1_753,
            slhdsa_sig_bytes: 7_856,
            active_validators: 7,
            quorum_threshold: 5,
            epoch_id: 43,
        };
        let mut buf = [0i32; SAB_CL21_I32_WORDS];
        sample.encode_to_cl21(&mut buf)?;
        let decoded = SabCl21Telemetry::decode_from_cl21(&buf)?;
        assert_eq!(sample, decoded);

        buf[22] ^= 1;
        assert_eq!(
            SabCl21Telemetry::decode_from_cl21(&buf),
            Err(PqSigMixnetError::TelemetryChecksumMismatch)
        );
        Ok(())
    }
}