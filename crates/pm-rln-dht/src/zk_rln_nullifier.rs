use alloc::vec::Vec;

use crate::RlnDhtError;
use crate::pq_kademlia_table::{PqKademliaTable, blake3_hash_domain_bytes};

pub const P61: u64 = (1u64 << 61) - 1;

const DOMAIN_RLN_ID_COM: u32 = 0x524C_4E01;
const DOMAIN_RLN_SLOPE: u32 = 0x524C_4E02;
const DOMAIN_RLN_NULLIFIER: u32 = 0x524C_4E03;
const DOMAIN_RLN_SIGNAL: u32 = 0x524C_4E04;

pub const fn fp61_reduce_ct(z: u64) -> u64 {
    let s = (z & P61) + (z >> 61);
    let folded = (s & P61) + (s >> 61);
    let sub_mask = 0u64.wrapping_sub((folded >= P61) as u64);
    folded - (P61 & sub_mask)
}

pub const fn fp61_add(a: u64, b: u64) -> u64 {
    let s = fp61_reduce_ct(a) + fp61_reduce_ct(b);
    let folded = (s & P61) + (s >> 61);
    let sub_mask = 0u64.wrapping_sub((folded >= P61) as u64);
    folded - (P61 & sub_mask)
}

pub const fn fp61_neg(a: u64) -> u64 {
    let r = fp61_reduce_ct(a);
    let non_zero_mask = 0u64.wrapping_sub((r != 0) as u64);
    (P61 - r) & non_zero_mask
}

pub const fn fp61_sub(a: u64, b: u64) -> u64 {
    fp61_add(a, fp61_neg(b))
}

pub const fn fp61_mul_ct(a: u64, b: u64) -> u64 {
    let prod = (fp61_reduce_ct(a) as u128) * (fp61_reduce_ct(b) as u128);
    let lo = (prod as u64) & P61;
    let hi = (prod >> 61) as u64;
    let s = lo + hi;
    let folded = (s & P61) + (s >> 61);
    let sub_mask = 0u64.wrapping_sub((folded >= P61) as u64);
    folded - (P61 & sub_mask)
}

pub const fn fp61_mul(a: u64, b: u64) -> u64 {
    fp61_mul_ct(a, b)
}

const fn fp61_sqr_n_ct(mut a: u64, n: u32) -> u64 {
    let mut i = 0u32;
    while i < n {
        a = fp61_mul_ct(a, a);
        i += 1;
    }
    a
}

pub const fn fp61_inv_ct(z: u64) -> u64 {
    let x1 = fp61_reduce_ct(z);
    let x2 = fp61_mul_ct(fp61_sqr_n_ct(x1, 1), x1);
    let x3 = fp61_mul_ct(fp61_sqr_n_ct(x2, 1), x1);
    let x6 = fp61_mul_ct(fp61_sqr_n_ct(x3, 3), x3);
    let x7 = fp61_mul_ct(fp61_sqr_n_ct(x6, 1), x1);
    let x14 = fp61_mul_ct(fp61_sqr_n_ct(x7, 7), x7);
    let x28 = fp61_mul_ct(fp61_sqr_n_ct(x14, 14), x14);
    let x29 = fp61_mul_ct(fp61_sqr_n_ct(x28, 1), x1);
    let x58 = fp61_mul_ct(fp61_sqr_n_ct(x29, 29), x29);
    let x59 = fp61_mul_ct(fp61_sqr_n_ct(x58, 1), x1);
    let x61_m4 = fp61_sqr_n_ct(x59, 2);
    fp61_mul_ct(x61_m4, x1)
}

pub const fn fp61_pow(base: u64, mut exp: u64) -> u64 {
    let mut acc: u64 = 1;
    let mut cur: u64 = fp61_reduce_ct(base);
    let mut i: u32 = 0;
    while i < 64 {
        let bit = exp & 1;
        let mask = 0u64.wrapping_sub(bit);
        let prod = fp61_mul_ct(acc, cur);
        acc ^= (acc ^ prod) & mask;
        cur = fp61_mul_ct(cur, cur);
        exp >>= 1;
        i += 1;
    }
    acc
}

