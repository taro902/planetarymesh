use alloc::vec;
use alloc::vec::Vec;

use crate::{Fp61Ext2, PcdError, blake3_hash_two_nodes};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CompressedCoset3 {
    pub siblings: [Fp61Ext2; 3],
}

impl CompressedCoset3 {
    pub const WIRE_LEN: usize = 48;

    pub fn from_coset4(coset: &[Fp61Ext2; 4], omit_slot: usize) -> Result<Self, PcdError> {
        if omit_slot >= 4 {
            return Err(PcdError::InvalidSlotIndex);
        }
        let mut siblings = [Fp61Ext2::ZERO; 3];
        let mut dst = 0usize;
        let mut s = 0usize;
        while s < 4 {
            if s != omit_slot {
                siblings[dst] = coset[s];
                dst += 1;
            }
            s += 1;
        }
        Ok(Self { siblings })
    }

    pub fn reconstruct_coset4(
        &self,
        known_slot: usize,
        known_val: Fp61Ext2,
    ) -> Result<[Fp61Ext2; 4], PcdError> {
        if known_slot >= 4 {
            return Err(PcdError::InvalidSlotIndex);
        }
        let mut out = [Fp61Ext2::ZERO; 4];
        let mut src = 0usize;
        let mut s = 0usize;
        while s < 4 {
            if s == known_slot {
                out[s] = known_val;
            } else {
                out[s] = self.siblings[src];
                src += 1;
            }
            s += 1;
        }
        Ok(out)
    }

    pub fn to_bytes(&self) -> [u8; Self::WIRE_LEN] {
        let mut out = [0u8; Self::WIRE_LEN];
        let mut k = 0usize;
        while k < 3 {
            let b = self.siblings[k].to_le_bytes();
            let mut j = 0usize;
            while j < 16 {
                out[k * 16 + j] = b[j];
                j += 1;
            }
            k += 1;
        }
        out
    }

