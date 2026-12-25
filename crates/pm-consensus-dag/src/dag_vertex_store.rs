use crate::MAX_WIRE_PAYLOAD_BYTES;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use pm_zk_sumcheck::transcript_blake3::blake3_hash;

pub const MAX_PARENTS_PER_VERTEX: usize = 24;
pub const MAX_BATCH_DIGESTS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DagVertex {
    pub epoch: u64,
    pub round: u64,
    pub author_idx: u16,
    pub parents: Vec<[u8; 32]>,
    pub batch_digests: Vec<[u8; 32]>,
    pub frost_sig_64: [u8; 64],
    pub signer_bitmap: [u8; 8],
    pub digest: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EquivocationEvidence {
    pub epoch: u64,
    pub round: u64,
    pub author_idx: u16,
    pub existing_digest: [u8; 32],
    pub conflicting_digest: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InsertVertexResult {
    Inserted([u8; 32]),
    AlreadyPresent([u8; 32]),
    EquivocationDetected(EquivocationEvidence),
    MissingParents,
    InsufficientQuorum,
    InvalidAuthor,
    DigestMismatch,
}

pub const fn max_byzantine_faults(committee_size: usize) -> usize {
    if committee_size == 0 {
        0
    } else {
        (committee_size - 1) / 3
    }
}

pub const fn quorum_threshold(committee_size: usize) -> usize {
    committee_size - max_byzantine_faults(committee_size)
}

pub const fn bitmap_popcount(bitmap: &[u8; 8]) -> usize {
    let mut total = 0usize;
    let mut i = 0usize;
    while i < 8 {
        total += bitmap[i].count_ones() as usize;
        i += 1;
    }
    total
}

impl DagVertex {
    pub fn compute_digest(
        epoch: u64,
        round: u64,
        author_idx: u16,
        parents: &[[u8; 32]],
        batch_digests: &[[u8; 32]],
    ) -> [u8; 32] {
        let mut buf = Vec::with_capacity(26 + (parents.len() + batch_digests.len()) * 32);
        buf.extend_from_slice(b"pm-dag-v1:");
        buf.extend_from_slice(&epoch.to_le_bytes());
        buf.extend_from_slice(&round.to_le_bytes());
        buf.extend_from_slice(&author_idx.to_le_bytes());
        buf.extend_from_slice(&(parents.len() as u16).to_le_bytes());
        for p in parents.iter() {
            buf.extend_from_slice(p);
        }
        buf.extend_from_slice(&(batch_digests.len() as u16).to_le_bytes());
        for d in batch_digests.iter() {
            buf.extend_from_slice(d);
        }
        blake3_hash(&buf)
    }

    pub fn new(
        epoch: u64,
        round: u64,
        author_idx: u16,
        mut parents: Vec<[u8; 32]>,
        batch_digests: Vec<[u8; 32]>,
        frost_sig_64: [u8; 64],
        signer_bitmap: [u8; 8],
    ) -> Self {
        parents.sort();
        parents.dedup();
        let digest = Self::compute_digest(epoch, round, author_idx, &parents, &batch_digests);
        Self {
            epoch,
            round,
            author_idx,
            parents,
            batch_digests,
            frost_sig_64,
            signer_bitmap,
            digest,
        }
    }

    pub fn wire_byte_len(&self) -> usize {
        92 + (self.parents.len() + self.batch_digests.len()) * 32
    }

    pub fn fits_single_wire_frame(&self) -> bool {
        self.wire_byte_len() <= MAX_WIRE_PAYLOAD_BYTES
    }
}

#[derive(Clone, Debug)]
pub struct DagVertexStore {
    pub epoch: u64,
    pub committee_size: usize,
    pub vertices_by_digest: BTreeMap<[u8; 32], DagVertex>,
    pub author_index: BTreeMap<(u64, u16), [u8; 32]>,
    pub round_digests: BTreeMap<u64, Vec<[u8; 32]>>,
    pub slashed_authors: Vec<u16>,
}

impl DagVertexStore {
    pub fn new(epoch: u64, committee_size: usize) -> Option<Self> {
        if !(4..=64).contains(&committee_size) {
            return None;
        }
        Some(Self {
            epoch,
            committee_size,
            vertices_by_digest: BTreeMap::new(),
            author_index: BTreeMap::new(),
            round_digests: BTreeMap::new(),
            slashed_authors: Vec::new(),
        })
    }

    pub fn insert(&mut self, vertex: DagVertex) -> InsertVertexResult {
        if vertex.epoch != self.epoch || (vertex.author_idx as usize) >= self.committee_size {
            return InsertVertexResult::InvalidAuthor;
        }
        if vertex.parents.len() > MAX_PARENTS_PER_VERTEX
            || vertex.batch_digests.len() > MAX_BATCH_DIGESTS
        {
            return InsertVertexResult::InvalidAuthor;
        }
        let expected = DagVertex::compute_digest(
            vertex.epoch,
            vertex.round,
            vertex.author_idx,
            &vertex.parents,
            &vertex.batch_digests,
        );
        if expected != vertex.digest {
            return InsertVertexResult::DigestMismatch;
        }

        let quorum = quorum_threshold(self.committee_size);
        if self.committee_size == 0 || self.committee_size > 64 {
            return InsertVertexResult::InsufficientQuorum;
        }
        for bit_idx in self.committee_size..64 {
            if ((vertex.signer_bitmap[bit_idx >> 3] >> (bit_idx & 7)) & 1) != 0 {
                return InsertVertexResult::InsufficientQuorum;
            }
        }
        if bitmap_popcount(&vertex.signer_bitmap) < quorum {
            return InsertVertexResult::InsufficientQuorum;
        }

        if let Some(&existing_digest) = self.author_index.get(&(vertex.round, vertex.author_idx)) {
            if existing_digest == vertex.digest {
                return InsertVertexResult::AlreadyPresent(existing_digest);
            }
            if !self.slashed_authors.contains(&vertex.author_idx) {
                self.slashed_authors.push(vertex.author_idx);
            }
            return InsertVertexResult::EquivocationDetected(EquivocationEvidence {
                epoch: vertex.epoch,
                round: vertex.round,
                author_idx: vertex.author_idx,
                existing_digest,
                conflicting_digest: vertex.digest,
            });
        }

        if vertex.round > 0 {
            if vertex.parents.len() < quorum || !vertex.parents.windows(2).all(|w| w[0] < w[1]) {
                return InsertVertexResult::MissingParents;
            }
            for parent_dig in vertex.parents.iter() {
                let Some(parent_v) = self.vertices_by_digest.get(parent_dig) else {
                    return InsertVertexResult::MissingParents;
                };
                if parent_v.round.checked_add(1) != Some(vertex.round) {
                    return InsertVertexResult::MissingParents;
                }
            }
        } else if !vertex.parents.is_empty() {
            return InsertVertexResult::MissingParents;
        }

        let dig = vertex.digest;
        let r = vertex.round;
        let author = vertex.author_idx;
        self.author_index.insert((r, author), dig);
        self.round_digests.entry(r).or_default().push(dig);
        self.vertices_by_digest.insert(dig, vertex);
        InsertVertexResult::Inserted(dig)
    }

    pub fn get(&self, digest: &[u8; 32]) -> Option<&DagVertex> {
        self.vertices_by_digest.get(digest)
    }

    pub fn get_by_round_author(&self, round: u64, author_idx: u16) -> Option<&DagVertex> {
        let dig = self.author_index.get(&(round, author_idx))?;
        self.vertices_by_digest.get(dig)
    }

    pub fn vertices_in_round(&self, round: u64) -> &[[u8; 32]] {
        match self.round_digests.get(&round) {
            Some(v) => v.as_slice(),
            None => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dag_store_enforces_quorum_and_detects_equivocation() {
        let Some(mut store) = DagVertexStore::new(1, 4) else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert_eq!(quorum_threshold(4), 3);
        let bitmap_3 = [0b0000_0111, 0, 0, 0, 0, 0, 0, 0];
        let v0 = DagVertex::new(1, 0, 0, Vec::new(), alloc::vec![[1u8; 32]], [0u8; 64], bitmap_3);
        assert!(v0.fits_single_wire_frame());
        assert_eq!(store.insert(v0.clone()), InsertVertexResult::Inserted(v0.digest));
        assert_eq!(store.insert(v0.clone()), InsertVertexResult::AlreadyPresent(v0.digest));

        let v0_evil = DagVertex::new(1, 0, 0, Vec::new(), alloc::vec![[2u8; 32]], [0u8; 64], bitmap_3);
        let res = store.insert(v0_evil);
        assert!(matches!(res, InsertVertexResult::EquivocationDetected(_)));
        assert!(store.slashed_authors.contains(&0));
    }
}