pub fn fp61_inv(a: u64) -> Result<u64, RlnDhtError> {
    let r = fp61_reduce_ct(a);
    if r == 0 {
        return Err(RlnDhtError::ZeroDenominator);
    }
    Ok(fp61_inv_ct(r))
}

const _: () = {
    assert!(fp61_inv_ct(0) == 0);
    assert!(fp61_inv_ct(1) == 1);
    assert!(fp61_inv_ct(P61) == 0);
    assert!(fp61_mul_ct(2, fp61_inv_ct(2)) == 1);
    assert!(fp61_mul_ct(P61 - 2, fp61_inv_ct(P61 - 2)) == 1);
    assert!(fp61_mul_ct(P61 - 1, fp61_inv_ct(P61 - 1)) == 1);
    assert!(fp61_mul_ct(0x1234_5678_9ABC_DEF0, fp61_inv_ct(0x1234_5678_9ABC_DEF0)) == 1);
};

fn hash_to_fp61(domain: u32, data: &[u8]) -> u64 {
    let digest = blake3_hash_domain_bytes(domain, data);
    let raw = u64::from_le_bytes([
        digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7],
    ]);
    fp61_reduce_ct(raw)
}

pub fn rln_identity_commitment(a0: u64) -> Result<u64, RlnDhtError> {
    if a0 == 0 || a0 >= P61 {
        return Err(RlnDhtError::InvalidSecretElement);
    }
    Ok(hash_to_fp61(DOMAIN_RLN_ID_COM, &a0.to_le_bytes()))
}

pub fn rln_epoch_slope(a0: u64, epoch: u64) -> Result<u64, RlnDhtError> {
    if a0 == 0 || a0 >= P61 {
        return Err(RlnDhtError::InvalidSecretElement);
    }
    let mut buf = [0u8; 16];
    buf[0..8].copy_from_slice(&a0.to_le_bytes());
    buf[8..16].copy_from_slice(&epoch.to_le_bytes());
    let slope = hash_to_fp61(DOMAIN_RLN_SLOPE, &buf);
    Ok(if slope == 0 { 1 } else { slope })
}

pub fn rln_epoch_nullifier(a1: u64) -> u64 {
    hash_to_fp61(DOMAIN_RLN_NULLIFIER, &a1.to_le_bytes())
}

