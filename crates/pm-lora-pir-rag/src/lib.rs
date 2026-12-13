#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod lora_mpc_adapter;
pub mod opfs_dpf_pir_rag;
pub mod wire_lora_pir;

pub const SAB_TOTAL_BYTES: usize = pm_abi::SAB_TOTAL_BYTES;
pub const SAB_CACHE_LINE_BYTES: usize = pm_abi::CACHE_LINE_BYTES;
pub const SAB_CL24_BYTE_OFFSET: usize = 3_072;
pub const SAB_CL24_I32_BASE: usize = 768;
pub const SAB_CL24_I32_WORDS: usize = 32;
pub const SAB_CL24_MAGIC: u32 = 0x504D_4C50;
pub const SAB_CL24_VERSION: u32 = 1;

pub const WIRE_HEADER_BYTES: usize = pm_abi::WIRE_HEADER_BYTES;
pub const WIRE_MAX_PAYLOAD_BYTES: usize = pm_abi::WIRE_MAX_PAYLOAD_BYTES;
pub const WIRE_MAX_FRAME_BYTES: usize = pm_abi::WIRE_MAX_PACKET_BYTES;
pub const IPV6_MIN_MTU_BYTES: usize = pm_abi::WIRE_IPV6_MIN_MTU_BYTES;
pub const WIRE_KIND_EXTENSION: u8 = 14;
pub const WIRE_SUBKIND_LORA_PIR_RAG: u8 = 0x0A;

pub const LORA_RANK: usize = 16;
pub const Q824_FRAC_BITS: u32 = 24;
pub const Q824_ONE: i64 = 1i64 << Q824_FRAC_BITS;
pub const PIR_MAX_SHARDS: usize = 64;
pub const PIR_VECTOR_DIM: usize = 16;

