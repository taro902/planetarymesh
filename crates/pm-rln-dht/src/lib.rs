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

pub use zk_rln_nullifier::{P61, fp61_add, fp61_inv_ct, fp61_mul, fp61_mul_ct, fp61_reduce_ct, fp61_sub};

pub const SLASHING_RECEIPT_MAGIC_BE: u32 = 0x504D_534C;
pub const SLASHING_RECEIPT_VERSION_FLAGS: u32 = 0x0001_0000;
pub const SLASHING_RECEIPT_BYTES: usize = 128;
pub const DOMAIN_RLN_ID_COMMIT_32: u32 = 0x524C_4E10;

pub const FNV1A_64_OFFSET: u64 = 0xCBF2_9CE4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01B3;

const _: () = {
    assert!(SLASHING_RECEIPT_BYTES == 128);
    assert!(SAB_CL22_BYTE_OFFSET == 22 * SAB_CACHE_LINE_BYTES);
    assert!(SAB_TOTAL_BYTES == 5_115_904);
    assert!(WIRE_HEADER_BYTES + WIRE_MAX_PAYLOAD_BYTES == WIRE_MAX_FRAME_BYTES);
    assert!(WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES);
};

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
    InvalidReceiptLength,
    InvalidReceiptHeader,
    ReceiptChecksumMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RlnSharePair {
    pub x1: u64,
    pub y1: u64,
    pub x2: u64,
    pub y2: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifiedSlashingReceipt {
    pub epoch_id: u64,
    pub peer_id: [u8; 32],
    pub shares: RlnSharePair,
    pub recovered_a0: u64,
    pub recovered_a1: u64,
    pub id_commitment: [u8; 32],
    pub receipt_fnv64: u64,
}

pub const fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET;
    let mut i = 0usize;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
        i += 1;
    }
    hash
}

#[inline]
fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    let mut i = 0usize;
    while i < 32 {
        diff |= a[i] ^ b[i];
        i += 1;
    }
    core::hint::black_box(diff) == 0
}

#[inline]
fn ct_eq_u64(a: u64, b: u64) -> bool {
    core::hint::black_box(a ^ b) == 0
}

