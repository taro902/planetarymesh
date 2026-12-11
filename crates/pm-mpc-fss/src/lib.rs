#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod dcf_comparison_tree;
pub mod dealerless_silent_ot;
pub mod nonlinear_spline_1rtt;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_fss_dcf_bounds.rs"]
mod kani_proofs;

pub const SAB_TOTAL_BYTES: usize = 5_115_904;
pub const SAB_CACHE_LINE_BYTES: usize = 128;
pub const SAB_CL20_BYTE_OFFSET: usize = 2_560;
pub const SAB_CL20_I32_BASE: usize = 640;
pub const SAB_CL20_I32_WORDS: usize = 32;
pub const SAB_CL20_MAGIC: u32 = 0x504D_4653;
pub const SAB_CL20_VERSION: u32 = 1;

pub const WIRE_HEADER_BYTES: usize = 32;
pub const WIRE_MAX_PAYLOAD_BYTES: usize = 1_120;
pub const WIRE_MAX_FRAME_BYTES: usize = 1_152;
pub const IPV6_MIN_MTU_BYTES: usize = 1_280;
pub const WIRE_KIND_EXTENSION: u8 = 14;
pub const WIRE_SUBKIND_FSS_SILENT_OT: u8 = 0x08;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpcFssError {
    DomainOutOfRange,
    NonCanonicalFieldElement,
    InvalidPartyId,
    InvalidSplineSpec,
    SpdzMacVerificationFailed,
    SilentOtAuditFailed,
    InvalidBatchSize,
    PayloadExceedsMtu,
    InvalidWireHeader,
    InvalidTelemetrySlice,
    TelemetryMagicMismatch,
    TelemetryChecksumMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SabCl20Telemetry {
    pub dcf_depth: u32,
    pub dcf_domain_size: u32,
    pub online_rtt_count: u32,
    pub rtt_reduction_factor: u32,
    pub silu_evals: u32,
    pub rsqrt_evals: u32,
    pub exp_evals: u32,
    pub topk_evals: u32,
    pub spdz_mac_checks_passed: u32,
    pub spdz_mac_failures: u32,
    pub silent_ot_base_count: u32,
    pub silent_ot_expanded_count: u32,
    pub dealerless_audit_passed: u32,
    pub dealer_trusted_flag: u32,
    pub last_wire_frame_bytes: u32,
    pub audit_digest_w0: u32,
    pub audit_digest_w1: u32,
    pub audit_digest_w2: u32,
    pub audit_digest_w3: u32,
    pub epoch_id: u32,
}

impl SabCl20Telemetry {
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

    pub fn encode_to_cl20(&self, cl20: &mut [i32]) -> Result<(), MpcFssError> {
        if cl20.len() < SAB_CL20_I32_WORDS {
            return Err(MpcFssError::InvalidTelemetrySlice);
        }
        cl20[0] = SAB_CL20_MAGIC as i32;
        cl20[1] = SAB_CL20_VERSION as i32;
        cl20[2] = self.dcf_depth as i32;
        cl20[3] = self.dcf_domain_size as i32;
        cl20[4] = self.online_rtt_count as i32;
        cl20[5] = self.rtt_reduction_factor as i32;
        cl20[6] = self.silu_evals as i32;
        cl20[7] = self.rsqrt_evals as i32;
        cl20[8] = self.exp_evals as i32;
        cl20[9] = self.topk_evals as i32;
        cl20[10] = self.spdz_mac_checks_passed as i32;
        cl20[11] = self.spdz_mac_failures as i32;
        cl20[12] = self.silent_ot_base_count as i32;
        cl20[13] = self.silent_ot_expanded_count as i32;
        cl20[14] = self.dealerless_audit_passed as i32;
        cl20[15] = self.dealer_trusted_flag as i32;
        cl20[16] = self.last_wire_frame_bytes as i32;
        cl20[17] = self.audit_digest_w0 as i32;
        cl20[18] = self.audit_digest_w1 as i32;
        cl20[19] = self.audit_digest_w2 as i32;
        cl20[20] = self.audit_digest_w3 as i32;
        cl20[21] = self.epoch_id as i32;
        let checksum = Self::fnv1a_words(&cl20[0..22]);
        cl20[22] = checksum as i32;
        for slot in &mut cl20[23..SAB_CL20_I32_WORDS] {
            *slot = 0;
        }
        Ok(())
    }

    pub fn decode_from_cl20(cl20: &[i32]) -> Result<Self, MpcFssError> {
        if cl20.len() < SAB_CL20_I32_WORDS {
            return Err(MpcFssError::InvalidTelemetrySlice);
        }
        if (cl20[0] as u32) != SAB_CL20_MAGIC || (cl20[1] as u32) != SAB_CL20_VERSION {
            return Err(MpcFssError::TelemetryMagicMismatch);
        }
        if (cl20[22] as u32) != Self::fnv1a_words(&cl20[0..22]) {
            return Err(MpcFssError::TelemetryChecksumMismatch);
        }
        Ok(Self {
            dcf_depth: cl20[2] as u32,
            dcf_domain_size: cl20[3] as u32,
            online_rtt_count: cl20[4] as u32,
            rtt_reduction_factor: cl20[5] as u32,
            silu_evals: cl20[6] as u32,
            rsqrt_evals: cl20[7] as u32,
            exp_evals: cl20[8] as u32,
            topk_evals: cl20[9] as u32,
            spdz_mac_checks_passed: cl20[10] as u32,
            spdz_mac_failures: cl20[11] as u32,
            silent_ot_base_count: cl20[12] as u32,
            silent_ot_expanded_count: cl20[13] as u32,
            dealerless_audit_passed: cl20[14] as u32,
            dealer_trusted_flag: cl20[15] as u32,
            last_wire_frame_bytes: cl20[16] as u32,
            audit_digest_w0: cl20[17] as u32,
            audit_digest_w1: cl20[18] as u32,
            audit_digest_w2: cl20[19] as u32,
            audit_digest_w3: cl20[20] as u32,
            epoch_id: cl20[21] as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sab_cl20_alignment_and_roundtrip() -> Result<(), MpcFssError> {
        assert!(SAB_CL20_BYTE_OFFSET.is_multiple_of(SAB_CACHE_LINE_BYTES));
        assert_eq!(SAB_CL20_I32_BASE * 4, SAB_CL20_BYTE_OFFSET);
        assert_eq!(SAB_CL20_MAGIC, 0x504D_4653);
        assert_eq!(WIRE_HEADER_BYTES + WIRE_MAX_PAYLOAD_BYTES, WIRE_MAX_FRAME_BYTES);
        const { assert!(WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES); }

        let sample = SabCl20Telemetry {
            dcf_depth: 14,
            dcf_domain_size: 16_384,
            online_rtt_count: 1,
            rtt_reduction_factor: 16,
            silu_evals: 64,
            rsqrt_evals: 32,
            exp_evals: 64,
            topk_evals: 16,
            spdz_mac_checks_passed: 176,
            spdz_mac_failures: 0,
            silent_ot_base_count: 128,
            silent_ot_expanded_count: 4_096,
            dealerless_audit_passed: 1,
            dealer_trusted_flag: 0,
            last_wire_frame_bytes: 208,
            audit_digest_w0: 0xAA11_BB22,
            audit_digest_w1: 0xCC33_DD44,
            audit_digest_w2: 0xEE55_FF66,
            audit_digest_w3: 0x7788_9900,
            epoch_id: 42,
        };
        let mut buf = [0i32; SAB_CL20_I32_WORDS];
        sample.encode_to_cl20(&mut buf)?;
        let decoded = SabCl20Telemetry::decode_from_cl20(&buf)?;
        assert_eq!(sample, decoded);

        buf[22] ^= 1;
        assert_eq!(
            SabCl20Telemetry::decode_from_cl20(&buf),
            Err(MpcFssError::TelemetryChecksumMismatch)
        );
        Ok(())
    }
}