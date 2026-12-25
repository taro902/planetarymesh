use crate::dag_vertex_store::{bitmap_popcount, quorum_threshold};
use alloc::vec::Vec;
use pm_zk_sumcheck::transcript_blake3::blake3_hash;

pub const EPOCH_DURATION_SECS: u64 = 300;
pub const MAX_TEMPORAL_COHORT_PCT: usize = 25;
pub const MAX_COMMITTEE_SIZE: usize = 64;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CommitteeMember {
    pub node_id: [u8; 32],
    pub cohort_id: u8,
    pub reputation_q8: u8,
    pub asn: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitteeEpochState {
    pub epoch: u64,
    pub group_pk_ristretto: [u8; 32],
    pub prev_checkpoint_root: [u8; 32],
    pub members: Vec<CommitteeMember>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrostQuorumCertificate {
    pub epoch: u64,
    pub wave: u64,
    pub state_root: [u8; 32],
    pub frost_sig_64: [u8; 64],
    pub signer_bitmap: [u8; 8],
}

impl CommitteeEpochState {
    pub fn elect_with_cohort_cap(
        epoch: u64,
        group_pk_ristretto: [u8; 32],
        prev_checkpoint_root: [u8; 32],
        candidates: &[CommitteeMember],
        target_size: usize,
    ) -> Option<Self> {
        if !(4..=MAX_COMMITTEE_SIZE).contains(&target_size) || candidates.len() < target_size {
            return None;
        }
        let max_per_cohort = (target_size * MAX_TEMPORAL_COHORT_PCT) / 100;
        let cap = if max_per_cohort == 0 { 1 } else { max_per_cohort };

        let mut scored: Vec<([u8; 32], CommitteeMember)> = Vec::with_capacity(candidates.len());
        for &c in candidates.iter() {
            if c.reputation_q8 < 179 {
                continue;
            }
            let mut buf = [0u8; 72];
            buf[..32].copy_from_slice(&prev_checkpoint_root);
            buf[32..40].copy_from_slice(&epoch.to_le_bytes());
            buf[40..72].copy_from_slice(&c.node_id);
            scored.push((blake3_hash(&buf), c));
        }
        scored.sort_by_key(|a| a.0);

        let mut cohort_counts = [0usize; 32];
        let mut seen_nodes: Vec<[u8; 32]> = Vec::with_capacity(target_size);
        let mut members = Vec::with_capacity(target_size);
        for (_, m) in scored.into_iter() {
            if m.cohort_id >= 32 || seen_nodes.contains(&m.node_id) {
                continue;
            }
            let c_idx = m.cohort_id as usize;
            if cohort_counts[c_idx] >= cap {
                continue;
            }
            cohort_counts[c_idx] += 1;
            seen_nodes.push(m.node_id);
            members.push(m);
            if members.len() == target_size {
                break;
            }
        }
        if members.len() != target_size {
            return None;
        }
        Some(Self {
            epoch,
            group_pk_ristretto,
            prev_checkpoint_root,
            members,
        })
    }

    pub fn validate_quorum_cert_structure(&self, cert: &FrostQuorumCertificate) -> bool {
        if cert.epoch != self.epoch {
            return false;
        }
        let n = self.members.len();
        if !(4..=MAX_COMMITTEE_SIZE).contains(&n) {
            return false;
        }
        let quorum = quorum_threshold(n);
        if bitmap_popcount(&cert.signer_bitmap) < quorum {
            return false;
        }
        for bit_idx in n..64 {
            let byte_i = bit_idx >> 3;
            let bit_off = bit_idx & 7;
            if ((cert.signer_bitmap[byte_i] >> bit_off) & 1) != 0 {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn committee_election_enforces_25pct_cohort_cap_and_reputation_gate() {
        let mut cands = Vec::new();
        for i in 0u8..32 {
            cands.push(CommitteeMember {
                node_id: [i; 32],
                cohort_id: i % 8,
                reputation_q8: 200,
                asn: 64512 + (i as u32),
            });
        }
        let Some(ep) = CommitteeEpochState::elect_with_cohort_cap(10, [1u8; 32], [2u8; 32], &cands, 16) else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert_eq!(ep.members.len(), 16);
        let mut counts = [0usize; 32];
        for m in ep.members.iter() {
            counts[m.cohort_id as usize] += 1;
        }
        for &c in counts.iter() {
            assert!(c <= 4);
        }
        let cert = FrostQuorumCertificate {
            epoch: 10,
            wave: 3,
            state_root: [9u8; 32],
            frost_sig_64: [0xAB; 64],
            signer_bitmap: [0xFF, 0x07, 0, 0, 0, 0, 0, 0],
        };
        assert!(ep.validate_quorum_cert_structure(&cert));
    }
}