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
}