#![no_std]

extern crate alloc;

pub mod bullshark_mysticeti_orderer;
pub mod dag_vertex_store;
pub mod vrf_committee_epoch;

use alloc::collections::BTreeMap;

pub const WIRE_KIND_DAG_BFT_VERTEX: u8 = 11;
pub const WIRE_KIND_FROST_SIGN_ROUND: u8 = 12;
pub const MAX_WIRE_PAYLOAD_BYTES: usize = 1120;

pub const P61: u64 = (1u64 << 61) - 1;
pub const SLASHING_RECEIPT_MAGIC_BE: u32 = 0x504D_534C;
pub const SLASHING_RECEIPT_VERSION_FLAGS: u32 = 0x0001_0000;
pub const SLASHING_RECEIPT_BYTES: usize = 128;
pub const DOMAIN_RLN_ID_COMMIT_32: u32 = 0x524C_4E10;
pub const FNV1A_64_OFFSET: u64 = 0xCBF2_9CE4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01B3;

const BLAKE3_IV: [u32; 8] = [
    0x6A09_E667,
    0xBB67_AE85,
    0x3C6E_F372,
    0xA54F_F53A,
    0x510E_527F,
    0x9B05_688C,
    0x1F83_D9AB,
    0x5BE0_CD19,
];

const BLAKE3_MSG_PERM: [usize; 16] = [
    2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8,
];