pub fn rln_signal_hash(message: &[u8]) -> u64 {
    hash_to_fp61(DOMAIN_RLN_SIGNAL, message)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RlnProofSignal {
    pub epoch: u64,
    pub nullifier: u64,
    pub x_signal: u64,
    pub y_share: u64,
    pub identity_commitment: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RlnSlashReceipt {
    pub epoch: u64,
    pub nullifier: u64,
    pub recovered_a0: u64,
    pub recovered_a1: u64,
    pub verified_commitment: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RlnVerifyOutcome {
    AcceptedAnonymous,
    DuplicateReplayIgnored,
    SlashedSpammer(RlnSlashReceipt),
}

pub fn generate_rln_signal(
    a0: u64,
    epoch: u64,
    message: &[u8],
) -> Result<RlnProofSignal, RlnDhtError> {
    let identity_commitment = rln_identity_commitment(a0)?;
    let a1 = rln_epoch_slope(a0, epoch)?;
    let nullifier = rln_epoch_nullifier(a1);
    let x_signal = rln_signal_hash(message);
    let y_share = fp61_add(a0, fp61_mul(a1, x_signal));
    Ok(RlnProofSignal {
        epoch,
        nullifier,
        x_signal,
        y_share,
        identity_commitment,
    })
}

pub fn recover_secret_from_double_signal(
    s1: RlnProofSignal,
    s2: RlnProofSignal,
) -> Result<RlnSlashReceipt, RlnDhtError> {
    if s1.epoch != s2.epoch {
        return Err(RlnDhtError::EpochMismatch);
    }
    if s1.nullifier != s2.nullifier {
        return Err(RlnDhtError::NullifierMismatch);
    }
    if s1.x_signal == s2.x_signal {
        return Err(RlnDhtError::IdenticalSignalNotSlashable);
    }
    if s1.x_signal >= P61 || s2.x_signal >= P61 || s1.y_share >= P61 || s2.y_share >= P61 {
        return Err(RlnDhtError::NonCanonicalFieldElement);
    }

    let den = fp61_sub(s2.x_signal, s1.x_signal);
    let inv_den = fp61_inv(den)?;
    let num_a0 = fp61_sub(
        fp61_mul(s1.y_share, s2.x_signal),
        fp61_mul(s2.y_share, s1.x_signal),
    );
    let recovered_a0 = fp61_mul(num_a0, inv_den);
    let recovered_a1 = fp61_mul(fp61_sub(s2.y_share, s1.y_share), inv_den);

    let com_check = rln_identity_commitment(recovered_a0)?;
    let null_check = rln_epoch_nullifier(recovered_a1);
    let verify_diff = (com_check ^ s1.identity_commitment) | (null_check ^ s1.nullifier);
    if core::hint::black_box(verify_diff) != 0 {
        return Err(RlnDhtError::CommitmentVerificationFailed);
    }

    Ok(RlnSlashReceipt {
        epoch: s1.epoch,
        nullifier: s1.nullifier,
        recovered_a0,
        recovered_a1,
        verified_commitment: com_check,
    })
}

pub struct RlnEpochVerifier {
    seen_signals: Vec<RlnProofSignal>,
}

impl Default for RlnEpochVerifier {
    fn default() -> Self {
        Self::new()
    }
}

impl RlnEpochVerifier {
    pub fn new() -> Self {
        Self {
            seen_signals: Vec::new(),
        }
    }

    pub fn submit_signal(
        &mut self,
        sig: RlnProofSignal,
        dht: &mut PqKademliaTable,
    ) -> Result<RlnVerifyOutcome, RlnDhtError> {
        if sig.x_signal >= P61
            || sig.y_share >= P61
            || sig.nullifier >= P61
            || sig.identity_commitment >= P61
        {
            return Err(RlnDhtError::NonCanonicalFieldElement);
        }
        if let Some(&prev) = self
            .seen_signals
            .iter()
            .find(|s| s.epoch == sig.epoch && s.nullifier == sig.nullifier)
        {
            if prev.x_signal == sig.x_signal && prev.y_share == sig.y_share {
                return Ok(RlnVerifyOutcome::DuplicateReplayIgnored);
            }
            let receipt = recover_secret_from_double_signal(prev, sig)?;
            dht.slash_and_prune_by_commitment(receipt.verified_commitment);
            return Ok(RlnVerifyOutcome::SlashedSpammer(receipt));
        }
        self.seen_signals.push(sig);
        Ok(RlnVerifyOutcome::AcceptedAnonymous)
    }

    pub fn evict_old_epochs(&mut self, min_epoch: u64) {
        self.seen_signals.retain(|s| s.epoch >= min_epoch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pq_kademlia_table::{KadPeerEntry, NodeId256};

    #[test]
    fn verify_zk_rln_fp61_extremal_inv_and_branchless_pow() -> Result<(), RlnDhtError> {
        assert_eq!(fp61_inv_ct(0), 0);
        assert_eq!(fp61_inv(0), Err(RlnDhtError::ZeroDenominator));
        assert_eq!(fp61_inv_ct(P61), 0);
        assert_eq!(fp61_inv(P61), Err(RlnDhtError::ZeroDenominator));
        assert_eq!(fp61_inv_ct(1), 1);
        assert_eq!(fp61_inv(1)?, 1);
        for &v in &[2u64, P61 - 2, P61 - 1] {
            let inv_ct = fp61_inv_ct(v);
            let inv_pow = fp61_pow(v, P61 - 2);
            let inv_checked = fp61_inv(v)?;
            assert_eq!(inv_ct, inv_pow);
            assert_eq!(inv_ct, inv_checked);
            assert_eq!(fp61_mul_ct(v, inv_ct), 1);
        }
        assert_eq!(fp61_pow(0, 0), 1);
        assert_eq!(fp61_pow(0, P61 - 2), 0);
        assert_eq!(fp61_pow(1, u64::MAX), 1);
        Ok(())
    }

    #[test]
    fn verify_zk_rln_1signal_anonymity_and_2signal_deterministic_slashing() -> Result<(), RlnDhtError> {
        let local_id = NodeId256([0x10u8; 32]);
        let mut dht = PqKademliaTable::new(local_id);
        let mut verifier = RlnEpochVerifier::new();

        let honest_a0: u64 = fp61_reduce_ct(0x0A1B_2C3D_4E5F_6071);
        let spammer_a0: u64 = fp61_reduce_ct(0x1928_3746_5564_7382);

        let honest_com = rln_identity_commitment(honest_a0)?;
        let spammer_com = rln_identity_commitment(spammer_a0)?;

        dht.insert_or_touch(KadPeerEntry {
            node_id: NodeId256([0x20u8; 32]),
            rln_identity_commitment: honest_com,
            last_seen_epoch: 1,
            endpoint_hash: 1,
        })?;
        dht.insert_or_touch(KadPeerEntry {
            node_id: NodeId256([0x30u8; 32]),
            rln_identity_commitment: spammer_com,
            last_seen_epoch: 1,
            endpoint_hash: 2,
        })?;

        let h_ep1 = generate_rln_signal(honest_a0, 1, b"honest-query-epoch-1")?;
        let h_ep2 = generate_rln_signal(honest_a0, 2, b"honest-query-epoch-2")?;
        assert_ne!(h_ep1.nullifier, h_ep2.nullifier);
        assert_eq!(verifier.submit_signal(h_ep1, &mut dht)?, RlnVerifyOutcome::AcceptedAnonymous);
        assert_eq!(verifier.submit_signal(h_ep1, &mut dht)?, RlnVerifyOutcome::DuplicateReplayIgnored);
        assert_eq!(verifier.submit_signal(h_ep2, &mut dht)?, RlnVerifyOutcome::AcceptedAnonymous);
        assert!(!dht.is_slashed(honest_com));

        let sp_1 = generate_rln_signal(spammer_a0, 1, b"sybil-spam-msg-alpha")?;
        let sp_2 = generate_rln_signal(spammer_a0, 1, b"sybil-spam-msg-beta")?;
        assert_eq!(sp_1.nullifier, sp_2.nullifier);
        assert_ne!(sp_1.x_signal, sp_2.x_signal);

        let mut tampered_sp2 = sp_2;
        tampered_sp2.y_share ^= 1;
        assert_eq!(
            recover_secret_from_double_signal(sp_1, tampered_sp2),
            Err(RlnDhtError::CommitmentVerificationFailed)
        );
        let mut tampered_com = sp_1;
        tampered_com.identity_commitment ^= 1;
        assert_eq!(
            recover_secret_from_double_signal(tampered_com, sp_2),
            Err(RlnDhtError::CommitmentVerificationFailed)
        );
        assert!(!dht.is_slashed(spammer_com));

        assert_eq!(verifier.submit_signal(sp_1, &mut dht)?, RlnVerifyOutcome::AcceptedAnonymous);
        let outcome = verifier.submit_signal(sp_2, &mut dht)?;
        match outcome {
            RlnVerifyOutcome::SlashedSpammer(receipt) => {
                assert_eq!(receipt.recovered_a0, spammer_a0);
                assert_eq!(receipt.verified_commitment, spammer_com);
            }
            RlnVerifyOutcome::AcceptedAnonymous | RlnVerifyOutcome::DuplicateReplayIgnored => {
                return Err(RlnDhtError::CommitmentVerificationFailed);
            }
        }
        assert!(dht.is_slashed(spammer_com));
        assert!(!dht.is_slashed(honest_com));
        assert_eq!(dht.total_peers(), 1);
        assert!(dht.verify_bucket_invariants());

        let mut bad_com_sig = h_ep1;
        bad_com_sig.identity_commitment = P61;
        assert_eq!(
            verifier.submit_signal(bad_com_sig, &mut dht),
            Err(RlnDhtError::NonCanonicalFieldElement)
        );
        Ok(())
    }
}