#[inline]
fn read_u32_be(bytes: &[u8], off: usize) -> u32 {
    u32::from_be_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

#[inline]
fn read_u64_be(bytes: &[u8], off: usize) -> u64 {
    u64::from_be_bytes([
        bytes[off],
        bytes[off + 1],
        bytes[off + 2],
        bytes[off + 3],
        bytes[off + 4],
        bytes[off + 5],
        bytes[off + 6],
        bytes[off + 7],
    ])
}

pub fn rln_id_commit_32(a0: u64) -> Result<[u8; 32], RlnDhtError> {
    if a0 == 0 || a0 >= P61 {
        return Err(RlnDhtError::InvalidSecretElement);
    }
    Ok(pq_kademlia_table::blake3_hash_domain_bytes(
        DOMAIN_RLN_ID_COMMIT_32,
        &a0.to_be_bytes(),
    ))
}

pub fn extract_rln_secret_and_receipt(
    epoch_id: u64,
    peer_id: [u8; 32],
    id_commitment: [u8; 32],
    shares: RlnSharePair,
) -> Result<[u8; SLASHING_RECEIPT_BYTES], RlnDhtError> {
    if shares.x1 >= P61 || shares.y1 >= P61 || shares.x2 >= P61 || shares.y2 >= P61 {
        return Err(RlnDhtError::NonCanonicalFieldElement);
    }
    if shares.x1 == shares.x2 {
        return Err(RlnDhtError::IdenticalSignalNotSlashable);
    }
    let dx = fp61_sub(shares.x2, shares.x1);
    let inv_dx = fp61_inv_ct(dx);
    if inv_dx == 0 {
        return Err(RlnDhtError::ZeroDenominator);
    }
    let dy = fp61_sub(shares.y2, shares.y1);
    let a1 = fp61_mul(dy, inv_dx);
    let a0 = fp61_sub(shares.y1, fp61_mul(a1, shares.x1));
    let expected_com = rln_id_commit_32(a0)?;
    if !ct_eq_32(&expected_com, &id_commitment) {
        return Err(RlnDhtError::CommitmentVerificationFailed);
    }
    let mut out = [0u8; SLASHING_RECEIPT_BYTES];
    out[0..4].copy_from_slice(&SLASHING_RECEIPT_MAGIC_BE.to_be_bytes());
    out[4..8].copy_from_slice(&SLASHING_RECEIPT_VERSION_FLAGS.to_be_bytes());
    out[8..16].copy_from_slice(&epoch_id.to_be_bytes());
    out[16..48].copy_from_slice(&peer_id);
    out[48..56].copy_from_slice(&shares.x1.to_be_bytes());
    out[56..64].copy_from_slice(&shares.y1.to_be_bytes());
    out[64..72].copy_from_slice(&shares.x2.to_be_bytes());
    out[72..80].copy_from_slice(&shares.y2.to_be_bytes());
    out[80..88].copy_from_slice(&a0.to_be_bytes());
    out[88..120].copy_from_slice(&id_commitment);
    let tag = fnv1a_64(&out[0..120]);
    out[120..128].copy_from_slice(&tag.to_be_bytes());
    Ok(out)
}

pub fn verify_slashing_receipt(bytes: &[u8]) -> Result<VerifiedSlashingReceipt, RlnDhtError> {
    if bytes.len() != SLASHING_RECEIPT_BYTES {
        return Err(RlnDhtError::InvalidReceiptLength);
    }
    let magic = read_u32_be(bytes, 0);
    let version_flags = read_u32_be(bytes, 4);
    if magic != SLASHING_RECEIPT_MAGIC_BE || version_flags != SLASHING_RECEIPT_VERSION_FLAGS {
        return Err(RlnDhtError::InvalidReceiptHeader);
    }
    let stored_tag = read_u64_be(bytes, 120);
    let computed_tag = fnv1a_64(&bytes[0..120]);
    if !ct_eq_u64(stored_tag, computed_tag) {
        return Err(RlnDhtError::ReceiptChecksumMismatch);
    }
    let epoch_id = read_u64_be(bytes, 8);
    let mut peer_id = [0u8; 32];
    peer_id.copy_from_slice(&bytes[16..48]);
    let x1 = read_u64_be(bytes, 48);
    let y1 = read_u64_be(bytes, 56);
    let x2 = read_u64_be(bytes, 64);
    let y2 = read_u64_be(bytes, 72);
    let recovered_a0 = read_u64_be(bytes, 80);
    let mut id_commitment = [0u8; 32];
    id_commitment.copy_from_slice(&bytes[88..120]);

    if x1 >= P61 || y1 >= P61 || x2 >= P61 || y2 >= P61 {
        return Err(RlnDhtError::NonCanonicalFieldElement);
    }
    if x1 == x2 {
        return Err(RlnDhtError::IdenticalSignalNotSlashable);
    }
    if recovered_a0 == 0 || recovered_a0 >= P61 {
        return Err(RlnDhtError::InvalidSecretElement);
    }
    let dx = fp61_sub(x2, x1);
    let inv_dx = fp61_inv_ct(dx);
    if inv_dx == 0 {
        return Err(RlnDhtError::ZeroDenominator);
    }
    let recovered_a1 = fp61_mul(fp61_sub(y2, y1), inv_dx);
    let derived_a0 = fp61_sub(y1, fp61_mul(recovered_a1, x1));
    if !ct_eq_u64(derived_a0, recovered_a0) {
        return Err(RlnDhtError::CommitmentVerificationFailed);
    }
    let check_y1 = fp61_add(recovered_a0, fp61_mul(recovered_a1, x1));
    let check_y2 = fp61_add(recovered_a0, fp61_mul(recovered_a1, x2));
    if !ct_eq_u64(check_y1, y1) || !ct_eq_u64(check_y2, y2) {
        return Err(RlnDhtError::CommitmentVerificationFailed);
    }
    let expected_com = rln_id_commit_32(recovered_a0)?;
    if !ct_eq_32(&expected_com, &id_commitment) {
        return Err(RlnDhtError::CommitmentVerificationFailed);
    }
    Ok(VerifiedSlashingReceipt {
        epoch_id,
        peer_id,
        shares: RlnSharePair { x1, y1, x2, y2 },
        recovered_a0,
        recovered_a1,
        id_commitment,
        receipt_fnv64: stored_tag,
    })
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

    fn make_valid_case(a0: u64, a1: u64, x1: u64, x2: u64) -> Result<([u8; 32], RlnSharePair), RlnDhtError> {
        let com = rln_id_commit_32(a0)?;
        let y1 = fp61_add(a0, fp61_mul(a1, x1));
        let y2 = fp61_add(a0, fp61_mul(a1, x2));
        Ok((com, RlnSharePair { x1, y1, x2, y2 }))
    }

    fn resign_fnv(buf: &mut [u8; SLASHING_RECEIPT_BYTES]) {
        let tag = fnv1a_64(&buf[0..120]);
        buf[120..128].copy_from_slice(&tag.to_be_bytes());
    }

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

    #[test]
    fn fp61_inv_ct_boundaries_and_zero() {
        assert_eq!(fp61_inv_ct(0), 0);
        assert_eq!(fp61_inv_ct(P61), 0);
        assert_eq!(fp61_inv_ct(1), 1);
        assert_eq!(fp61_mul(2, fp61_inv_ct(2)), 1);
        assert_eq!(fp61_mul(P61 - 1, fp61_inv_ct(P61 - 1)), 1);
        assert_eq!(fp61_mul(P61 - 2, fp61_inv_ct(P61 - 2)), 1);
        assert_eq!(fp61_mul(u64::MAX, fp61_inv_ct(u64::MAX)), 1);
    }

    #[test]
    fn fp61_inv_ct_randomized_matches_pow() -> Result<(), RlnDhtError> {
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        for _ in 0..256 {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let z = fp61_reduce_ct(state);
            if z != 0 {
                let inv = fp61_inv_ct(z);
                assert_eq!(fp61_mul(z, inv), 1);
                assert_eq!(inv, zk_rln_nullifier::fp61_inv(z)?);
            }
        }
        assert_eq!(zk_rln_nullifier::fp61_inv(0), Err(RlnDhtError::ZeroDenominator));
        assert_eq!(zk_rln_nullifier::fp61_inv(P61), Err(RlnDhtError::ZeroDenominator));
        Ok(())
    }

    #[test]
    fn rln_id_commit_32_deterministic_and_bounds() -> Result<(), RlnDhtError> {
        let c1 = rln_id_commit_32(42)?;
        let c2 = rln_id_commit_32(42)?;
        let c3 = rln_id_commit_32(43)?;
        assert_eq!(c1, c2);
        assert_ne!(c1, c3);
        assert_eq!(rln_id_commit_32(0), Err(RlnDhtError::InvalidSecretElement));
        assert_eq!(rln_id_commit_32(P61), Err(RlnDhtError::InvalidSecretElement));
        Ok(())
    }

    #[test]
    fn slashing_receipt_exact_128b_layout() -> Result<(), RlnDhtError> {
        let a0 = 0x0A1B_2C3D_4E5F_6071u64;
        let a1 = 0x0123_4567_89AB_CDEFu64;
        let (com, shares) = make_valid_case(a0, a1, 1001, 2002)?;
        let peer_id = [0x3Cu8; 32];
        let raw = extract_rln_secret_and_receipt(77, peer_id, com, shares)?;
        assert_eq!(raw.len(), 128);
        assert_eq!(read_u32_be(&raw, 0), SLASHING_RECEIPT_MAGIC_BE);
        assert_eq!(read_u32_be(&raw, 4), SLASHING_RECEIPT_VERSION_FLAGS);
        assert_eq!(read_u64_be(&raw, 8), 77);
        assert_eq!(&raw[16..48], &peer_id);
        assert_eq!(read_u64_be(&raw, 48), shares.x1);
        assert_eq!(read_u64_be(&raw, 56), shares.y1);
        assert_eq!(read_u64_be(&raw, 64), shares.x2);
        assert_eq!(read_u64_be(&raw, 72), shares.y2);
        assert_eq!(read_u64_be(&raw, 80), a0);
        assert_eq!(&raw[88..120], &com);
        assert_eq!(read_u64_be(&raw, 120), fnv1a_64(&raw[0..120]));
        Ok(())
    }

    #[test]
    fn slashing_receipt_valid_extract_and_verify() -> Result<(), RlnDhtError> {
        let a0 = 0x1928_3746_5564_7382u64;
        let a1 = 0x0FED_CBA9_8765_4321u64;
        let (com, shares) = make_valid_case(a0, a1, 0x10_0001, 0x10_FFFF)?;
        let peer_id = [0x5Au8; 32];
        let raw = extract_rln_secret_and_receipt(9, peer_id, com, shares)?;
        let verified = verify_slashing_receipt(&raw)?;
        assert_eq!(verified.epoch_id, 9);
        assert_eq!(verified.peer_id, peer_id);
        assert_eq!(verified.shares, shares);
        assert_eq!(verified.recovered_a0, a0);
        assert_eq!(verified.recovered_a1, a1);
        assert_eq!(verified.id_commitment, com);
        Ok(())
    }

    #[test]
    fn slashing_receipt_rejects_identical_x1_x2() -> Result<(), RlnDhtError> {
        let a0 = 555u64;
        let a1 = 777u64;
        let (com, mut shares) = make_valid_case(a0, a1, 99, 100)?;
        let mut raw = extract_rln_secret_and_receipt(1, [0x11u8; 32], com, shares)?;
        shares.x2 = shares.x1;
        shares.y2 = shares.y1;
        assert_eq!(
            extract_rln_secret_and_receipt(1, [0x11u8; 32], com, shares),
            Err(RlnDhtError::IdenticalSignalNotSlashable)
        );
        raw[64..72].copy_from_slice(&shares.x1.to_be_bytes());
        resign_fnv(&mut raw);
        assert_eq!(
            verify_slashing_receipt(&raw),
            Err(RlnDhtError::IdenticalSignalNotSlashable)
        );
        Ok(())
    }

    #[test]
    fn slashing_receipt_rejects_out_of_field_elements() -> Result<(), RlnDhtError> {
        let (com, shares) = make_valid_case(12345, 6789, 11, 22)?;
        let mut raw = extract_rln_secret_and_receipt(2, [0x22u8; 32], com, shares)?;
        for off in [48usize, 56, 64, 72] {
            let mut bad = raw;
            bad[off..off + 8].copy_from_slice(&P61.to_be_bytes());
            resign_fnv(&mut bad);
            assert_eq!(
                verify_slashing_receipt(&bad),
                Err(RlnDhtError::NonCanonicalFieldElement)
            );
        }
        let mut bad_a0 = raw;
        bad_a0[80..88].copy_from_slice(&P61.to_be_bytes());
        resign_fnv(&mut bad_a0);
        assert_eq!(
            verify_slashing_receipt(&bad_a0),
            Err(RlnDhtError::InvalidSecretElement)
        );
        raw[80..88].copy_from_slice(&0u64.to_be_bytes());
        resign_fnv(&mut raw);
        assert_eq!(
            verify_slashing_receipt(&raw),
            Err(RlnDhtError::InvalidSecretElement)
        );
        Ok(())
    }

    #[test]
    fn slashing_receipt_rejects_forged_a0() -> Result<(), RlnDhtError> {
        let (com, shares) = make_valid_case(9001, 4242, 7, 19)?;
        let mut raw = extract_rln_secret_and_receipt(3, [0x33u8; 32], com, shares)?;
        raw[80..88].copy_from_slice(&9002u64.to_be_bytes());
        resign_fnv(&mut raw);
        assert_eq!(
            verify_slashing_receipt(&raw),
            Err(RlnDhtError::CommitmentVerificationFailed)
        );
        let wrong_com = rln_id_commit_32(9002)?;
        assert_eq!(
            extract_rln_secret_and_receipt(3, [0x33u8; 32], wrong_com, shares),
            Err(RlnDhtError::CommitmentVerificationFailed)
        );
        Ok(())
    }

    #[test]
    fn slashing_receipt_rejects_forged_y_and_commitment() -> Result<(), RlnDhtError> {
        let (com, shares) = make_valid_case(31415, 27182, 5, 13)?;
        let mut raw = extract_rln_secret_and_receipt(4, [0x44u8; 32], com, shares)?;
        let mut bad_y = raw;
        let y2_bad = fp61_add(shares.y2, 1);
        bad_y[72..80].copy_from_slice(&y2_bad.to_be_bytes());
        resign_fnv(&mut bad_y);
        assert_eq!(
            verify_slashing_receipt(&bad_y),
            Err(RlnDhtError::CommitmentVerificationFailed)
        );
        raw[88] ^= 0x01;
        resign_fnv(&mut raw);
        assert_eq!(
            verify_slashing_receipt(&raw),
            Err(RlnDhtError::CommitmentVerificationFailed)
        );
        Ok(())
    }

    #[test]
    fn slashing_receipt_rejects_corrupted_fnv64() -> Result<(), RlnDhtError> {
        let (com, shares) = make_valid_case(8888, 9999, 2, 3)?;
        let mut raw = extract_rln_secret_and_receipt(5, [0x55u8; 32], com, shares)?;
        raw[127] ^= 0x01;
        assert_eq!(
            verify_slashing_receipt(&raw),
            Err(RlnDhtError::ReceiptChecksumMismatch)
        );
        raw[127] ^= 0x01;
        raw[20] ^= 0x80;
        assert_eq!(
            verify_slashing_receipt(&raw),
            Err(RlnDhtError::ReceiptChecksumMismatch)
        );
        Ok(())
    }

    #[test]
    fn slashing_receipt_rejects_bad_magic_version_and_len() -> Result<(), RlnDhtError> {
        let (com, shares) = make_valid_case(1337, 7331, 41, 42)?;
        let raw = extract_rln_secret_and_receipt(6, [0x66u8; 32], com, shares)?;
        assert_eq!(
            verify_slashing_receipt(&raw[..127]),
            Err(RlnDhtError::InvalidReceiptLength)
        );
        let mut too_long = [0u8; 129];
        too_long[..128].copy_from_slice(&raw);
        assert_eq!(
            verify_slashing_receipt(&too_long),
            Err(RlnDhtError::InvalidReceiptLength)
        );
        let mut bad_magic = raw;
        bad_magic[0] ^= 0x01;
        resign_fnv(&mut bad_magic);
        assert_eq!(
            verify_slashing_receipt(&bad_magic),
            Err(RlnDhtError::InvalidReceiptHeader)
        );
        let mut bad_ver = raw;
        bad_ver[7] ^= 0x01;
        resign_fnv(&mut bad_ver);
        assert_eq!(
            verify_slashing_receipt(&bad_ver),
            Err(RlnDhtError::InvalidReceiptHeader)
        );
        Ok(())
    }

    #[test]
    fn slashing_receipt_rejects_zero_recovered_a0() -> Result<(), RlnDhtError> {
        let a1 = 12345u64;
        let x1 = 10u64;
        let x2 = 20u64;
        let y1 = fp61_mul(a1, x1);
        let y2 = fp61_mul(a1, x2);
        let shares = RlnSharePair { x1, y1, x2, y2 };
        assert_eq!(
            extract_rln_secret_and_receipt(8, [0x77u8; 32], [0u8; 32], shares),
            Err(RlnDhtError::InvalidSecretElement)
        );
        Ok(())
    }
}