const _: () = {
    assert!(SLASHING_RECEIPT_BYTES == 128);
    assert!(MAX_WIRE_PAYLOAD_BYTES == 1120);
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DagQuarantineError {
    InvalidReceiptLength,
    InvalidReceiptHeader,
    ReceiptChecksumMismatch,
    NonCanonicalFieldElement,
    IdenticalSignalNotSlashable,
    InvalidSecretElement,
    CommitmentVerificationFailed,
    ZeroDenominator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DagRlnSharePair {
    pub x1: u64,
    pub y1: u64,
    pub x2: u64,
    pub y2: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifiedSlashingReceipt {
    pub epoch_id: u64,
    pub peer_id: [u8; 32],
    pub shares: DagRlnSharePair,
    pub recovered_a0: u64,
    pub recovered_a1: u64,
    pub id_commitment: [u8; 32],
    pub receipt_fnv64: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuarantineOutcome {
    Quarantined {
        peer_id: [u8; 32],
        epoch_id: u64,
        recovered_a0: u64,
    },
    AlreadyQuarantined {
        peer_id: [u8; 32],
    },
}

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

pub const fn fp61_mul(a: u64, b: u64) -> u64 {
    let prod = (fp61_reduce_ct(a) as u128) * (fp61_reduce_ct(b) as u128);
    let lo = (prod as u64) & P61;
    let hi = (prod >> 61) as u64;
    let s = lo + hi;
    let folded = (s & P61) + (s >> 61);
    let sub_mask = 0u64.wrapping_sub((folded >= P61) as u64);
    folded - (P61 & sub_mask)
}

const fn fp61_sqr_n_ct(mut a: u64, n: u32) -> u64 {
    let mut i = 0u32;
    while i < n {
        a = fp61_mul(a, a);
        i += 1;
    }
    a
}

pub const fn fp61_inv_ct(z: u64) -> u64 {
    let x1 = fp61_reduce_ct(z);
    let x2 = fp61_mul(fp61_sqr_n_ct(x1, 1), x1);
    let x3 = fp61_mul(fp61_sqr_n_ct(x2, 1), x1);
    let x6 = fp61_mul(fp61_sqr_n_ct(x3, 3), x3);
    let x7 = fp61_mul(fp61_sqr_n_ct(x6, 1), x1);
    let x14 = fp61_mul(fp61_sqr_n_ct(x7, 7), x7);
    let x28 = fp61_mul(fp61_sqr_n_ct(x14, 14), x14);
    let x29 = fp61_mul(fp61_sqr_n_ct(x28, 1), x1);
    let x58 = fp61_mul(fp61_sqr_n_ct(x29, 29), x29);
    let x59 = fp61_mul(fp61_sqr_n_ct(x58, 1), x1);
    let x61_m4 = fp61_sqr_n_ct(x59, 2);
    fp61_mul(x61_m4, x1)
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

fn b3_g(va: u32, vb: u32, vc: u32, vd: u32, mx: u32, my: u32) -> (u32, u32, u32, u32) {
    let mut a = va.wrapping_add(vb).wrapping_add(mx);
    let mut d = (vd ^ a).rotate_right(16);
    let mut c = vc.wrapping_add(d);
    let mut b = (vb ^ c).rotate_right(12);
    a = a.wrapping_add(b).wrapping_add(my);
    d = (d ^ a).rotate_right(8);
    c = c.wrapping_add(d);
    b = (b ^ c).rotate_right(7);
    (a, b, c, d)
}

fn blake3_compress_cv(
    cv: [u32; 8],
    block: [u32; 16],
    counter_lo: u32,
    block_len: u32,
    flags: u32,
) -> [u32; 8] {
    let mut s = [
        cv[0],
        cv[1],
        cv[2],
        cv[3],
        cv[4],
        cv[5],
        cv[6],
        cv[7],
        BLAKE3_IV[0],
        BLAKE3_IV[1],
        BLAKE3_IV[2],
        BLAKE3_IV[3],
        counter_lo,
        0,
        block_len,
        flags,
    ];
    let mut m = block;
    for r in 0..7usize {
        let r0 = b3_g(s[0], s[4], s[8], s[12], m[0], m[1]);
        s[0] = r0.0;
        s[4] = r0.1;
        s[8] = r0.2;
        s[12] = r0.3;
        let r1 = b3_g(s[1], s[5], s[9], s[13], m[2], m[3]);
        s[1] = r1.0;
        s[5] = r1.1;
        s[9] = r1.2;
        s[13] = r1.3;
        let r2 = b3_g(s[2], s[6], s[10], s[14], m[4], m[5]);
        s[2] = r2.0;
        s[6] = r2.1;
        s[10] = r2.2;
        s[14] = r2.3;
        let r3 = b3_g(s[3], s[7], s[11], s[15], m[6], m[7]);
        s[3] = r3.0;
        s[7] = r3.1;
        s[11] = r3.2;
        s[15] = r3.3;

        let r4 = b3_g(s[0], s[5], s[10], s[15], m[8], m[9]);
        s[0] = r4.0;
        s[5] = r4.1;
        s[10] = r4.2;
        s[15] = r4.3;
        let r5 = b3_g(s[1], s[6], s[11], s[12], m[10], m[11]);
        s[1] = r5.0;
        s[6] = r5.1;
        s[11] = r5.2;
        s[12] = r5.3;
        let r6 = b3_g(s[2], s[7], s[8], s[13], m[12], m[13]);
        s[2] = r6.0;
        s[7] = r6.1;
        s[8] = r6.2;
        s[13] = r6.3;
        let r7 = b3_g(s[3], s[4], s[9], s[14], m[14], m[15]);
        s[3] = r7.0;
        s[4] = r7.1;
        s[9] = r7.2;
        s[14] = r7.3;

        if r < 6 {
            let mut next = [0u32; 16];
            for (dst, &idx) in next.iter_mut().zip(BLAKE3_MSG_PERM.iter()) {
                *dst = m[idx];
            }
            m = next;
        }
    }
    [
        s[0] ^ s[8],
        s[1] ^ s[9],
        s[2] ^ s[10],
        s[3] ^ s[11],
        s[4] ^ s[12],
        s[5] ^ s[13],
        s[6] ^ s[14],
        s[7] ^ s[15],
    ]
}

pub fn blake3_hash_domain_bytes(domain_tag: u32, data: &[u8]) -> [u8; 32] {
    let mut cv = BLAKE3_IV;
    cv[0] ^= domain_tag;
    let total_chunks = data.len().div_ceil(64).max(1);
    for chunk_idx in 0..total_chunks {
        let start = chunk_idx * 64;
        let end = (start + 64).min(data.len());
        let slice = if start < data.len() {
            &data[start..end]
        } else {
            &[]
        };
        let mut padded = [0u8; 64];
        padded[..slice.len()].copy_from_slice(slice);
        let mut words = [0u32; 16];
        for (i, slot) in words.iter_mut().enumerate() {
            let b = i * 4;
            *slot = u32::from_le_bytes([padded[b], padded[b + 1], padded[b + 2], padded[b + 3]]);
        }
        let mut flags: u32 = 0;
        if chunk_idx == 0 {
            flags |= 1;
        }
        if chunk_idx + 1 == total_chunks {
            flags |= 2 | 8;
        }
        let counter_lo = u32::try_from(chunk_idx).unwrap_or(u32::MAX);
        let block_len = u32::try_from(slice.len()).unwrap_or(64);
        cv = blake3_compress_cv(cv, words, counter_lo, block_len, flags);
    }
    let mut out = [0u8; 32];
    for (i, w) in cv.iter().enumerate() {
        let b = i * 4;
        out[b..b + 4].copy_from_slice(&w.to_le_bytes());
    }
    out
}

pub fn rln_id_commit_32(a0: u64) -> Result<[u8; 32], DagQuarantineError> {
    if a0 == 0 || a0 >= P61 {
        return Err(DagQuarantineError::InvalidSecretElement);
    }
    Ok(blake3_hash_domain_bytes(
        DOMAIN_RLN_ID_COMMIT_32,
        &a0.to_be_bytes(),
    ))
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

pub fn verify_slashing_receipt(bytes: &[u8]) -> Result<VerifiedSlashingReceipt, DagQuarantineError> {
    if bytes.len() != SLASHING_RECEIPT_BYTES {
        return Err(DagQuarantineError::InvalidReceiptLength);
    }
    let magic = read_u32_be(bytes, 0);
    let version_flags = read_u32_be(bytes, 4);
    if magic != SLASHING_RECEIPT_MAGIC_BE || version_flags != SLASHING_RECEIPT_VERSION_FLAGS {
        return Err(DagQuarantineError::InvalidReceiptHeader);
    }
    let stored_tag = read_u64_be(bytes, 120);
    let computed_tag = fnv1a_64(&bytes[0..120]);
    if !ct_eq_u64(stored_tag, computed_tag) {
        return Err(DagQuarantineError::ReceiptChecksumMismatch);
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
        return Err(DagQuarantineError::NonCanonicalFieldElement);
    }
    if x1 == x2 {
        return Err(DagQuarantineError::IdenticalSignalNotSlashable);
    }
    if recovered_a0 == 0 || recovered_a0 >= P61 {
        return Err(DagQuarantineError::InvalidSecretElement);
    }
    let dx = fp61_sub(x2, x1);
    let inv_dx = fp61_inv_ct(dx);
    if inv_dx == 0 {
        return Err(DagQuarantineError::ZeroDenominator);
    }
    let recovered_a1 = fp61_mul(fp61_sub(y2, y1), inv_dx);
    let derived_a0 = fp61_sub(y1, fp61_mul(recovered_a1, x1));
    if !ct_eq_u64(derived_a0, recovered_a0) {
        return Err(DagQuarantineError::CommitmentVerificationFailed);
    }
    let check_y1 = fp61_add(recovered_a0, fp61_mul(recovered_a1, x1));
    let check_y2 = fp61_add(recovered_a0, fp61_mul(recovered_a1, x2));
    if !ct_eq_u64(check_y1, y1) || !ct_eq_u64(check_y2, y2) {
        return Err(DagQuarantineError::CommitmentVerificationFailed);
    }
    let expected_com = rln_id_commit_32(recovered_a0)?;
    if !ct_eq_32(&expected_com, &id_commitment) {
        return Err(DagQuarantineError::CommitmentVerificationFailed);
    }
    Ok(VerifiedSlashingReceipt {
        epoch_id,
        peer_id,
        shares: DagRlnSharePair { x1, y1, x2, y2 },
        recovered_a0,
        recovered_a1,
        id_commitment,
        receipt_fnv64: stored_tag,
    })
}

#[derive(Clone, Debug, Default)]
pub struct QuarantineRegistry {
    quarantined: BTreeMap<[u8; 32], VerifiedSlashingReceipt>,
}

impl QuarantineRegistry {
    pub fn new() -> Self {
        Self {
            quarantined: BTreeMap::new(),
        }
    }

    pub fn is_quarantined(&self, peer_id: &[u8; 32]) -> bool {
        self.quarantined.contains_key(peer_id)
    }

    pub fn quarantined_count(&self) -> usize {
        self.quarantined.len()
    }

    pub fn get_receipt(&self, peer_id: &[u8; 32]) -> Option<&VerifiedSlashingReceipt> {
        self.quarantined.get(peer_id)
    }

    pub fn apply_verified_slashing_receipt(
        &mut self,
        receipt_bytes: &[u8],
    ) -> Result<QuarantineOutcome, DagQuarantineError> {
        let verified = verify_slashing_receipt(receipt_bytes)?;
        if self.quarantined.contains_key(&verified.peer_id) {
            return Ok(QuarantineOutcome::AlreadyQuarantined {
                peer_id: verified.peer_id,
            });
        }
        let peer_id = verified.peer_id;
        let epoch_id = verified.epoch_id;
        let recovered_a0 = verified.recovered_a0;
        self.quarantined.insert(peer_id, verified);
        Ok(QuarantineOutcome::Quarantined {
            peer_id,
            epoch_id,
            recovered_a0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_receipt(
        epoch_id: u64,
        peer_id: [u8; 32],
        a0: u64,
        a1: u64,
        x1: u64,
        x2: u64,
    ) -> Result<[u8; SLASHING_RECEIPT_BYTES], DagQuarantineError> {
        let com = rln_id_commit_32(a0)?;
        let y1 = fp61_add(a0, fp61_mul(a1, x1));
        let y2 = fp61_add(a0, fp61_mul(a1, x2));
        let mut out = [0u8; SLASHING_RECEIPT_BYTES];
        out[0..4].copy_from_slice(&SLASHING_RECEIPT_MAGIC_BE.to_be_bytes());
        out[4..8].copy_from_slice(&SLASHING_RECEIPT_VERSION_FLAGS.to_be_bytes());
        out[8..16].copy_from_slice(&epoch_id.to_be_bytes());
        out[16..48].copy_from_slice(&peer_id);
        out[48..56].copy_from_slice(&x1.to_be_bytes());
        out[56..64].copy_from_slice(&y1.to_be_bytes());
        out[64..72].copy_from_slice(&x2.to_be_bytes());
        out[72..80].copy_from_slice(&y2.to_be_bytes());
        out[80..88].copy_from_slice(&a0.to_be_bytes());
        out[88..120].copy_from_slice(&com);
        let tag = fnv1a_64(&out[0..120]);
        out[120..128].copy_from_slice(&tag.to_be_bytes());
        Ok(out)
    }

    fn resign(buf: &mut [u8; SLASHING_RECEIPT_BYTES]) {
        let tag = fnv1a_64(&buf[0..120]);
        buf[120..128].copy_from_slice(&tag.to_be_bytes());
    }

    #[test]
    fn dag_fp61_inv_ct_invariants() {
        const {
            assert!(fp61_inv_ct(0) == 0);
            assert!(fp61_inv_ct(1) == 1);
            assert!(fp61_mul(3, fp61_inv_ct(3)) == 1);
            assert!(fp61_mul(P61 - 1, fp61_inv_ct(P61 - 1)) == 1);
        }
        assert_eq!(fp61_inv_ct(P61), 0);
        assert_eq!(fp61_mul(u64::MAX, fp61_inv_ct(u64::MAX)), 1);
    }

    #[test]
    fn dag_quarantine_applies_valid_receipt_and_preserves_honest() -> Result<(), DagQuarantineError> {
        let mut reg = QuarantineRegistry::new();
        let evil = [0xAAu8; 32];
        let honest = [0xBBu8; 32];
        let raw = build_receipt(12, evil, 0x0A0B_0C0D_0E0F_1122, 99991, 101, 202)?;
        let out = reg.apply_verified_slashing_receipt(&raw)?;
        assert_eq!(
            out,
            QuarantineOutcome::Quarantined {
                peer_id: evil,
                epoch_id: 12,
                recovered_a0: 0x0A0B_0C0D_0E0F_1122,
            }
        );
        assert!(reg.is_quarantined(&evil));
        assert!(!reg.is_quarantined(&honest));
        assert_eq!(reg.quarantined_count(), 1);
        assert!(reg.get_receipt(&evil).is_some());
        Ok(())
    }

    #[test]
    fn dag_quarantine_duplicate_receipt_idempotent() -> Result<(), DagQuarantineError> {
        let mut reg = QuarantineRegistry::new();
        let evil = [0xCCu8; 32];
        let raw = build_receipt(4, evil, 424242, 777, 1, 2)?;
        let first = reg.apply_verified_slashing_receipt(&raw)?;
        assert!(matches!(first, QuarantineOutcome::Quarantined { .. }));
        let second = reg.apply_verified_slashing_receipt(&raw)?;
        assert_eq!(second, QuarantineOutcome::AlreadyQuarantined { peer_id: evil });
        assert_eq!(reg.quarantined_count(), 1);
        Ok(())
    }

    #[test]
    fn dag_quarantine_rejects_bad_length_without_mutating() -> Result<(), DagQuarantineError> {
        let mut reg = QuarantineRegistry::new();
        let raw = build_receipt(1, [0x11u8; 32], 55, 66, 7, 8)?;
        assert_eq!(
            reg.apply_verified_slashing_receipt(&raw[..64]),
            Err(DagQuarantineError::InvalidReceiptLength)
        );
        assert_eq!(reg.quarantined_count(), 0);
        Ok(())
    }

    #[test]
    fn dag_quarantine_rejects_bad_magic_and_version() -> Result<(), DagQuarantineError> {
        let mut reg = QuarantineRegistry::new();
        let raw = build_receipt(2, [0x22u8; 32], 55, 66, 7, 8)?;
        let mut bad_magic = raw;
        bad_magic[3] ^= 1;
        resign(&mut bad_magic);
        assert_eq!(
            reg.apply_verified_slashing_receipt(&bad_magic),
            Err(DagQuarantineError::InvalidReceiptHeader)
        );
        let mut bad_ver = raw;
        bad_ver[5] ^= 1;
        resign(&mut bad_ver);
        assert_eq!(
            reg.apply_verified_slashing_receipt(&bad_ver),
            Err(DagQuarantineError::InvalidReceiptHeader)
        );
        assert_eq!(reg.quarantined_count(), 0);
        Ok(())
    }

    #[test]
    fn dag_quarantine_rejects_corrupted_fnv_without_mutating() -> Result<(), DagQuarantineError> {
        let mut reg = QuarantineRegistry::new();
        let mut raw = build_receipt(3, [0x33u8; 32], 123, 456, 9, 10)?;
        raw[120] ^= 0xFF;
        assert_eq!(
            reg.apply_verified_slashing_receipt(&raw),
            Err(DagQuarantineError::ReceiptChecksumMismatch)
        );
        assert_eq!(reg.quarantined_count(), 0);
        Ok(())
    }

    #[test]
    fn dag_quarantine_rejects_forged_a0_and_commitment() -> Result<(), DagQuarantineError> {
        let mut reg = QuarantineRegistry::new();
        let raw = build_receipt(5, [0x44u8; 32], 789, 321, 15, 30)?;
        let mut forged_a0 = raw;
        forged_a0[80..88].copy_from_slice(&790u64.to_be_bytes());
        resign(&mut forged_a0);
        assert_eq!(
            reg.apply_verified_slashing_receipt(&forged_a0),
            Err(DagQuarantineError::CommitmentVerificationFailed)
        );
        let mut forged_com = raw;
        forged_com[90] ^= 0x01;
        resign(&mut forged_com);
        assert_eq!(
            reg.apply_verified_slashing_receipt(&forged_com),
            Err(DagQuarantineError::CommitmentVerificationFailed)
        );
        assert_eq!(reg.quarantined_count(), 0);
        Ok(())
    }

    #[test]
    fn dag_quarantine_rejects_equal_x_and_noncanonical() -> Result<(), DagQuarantineError> {
        let mut reg = QuarantineRegistry::new();
        let raw = build_receipt(6, [0x55u8; 32], 999, 111, 50, 60)?;
        let mut eq_x = raw;
        eq_x[64..72].copy_from_slice(&50u64.to_be_bytes());
        resign(&mut eq_x);
        assert_eq!(
            reg.apply_verified_slashing_receipt(&eq_x),
            Err(DagQuarantineError::IdenticalSignalNotSlashable)
        );
        let mut oob = raw;
        oob[48..56].copy_from_slice(&P61.to_be_bytes());
        resign(&mut oob);
        assert_eq!(
            reg.apply_verified_slashing_receipt(&oob),
            Err(DagQuarantineError::NonCanonicalFieldElement)
        );
        assert_eq!(reg.quarantined_count(), 0);
        Ok(())
    }
}