const _: () = {
    assert!(SAB_TOTAL_BYTES == 5_115_904);
    assert!(SAB_CACHE_LINE_BYTES == 128);
    assert!(SAB_CL24_BYTE_OFFSET == 24 * SAB_CACHE_LINE_BYTES);
    assert!(SAB_CL24_I32_BASE * 4 == SAB_CL24_BYTE_OFFSET);
    assert!(SAB_CL24_I32_WORDS * 4 == SAB_CACHE_LINE_BYTES);
    assert!(WIRE_HEADER_BYTES == 32);
    assert!(WIRE_MAX_PAYLOAD_BYTES == 1_120);
    assert!(WIRE_MAX_FRAME_BYTES == 1_152);
    assert!(WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES);
    assert!(LORA_RANK == 16);
    assert!(Q824_ONE == 16_777_216);
    assert!(PIR_MAX_SHARDS == 64);
    assert!(PIR_VECTOR_DIM == 16);
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoraPirError {
    InvalidDimension,
    InvalidRank,
    InvalidPartyId,
    InvalidShardCount,
    ShardIndexOutOfBounds,
    DomainOutOfRange,
    NonCanonicalFieldElement,
    InvalidLutIndex,
    ShareLengthMismatch,
    EpochMismatch,
    ZeroMaxNorm,
    ArithmeticOverflow,
    BaseWeightDigestMismatch,
    PayloadExceedsMtu,
    InvalidWireHeader,
    InvalidTelemetrySlice,
    TelemetryMagicMismatch,
    TelemetryChecksumMismatch,
    MpcFssFailure,
    TernaryKvFailure,
    VerificationFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SabCl24Telemetry {
    pub lora_rank: u32,
    pub lora_in_dim: u32,
    pub lora_out_dim: u32,
    pub lora_epoch: u32,
    pub frozen_base_digest_w0: u32,
    pub frozen_base_digest_w1: u32,
    pub frozen_base_invariant_flag: u32,
    pub mpc_peer_count: u32,
    pub mpc_byzantine_clipped: u32,
    pub mpc_norm_cap_q824_hi: u32,
    pub pir_shard_count: u32,
    pub pir_vector_dim: u32,
    pub pir_shards_scanned_last: u32,
    pub pir_index_blind_flag: u32,
    pub last_wire_frame_bytes: u32,
    pub wire_kind: u32,
    pub wire_subkind: u32,
    pub invariant_check_passed: u32,
    pub rag_dot_score_lo: u32,
    pub epoch_id: u32,
}

impl SabCl24Telemetry {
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

    pub fn encode_to_cl24(&self, cl24: &mut [i32]) -> Result<(), LoraPirError> {
        if cl24.len() < SAB_CL24_I32_WORDS {
            return Err(LoraPirError::InvalidTelemetrySlice);
        }
        cl24[0] = SAB_CL24_MAGIC as i32;
        cl24[1] = SAB_CL24_VERSION as i32;
        cl24[2] = self.lora_rank as i32;
        cl24[3] = self.lora_in_dim as i32;
        cl24[4] = self.lora_out_dim as i32;
        cl24[5] = self.lora_epoch as i32;
        cl24[6] = self.frozen_base_digest_w0 as i32;
        cl24[7] = self.frozen_base_digest_w1 as i32;
        cl24[8] = self.frozen_base_invariant_flag as i32;
        cl24[9] = self.mpc_peer_count as i32;
        cl24[10] = self.mpc_byzantine_clipped as i32;
        cl24[11] = self.mpc_norm_cap_q824_hi as i32;
        cl24[12] = self.pir_shard_count as i32;
        cl24[13] = self.pir_vector_dim as i32;
        cl24[14] = self.pir_shards_scanned_last as i32;
        cl24[15] = self.pir_index_blind_flag as i32;
        cl24[16] = self.last_wire_frame_bytes as i32;
        cl24[17] = self.wire_kind as i32;
        cl24[18] = self.wire_subkind as i32;
        cl24[19] = self.invariant_check_passed as i32;
        cl24[20] = self.rag_dot_score_lo as i32;
        cl24[21] = self.epoch_id as i32;
        let checksum = Self::fnv1a_words(&cl24[0..22]);
        cl24[22] = checksum as i32;
        for slot in &mut cl24[23..SAB_CL24_I32_WORDS] {
            *slot = 0;
        }
        Ok(())
    }

    pub fn decode_from_cl24(cl24: &[i32]) -> Result<Self, LoraPirError> {
        if cl24.len() < SAB_CL24_I32_WORDS {
            return Err(LoraPirError::InvalidTelemetrySlice);
        }
        if (cl24[0] as u32) != SAB_CL24_MAGIC || (cl24[1] as u32) != SAB_CL24_VERSION {
            return Err(LoraPirError::TelemetryMagicMismatch);
        }
        if (cl24[22] as u32) != Self::fnv1a_words(&cl24[0..22]) {
            return Err(LoraPirError::TelemetryChecksumMismatch);
        }
        Ok(Self {
            lora_rank: cl24[2] as u32,
            lora_in_dim: cl24[3] as u32,
            lora_out_dim: cl24[4] as u32,
            lora_epoch: cl24[5] as u32,
            frozen_base_digest_w0: cl24[6] as u32,
            frozen_base_digest_w1: cl24[7] as u32,
            frozen_base_invariant_flag: cl24[8] as u32,
            mpc_peer_count: cl24[9] as u32,
            mpc_byzantine_clipped: cl24[10] as u32,
            mpc_norm_cap_q824_hi: cl24[11] as u32,
            pir_shard_count: cl24[12] as u32,
            pir_vector_dim: cl24[13] as u32,
            pir_shards_scanned_last: cl24[14] as u32,
            pir_index_blind_flag: cl24[15] as u32,
            last_wire_frame_bytes: cl24[16] as u32,
            wire_kind: cl24[17] as u32,
            wire_subkind: cl24[18] as u32,
            invariant_check_passed: cl24[19] as u32,
            rag_dot_score_lo: cl24[20] as u32,
            epoch_id: cl24[21] as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sab_cl24_alignment_and_roundtrip() -> Result<(), LoraPirError> {
        const { assert!(SAB_CL24_BYTE_OFFSET.is_multiple_of(SAB_CACHE_LINE_BYTES)); }
        const { assert!(SAB_CL24_I32_BASE * 4 == SAB_CL24_BYTE_OFFSET); }
        const { assert!(SAB_CL24_MAGIC == 0x504D_4C50); }
        const { assert!(WIRE_KIND_EXTENSION == 14); }
        const { assert!(WIRE_SUBKIND_LORA_PIR_RAG == 0x0A); }
        const { assert!(WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES); }

        let sample = SabCl24Telemetry {
            lora_rank: 16,
            lora_in_dim: 32,
            lora_out_dim: 16,
            lora_epoch: 47,
            frozen_base_digest_w0: 0x1122_3344,
            frozen_base_digest_w1: 0x5566_7788,
            frozen_base_invariant_flag: 1,
            mpc_peer_count: 4,
            mpc_byzantine_clipped: 1,
            mpc_norm_cap_q824_hi: 16,
            pir_shard_count: 64,
            pir_vector_dim: 16,
            pir_shards_scanned_last: 64,
            pir_index_blind_flag: 1,
            last_wire_frame_bytes: 160,
            wire_kind: 14,
            wire_subkind: 0x0A,
            invariant_check_passed: 1,
            rag_dot_score_lo: 0x00AB_CDEF,
            epoch_id: 47,
        };

        let mut buf = [9i32; SAB_CL24_I32_WORDS];
        sample.encode_to_cl24(&mut buf)?;
        for &slot in &buf[23..SAB_CL24_I32_WORDS] {
            assert_eq!(slot, 0);
        }
        let decoded = SabCl24Telemetry::decode_from_cl24(&buf)?;
        assert_eq!(sample, decoded);

        let mut short_buf = [0i32; SAB_CL24_I32_WORDS - 1];
        assert_eq!(
            sample.encode_to_cl24(&mut short_buf),
            Err(LoraPirError::InvalidTelemetrySlice)
        );
        assert_eq!(
            SabCl24Telemetry::decode_from_cl24(&short_buf),
            Err(LoraPirError::InvalidTelemetrySlice)
        );

        let mut bad_magic = buf;
        bad_magic[0] ^= 1;
        assert_eq!(
            SabCl24Telemetry::decode_from_cl24(&bad_magic),
            Err(LoraPirError::TelemetryMagicMismatch)
        );

        let mut bad_ver = buf;
        bad_ver[1] = 2;
        assert_eq!(
            SabCl24Telemetry::decode_from_cl24(&bad_ver),
            Err(LoraPirError::TelemetryMagicMismatch)
        );

        buf[22] ^= 1;
        assert_eq!(
            SabCl24Telemetry::decode_from_cl24(&buf),
            Err(LoraPirError::TelemetryChecksumMismatch)
        );
        Ok(())
    }
}
