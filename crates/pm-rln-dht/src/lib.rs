#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod pq_kademlia_table;
pub mod wire_dht_rln;
pub mod zk_rln_nullifier;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_rln_and_kademlia.rs"]
mod kani_proofs;

pub const SAB_TOTAL_BYTES: usize = 5_115_904;
pub const SAB_CACHE_LINE_BYTES: usize = 128;
pub const SAB_CL22_BYTE_OFFSET: usize = 2_816;
pub const SAB_CL22_I32_BASE: usize = 704;
pub const SAB_CL22_I32_WORDS: usize = 32;
pub const SAB_CL22_MAGIC: u32 = 0x504D_524C;
pub const SAB_CL22_VERSION: u32 = 1;

pub const WIRE_HEADER_BYTES: usize = 32;
pub const WIRE_MAX_PAYLOAD_BYTES: usize = 1_120;
pub const WIRE_MAX_FRAME_BYTES: usize = 1_152;
pub const IPV6_MIN_MTU_BYTES: usize = 1_280;
pub const WIRE_KIND_CONSENSUS_PROOF: u8 = 10;
pub const WIRE_SUBKIND_ZK_RLN_DHT: u8 = 0x06;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RlnDhtError {
    InvalidPublicKeyLength,
    SelfPeerNotAllowed,
    PeerSlashed,
    InvalidSecretElement,
    NonCanonicalFieldElement,
    ZeroDenominator,
    EpochMismatch,
    NullifierMismatch,
    IdenticalSignalNotSlashable,
    CommitmentVerificationFailed,
    PayloadExceedsMtu,
    InvalidWireHeader,
    InvalidTelemetrySlice,
    TelemetryMagicMismatch,
    TelemetryChecksumMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SabCl22Telemetry {
    pub kad_k_bucket_size: u32,
    pub kad_alpha_parallel: u32,
    pub kad_active_peers: u32,
    pub kad_non_empty_buckets: u32,
    pub kad_lookup_hops_last: u32,
    pub kad_spof_rendezvous_bypassed: u32,
    pub rln_current_epoch: u32,
    pub rln_signals_accepted: u32,
    pub rln_replays_ignored: u32,
    pub rln_sybils_slashed: u32,
    pub rln_secrets_recovered: u32,
    pub rln_pruned_bucket_entries: u32,
    pub rln_banlist_size: u32,
    pub last_wire_frame_bytes: u32,
    pub wire_kind: u32,
    pub wire_subkind: u32,
    pub invariant_check_passed: u32,
    pub mldsa_id_bound_flag: u32,
    pub active_slashed_flag: u32,
    pub epoch_id: u32,
}

impl SabCl22Telemetry {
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

    pub fn encode_to_cl22(&self, cl22: &mut [i32]) -> Result<(), RlnDhtError> {
        if cl22.len() < SAB_CL22_I32_WORDS {
            return Err(RlnDhtError::InvalidTelemetrySlice);
        }
        cl22[0] = SAB_CL22_MAGIC as i32;
        cl22[1] = SAB_CL22_VERSION as i32;
        cl22[2] = self.kad_k_bucket_size as i32;
        cl22[3] = self.kad_alpha_parallel as i32;
        cl22[4] = self.kad_active_peers as i32;
        cl22[5] = self.kad_non_empty_buckets as i32;
        cl22[6] = self.kad_lookup_hops_last as i32;
        cl22[7] = self.kad_spof_rendezvous_bypassed as i32;
        cl22[8] = self.rln_current_epoch as i32;
        cl22[9] = self.rln_signals_accepted as i32;
        cl22[10] = self.rln_replays_ignored as i32;
        cl22[11] = self.rln_sybils_slashed as i32;
        cl22[12] = self.rln_secrets_recovered as i32;
        cl22[13] = self.rln_pruned_bucket_entries as i32;
        cl22[14] = self.rln_banlist_size as i32;
        cl22[15] = self.last_wire_frame_bytes as i32;
        cl22[16] = self.wire_kind as i32;
        cl22[17] = self.wire_subkind as i32;
        cl22[18] = self.invariant_check_passed as i32;
        cl22[19] = self.mldsa_id_bound_flag as i32;
        cl22[20] = self.active_slashed_flag as i32;
        cl22[21] = self.epoch_id as i32;
        let checksum = Self::fnv1a_words(&cl22[0..22]);
        cl22[22] = checksum as i32;
        for slot in &mut cl22[23..SAB_CL22_I32_WORDS] {
            *slot = 0;
        }
        Ok(())
    }

    pub fn decode_from_cl22(cl22: &[i32]) -> Result<Self, RlnDhtError> {
        if cl22.len() < SAB_CL22_I32_WORDS {
            return Err(RlnDhtError::InvalidTelemetrySlice);
        }
        if (cl22[0] as u32) != SAB_CL22_MAGIC || (cl22[1] as u32) != SAB_CL22_VERSION {
            return Err(RlnDhtError::TelemetryMagicMismatch);
        }
        if (cl22[22] as u32) != Self::fnv1a_words(&cl22[0..22]) {
            return Err(RlnDhtError::TelemetryChecksumMismatch);
        }
        Ok(Self {
            kad_k_bucket_size: cl22[2] as u32,
            kad_alpha_parallel: cl22[3] as u32,
            kad_active_peers: cl22[4] as u32,
            kad_non_empty_buckets: cl22[5] as u32,
            kad_lookup_hops_last: cl22[6] as u32,
            kad_spof_rendezvous_bypassed: cl22[7] as u32,
            rln_current_epoch: cl22[8] as u32,
            rln_signals_accepted: cl22[9] as u32,
            rln_replays_ignored: cl22[10] as u32,
            rln_sybils_slashed: cl22[11] as u32,
            rln_secrets_recovered: cl22[12] as u32,
            rln_pruned_bucket_entries: cl22[13] as u32,
            rln_banlist_size: cl22[14] as u32,
            last_wire_frame_bytes: cl22[15] as u32,
            wire_kind: cl22[16] as u32,
            wire_subkind: cl22[17] as u32,
            invariant_check_passed: cl22[18] as u32,
            mldsa_id_bound_flag: cl22[19] as u32,
            active_slashed_flag: cl22[20] as u32,
            epoch_id: cl22[21] as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sab_cl22_alignment_and_roundtrip() -> Result<(), RlnDhtError> {
        assert!(SAB_CL22_BYTE_OFFSET.is_multiple_of(SAB_CACHE_LINE_BYTES));
        assert_eq!(SAB_CL22_I32_BASE * 4, SAB_CL22_BYTE_OFFSET);
        assert_eq!(SAB_CL22_MAGIC, 0x504D_524C);
        assert_eq!(WIRE_KIND_CONSENSUS_PROOF, 10);
        assert_eq!(WIRE_SUBKIND_ZK_RLN_DHT, 0x06);
        const { assert!(WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES); }

        let sample = SabCl22Telemetry {
            kad_k_bucket_size: 20,
            kad_alpha_parallel: 3,
            kad_active_peers: 128,
            kad_non_empty_buckets: 12,
            kad_lookup_hops_last: 4,
            kad_spof_rendezvous_bypassed: 1,
            rln_current_epoch: 44,
            rln_signals_accepted: 512,
            rln_replays_ignored: 3,
            rln_sybils_slashed: 2,
            rln_secrets_recovered: 2,
            rln_pruned_bucket_entries: 2,
            rln_banlist_size: 2,
            last_wire_frame_bytes: 160,
            wire_kind: 10,
            wire_subkind: 6,
            invariant_check_passed: 1,
            mldsa_id_bound_flag: 1,
            active_slashed_flag: 1,
            epoch_id: 44,
        };
        let mut buf = [0i32; SAB_CL22_I32_WORDS];
        sample.encode_to_cl22(&mut buf)?;
        let decoded = SabCl22Telemetry::decode_from_cl22(&buf)?;
        assert_eq!(sample, decoded);

        buf[22] ^= 1;
        assert_eq!(
            SabCl22Telemetry::decode_from_cl22(&buf),
            Err(RlnDhtError::TelemetryChecksumMismatch)
        );
        Ok(())
    }
}