    pub fn from_bytes(inp: &[u8]) -> Result<Self, PcdError> {
        if inp.len() < Self::WIRE_LEN {
            return Err(PcdError::InvalidProofEncoding);
        }
        let mut siblings = [Fp61Ext2::ZERO; 3];
        let mut k = 0usize;
        while k < 3 {
            let mut b = [0u8; 16];
            let mut j = 0usize;
            while j < 16 {
                b[j] = inp[k * 16 + j];
                j += 1;
            }
            siblings[k] = Fp61Ext2::from_le_bytes(&b)?;
            k += 1;
        }
        Ok(Self { siblings })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DedupMerkleMultiProof {
    pub sibling_hashes: Vec<[u8; 32]>,
}

impl DedupMerkleMultiProof {
    pub fn byte_len(&self) -> usize {
        2 + self.sibling_hashes.len() * 32
    }

    pub fn encode_into(&self, out: &mut Vec<u8>) -> Result<(), PcdError> {
        if self.sibling_hashes.len() > u16::MAX as usize {
            return Err(PcdError::InvalidProofEncoding);
        }
        out.extend_from_slice(&(self.sibling_hashes.len() as u16).to_be_bytes());
        let mut i = 0usize;
        while i < self.sibling_hashes.len() {
            out.extend_from_slice(&self.sibling_hashes[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn decode_from(inp: &[u8], cursor: &mut usize) -> Result<Self, PcdError> {
        if cursor.checked_add(2).is_none_or(|end| end > inp.len()) {
            return Err(PcdError::InvalidProofEncoding);
        }
        let count = u16::from_be_bytes([inp[*cursor], inp[*cursor + 1]]) as usize;
        *cursor += 2;
        let bytes_needed = count
            .checked_mul(32)
            .ok_or(PcdError::InvalidProofEncoding)?;
        if cursor
            .checked_add(bytes_needed)
            .is_none_or(|end| end > inp.len())
        {
            return Err(PcdError::InvalidProofEncoding);
        }
        let mut sibling_hashes = Vec::with_capacity(count);
        let mut i = 0usize;
        while i < count {
            let mut h = [0u8; 32];
            let mut j = 0usize;
            while j < 32 {
                h[j] = inp[*cursor + j];
                j += 1;
            }
            *cursor += 32;
            sibling_hashes.push(h);
            i += 1;
        }
        Ok(Self { sibling_hashes })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DedupMerkleTree {
    num_leaves: usize,
    height: u8,
    nodes: Vec<[u8; 32]>,
}

impl DedupMerkleTree {
    pub fn build(leaf_hashes: &[[u8; 32]]) -> Result<Self, PcdError> {
        let n = leaf_hashes.len();
        if n == 0 || !n.is_power_of_two() || n > (1usize << 20) {
            return Err(PcdError::InvalidDimension);
        }
        let height = n.trailing_zeros() as u8;
        let mut nodes = vec![[0u8; 32]; 2 * n];
        let mut i = 0usize;
        while i < n {
            nodes[n + i] = leaf_hashes[i];
            i += 1;
        }
        let mut idx = n - 1;
        while idx >= 1 {
            nodes[idx] = blake3_hash_two_nodes(&nodes[2 * idx], &nodes[2 * idx + 1]);
            idx -= 1;
        }
        Ok(Self {
            num_leaves: n,
            height,
            nodes,
        })
    }

    #[inline]
    pub fn root(&self) -> [u8; 32] {
        self.nodes[1]
    }

    #[inline]
    pub const fn height(&self) -> u8 {
        self.height
    }

    pub fn open_multi_dedup(
        &self,
        leaf_indices: &[usize],
    ) -> Result<DedupMerkleMultiProof, PcdError> {
        if leaf_indices.is_empty() {
            return Err(PcdError::InvalidCosetIndex);
        }
        let mut cur = Vec::with_capacity(leaf_indices.len());
        let mut i = 0usize;
        while i < leaf_indices.len() {
            if leaf_indices[i] >= self.num_leaves {
                return Err(PcdError::InvalidCosetIndex);
            }
            cur.push(leaf_indices[i]);
            i += 1;
        }
        sort_and_dedup_usize(&mut cur);

        let mut sibling_hashes = Vec::new();
        let mut level_size = self.num_leaves;
        let mut lvl = 0u8;
        while lvl < self.height {
            let mut next = Vec::with_capacity(cur.len());
            let mut pos = 0usize;
            while pos < cur.len() {
                let idx = cur[pos];
                if (idx & 1) == 0 && pos + 1 < cur.len() && cur[pos + 1] == idx + 1 {
                    next.push(idx >> 1);
                    pos += 2;
                } else if (idx & 1) == 0 {
                    sibling_hashes.push(self.nodes[level_size + idx + 1]);
                    next.push(idx >> 1);
                    pos += 1;
                } else {
                    sibling_hashes.push(self.nodes[level_size + idx - 1]);
                    next.push(idx >> 1);
                    pos += 1;
                }
            }
            cur = next;
            level_size >>= 1;
            lvl += 1;
        }
        Ok(DedupMerkleMultiProof { sibling_hashes })
    }
}

pub fn verify_multi_dedup(
    root: &[u8; 32],
    height: u8,
    leaf_indices: &[usize],
    leaf_hashes: &[[u8; 32]],
    proof: &DedupMerkleMultiProof,
) -> Result<(), PcdError> {
    if height == 0
        || height > 20
        || leaf_indices.is_empty()
        || leaf_indices.len() != leaf_hashes.len()
    {
        return Err(PcdError::MerkleProofInvalid);
    }
    let num_leaves = 1usize << height;
    let mut pairs: Vec<(usize, [u8; 32])> = Vec::with_capacity(leaf_indices.len());
    let mut i = 0usize;
    while i < leaf_indices.len() {
        if leaf_indices[i] >= num_leaves {
            return Err(PcdError::InvalidCosetIndex);
        }
        pairs.push((leaf_indices[i], leaf_hashes[i]));
        i += 1;
    }
    sort_pairs_by_idx(&mut pairs)?;

    let mut cur = pairs;
    let mut cursor = 0usize;
    let mut lvl = 0u8;
    while lvl < height {
        let mut next: Vec<(usize, [u8; 32])> = Vec::with_capacity(cur.len());
        let mut pos = 0usize;
        while pos < cur.len() {
            let (idx, h) = cur[pos];
            if (idx & 1) == 0 && pos + 1 < cur.len() && cur[pos + 1].0 == idx + 1 {
                let parent_h = blake3_hash_two_nodes(&h, &cur[pos + 1].1);
                next.push((idx >> 1, parent_h));
                pos += 2;
            } else if (idx & 1) == 0 {
                if cursor >= proof.sibling_hashes.len() {
                    return Err(PcdError::MerkleProofInvalid);
                }
                let sib = proof.sibling_hashes[cursor];
                cursor += 1;
                next.push((idx >> 1, blake3_hash_two_nodes(&h, &sib)));
                pos += 1;
            } else {
                if cursor >= proof.sibling_hashes.len() {
                    return Err(PcdError::MerkleProofInvalid);
                }
                let sib = proof.sibling_hashes[cursor];
                cursor += 1;
                next.push((idx >> 1, blake3_hash_two_nodes(&sib, &h)));
                pos += 1;
            }
        }
        cur = next;
        lvl += 1;
    }

    if cursor != proof.sibling_hashes.len() || cur.len() != 1 || cur[0].0 != 0 || cur[0].1 != *root
    {
        return Err(PcdError::MerkleProofInvalid);
    }
    Ok(())
}

#[inline]
pub const fn whir_next_coset_target(
    coset_idx: usize,
    curr_cosets: usize,
    next_cosets: usize,
) -> Result<(usize, usize), PcdError> {
    if coset_idx >= curr_cosets || next_cosets == 0 || curr_cosets != next_cosets * 2 {
        return Err(PcdError::InvalidCosetIndex);
    }
    let double_idx = coset_idx * 2;
    let next_coset = double_idx % next_cosets;
    let slot = double_idx / next_cosets;
    if slot >= 4 {
        return Err(PcdError::InvalidSlotIndex);
    }
    Ok((next_coset, slot))
}

fn sort_and_dedup_usize(v: &mut Vec<usize>) {
    let mut i = 1usize;
    while i < v.len() {
        let key = v[i];
        let mut j = i;
        while j > 0 && v[j - 1] > key {
            v[j] = v[j - 1];
            j -= 1;
        }
        v[j] = key;
        i += 1;
    }
    let mut write = 0usize;
    let mut read = 0usize;
    while read < v.len() {
        if write == 0 || v[read] != v[write - 1] {
            v[write] = v[read];
            write += 1;
        }
        read += 1;
    }
    v.truncate(write);
}

fn sort_pairs_by_idx(pairs: &mut Vec<(usize, [u8; 32])>) -> Result<(), PcdError> {
    let mut i = 1usize;
    while i < pairs.len() {
        let key = pairs[i];
        let mut j = i;
        while j > 0 && pairs[j - 1].0 > key.0 {
            pairs[j] = pairs[j - 1];
            j -= 1;
        }
        pairs[j] = key;
        i += 1;
    }
    let mut write = 0usize;
    let mut read = 0usize;
    while read < pairs.len() {
        if write == 0 || pairs[read].0 != pairs[write - 1].0 {
            pairs[write] = pairs[read];
            write += 1;
        } else if pairs[read].1 != pairs[write - 1].1 {
            return Err(PcdError::MerkleProofInvalid);
        }
        read += 1;
    }
    pairs.truncate(write);
    Ok(())
}
