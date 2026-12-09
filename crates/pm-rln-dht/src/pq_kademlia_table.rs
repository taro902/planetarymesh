use alloc::vec;
use alloc::vec::Vec;

use pm_pq_sig_mixnet::pq_consensus_sig::MLDSA65_PK_BYTES;

use crate::RlnDhtError;

pub const KAD_ID_BITS: usize = 256;
pub const KAD_ID_BYTES: usize = 32;
pub const KAD_K: usize = 20;
pub const KAD_ALPHA: usize = 3;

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

pub fn blake3_compress_cv(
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
        cv = blake3_compress_cv(cv, words, chunk_idx as u32, slice.len() as u32, flags);
    }
    let mut out = [0u8; 32];
    for (i, w) in cv.iter().enumerate() {
        let b = i * 4;
        out[b..b + 4].copy_from_slice(&w.to_le_bytes());
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct NodeId256(pub [u8; KAD_ID_BYTES]);

impl NodeId256 {
    pub fn from_mldsa65_pk(pk_bytes: &[u8]) -> Result<Self, RlnDhtError> {
        if pk_bytes.len() != MLDSA65_PK_BYTES {
            return Err(RlnDhtError::InvalidPublicKeyLength);
        }
        Ok(Self(blake3_hash_domain_bytes(0x4B41_4436, pk_bytes)))
    }

    pub fn xor_distance(&self, other: &Self) -> [u8; KAD_ID_BYTES] {
        let mut dist = [0u8; KAD_ID_BYTES];
        for (slot, (&a, &b)) in dist.iter_mut().zip(self.0.iter().zip(other.0.iter())) {
            *slot = a ^ b;
        }
        dist
    }

    pub fn leading_zeros_256(dist: &[u8; KAD_ID_BYTES]) -> usize {
        let mut lz: usize = 0;
        for &byte in dist {
            if byte == 0 {
                lz += 8;
            } else {
                lz += byte.leading_zeros() as usize;
                break;
            }
        }
        lz
    }

    pub fn bucket_index(&self, peer: &Self) -> Option<usize> {
        let dist = self.xor_distance(peer);
        let lz = Self::leading_zeros_256(&dist);
        if lz >= KAD_ID_BITS {
            None
        } else {
            Some(KAD_ID_BITS - 1 - lz)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KadPeerEntry {
    pub node_id: NodeId256,
    pub rln_identity_commitment: u64,
    pub last_seen_epoch: u64,
    pub endpoint_hash: u64,
}

pub struct PqKademliaTable {
    local_id: NodeId256,
    buckets: Vec<Vec<KadPeerEntry>>,
    slashed_commitments: Vec<u64>,
}

impl PqKademliaTable {
    pub fn new(local_id: NodeId256) -> Self {
        Self {
            local_id,
            buckets: vec![Vec::new(); KAD_ID_BITS],
            slashed_commitments: Vec::new(),
        }
    }

    pub fn local_id(&self) -> NodeId256 {
        self.local_id
    }

    pub fn is_slashed(&self, rln_commitment: u64) -> bool {
        self.slashed_commitments.contains(&rln_commitment)
    }

    pub fn insert_or_touch(&mut self, peer: KadPeerEntry) -> Result<bool, RlnDhtError> {
        if self.is_slashed(peer.rln_identity_commitment) {
            return Err(RlnDhtError::PeerSlashed);
        }
        let b_idx = self
            .local_id
            .bucket_index(&peer.node_id)
            .ok_or(RlnDhtError::SelfPeerNotAllowed)?;
        let bucket = &mut self.buckets[b_idx];
        if let Some(pos) = bucket.iter().position(|e| e.node_id == peer.node_id) {
            bucket.remove(pos);
            bucket.push(peer);
            return Ok(false);
        }
        if bucket.len() >= KAD_K {
            bucket.remove(0);
        }
        bucket.push(peer);
        Ok(true)
    }

    pub fn slash_and_prune_by_commitment(&mut self, rln_commitment: u64) -> usize {
        if !self.slashed_commitments.contains(&rln_commitment) {
            self.slashed_commitments.push(rln_commitment);
        }
        let mut removed: usize = 0;
        for bucket in &mut self.buckets {
            let before = bucket.len();
            bucket.retain(|e| e.rln_identity_commitment != rln_commitment);
            removed += before - bucket.len();
        }
        removed
    }

    pub fn find_closest(&self, target: &NodeId256, count: usize) -> Vec<KadPeerEntry> {
        let mut all_peers: Vec<KadPeerEntry> = Vec::new();
        for bucket in &self.buckets {
            all_peers.extend_from_slice(bucket);
        }
        all_peers.sort_by(|a, b| {
            let da = target.xor_distance(&a.node_id);
            let db = target.xor_distance(&b.node_id);
            da.cmp(&db).then_with(|| a.node_id.cmp(&b.node_id))
        });
        all_peers.truncate(count);
        all_peers
    }

    pub fn find_alpha_closest(&self, target: &NodeId256) -> Vec<KadPeerEntry> {
        self.find_closest(target, KAD_ALPHA)
    }

    pub fn find_k_closest(&self, target: &NodeId256) -> Vec<KadPeerEntry> {
        self.find_closest(target, KAD_K)
    }

    pub fn total_peers(&self) -> usize {
        self.buckets.iter().map(Vec::len).sum()
    }

    pub fn non_empty_buckets(&self) -> usize {
        self.buckets.iter().filter(|b| !b.is_empty()).count()
    }

    pub fn verify_bucket_invariants(&self) -> bool {
        for (idx, bucket) in self.buckets.iter().enumerate() {
            if bucket.len() > KAD_K {
                return false;
            }
            for peer in bucket {
                if self.is_slashed(peer.rln_identity_commitment) {
                    return false;
                }
                if self.local_id.bucket_index(&peer.node_id) != Some(idx) {
                    return false;
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_pq_kademlia_mldsa65_binding_kbucket_cap_and_pruning() -> Result<(), RlnDhtError> {
        let local_pk = vec![0x11u8; MLDSA65_PK_BYTES];
        let local_id = NodeId256::from_mldsa65_pk(&local_pk)?;
        let mut table = PqKademliaTable::new(local_id);

        assert_eq!(
            NodeId256::from_mldsa65_pk(&[0u8; 32]),
            Err(RlnDhtError::InvalidPublicKeyLength)
        );
        assert_eq!(local_id.bucket_index(&local_id), None);

        for i in 0u8..30u8 {
            let mut id_bytes = local_id.0;
            id_bytes[0] ^= 0x80;
            id_bytes[31] ^= i.wrapping_add(1);
            let peer = KadPeerEntry {
                node_id: NodeId256(id_bytes),
                rln_identity_commitment: 1_000 + u64::from(i),
                last_seen_epoch: 1,
                endpoint_hash: u64::from(i),
            };
            table.insert_or_touch(peer)?;
        }
        assert_eq!(table.total_peers(), KAD_K);
        assert!(table.verify_bucket_invariants());

        let alpha_peers = table.find_alpha_closest(&local_id);
        assert_eq!(alpha_peers.len(), KAD_ALPHA);

        let pruned = table.slash_and_prune_by_commitment(1_025);
        assert_eq!(pruned, 1);
        assert_eq!(table.total_peers(), KAD_K - 1);
        assert!(table.verify_bucket_invariants());

        let mut banned_id = local_id.0;
        banned_id[0] ^= 0x40;
        assert_eq!(
            table.insert_or_touch(KadPeerEntry {
                node_id: NodeId256(banned_id),
                rln_identity_commitment: 1_025,
                last_seen_epoch: 2,
                endpoint_hash: 99,
            }),
            Err(RlnDhtError::PeerSlashed)
        );
        Ok(())
    }
}