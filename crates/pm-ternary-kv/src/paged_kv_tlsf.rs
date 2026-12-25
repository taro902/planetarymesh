use alloc::vec;
use alloc::vec::Vec;

use crate::{
    GIB_BYTES, KV_128K_FP16_BYTES, KV_128K_Q2_E8_BYTES, KV_BLOCK_TOKENS, KV_CONTEXT_128K,
    SAB_CL15_MAGIC, SAB_CL15_VERSION, SAB_CL15_WORD_COUNT, SAB_CL15_WORD_OFFSET, TernaryKvError,
};

pub const E8_GROUP_LEN: usize = 8;
pub const E8_PACKED_BYTES: usize = 2;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Q2E8Block {
    pub packed_bits: [u8; E8_PACKED_BYTES],
    pub scale_shift: u8,
}

impl Q2E8Block {
    pub fn quantize_8(vals: &[i16; E8_GROUP_LEN]) -> Self {
        let mut max_abs = 0u16;
        let mut i = 0usize;
        while i < E8_GROUP_LEN {
            let a = vals[i].unsigned_abs();
            if a > max_abs {
                max_abs = a;
            }
            i += 1;
        }
        let mut shift = 0u8;
        while shift < 12 && (max_abs >> shift) > 4 {
            shift += 1;
        }
        let mut bits_u16 = 0u16;
        let mut j = 0usize;
        while j < E8_GROUP_LEN {
            let scaled = vals[j] >> shift;
            let code: u16 = if scaled <= -2 {
                0
            } else if scaled < 0 {
                1
            } else if scaled < 2 {
                2
            } else {
                3
            };
            bits_u16 |= code << (2 * j);
            j += 1;
        }
        Self {
            packed_bits: bits_u16.to_le_bytes(),
            scale_shift: shift,
        }
    }

    pub const fn dequantize_8(&self) -> [i16; E8_GROUP_LEN] {
        let bits_u16 = u16::from_le_bytes(self.packed_bits);
        let mut out = [0i16; E8_GROUP_LEN];
        let mut j = 0usize;
        let shift = if self.scale_shift > 15 {
            15
        } else {
            self.scale_shift
        };
        while j < E8_GROUP_LEN {
            let code = ((bits_u16 >> (2 * j)) & 0x03) as i16;
            let level = (code * 2 - 3) as i32;
            let scaled = level << shift;
            out[j] = if scaled > (i16::MAX as i32) {
                i16::MAX
            } else if scaled < (i16::MIN as i32) {
                i16::MIN
            } else {
                scaled as i16
            };
            j += 1;
        }
        out
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Kv128kFootprint {
    pub context_tokens: u64,
    pub blocks_per_seq: u64,
    pub fp16_bytes: u64,
    pub q2_e8_bytes: u64,
    pub fp16_gib: u64,
    pub q2_e8_gib: u64,
    pub reduction_x100: u64,
}

impl Kv128kFootprint {
    pub const fn compute_128k() -> Self {
        let fp16_bytes = KV_128K_FP16_BYTES;
        let q2_e8_bytes = KV_128K_Q2_E8_BYTES;
        Self {
            context_tokens: KV_CONTEXT_128K,
            blocks_per_seq: KV_CONTEXT_128K / (KV_BLOCK_TOKENS as u64),
            fp16_bytes,
            q2_e8_bytes,
            fp16_gib: fp16_bytes / GIB_BYTES,
            q2_e8_gib: q2_e8_bytes / GIB_BYTES,
            reduction_x100: (fp16_bytes * 100) / q2_e8_bytes,
        }
    }

    pub const fn matches_locked_128k_target(&self) -> bool {
        self.blocks_per_seq == 8_192
            && self.fp16_gib == 40
            && self.q2_e8_gib == 5
            && self.reduction_x100 == 800
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KvPageTable {
    pub seq_id: u32,
    pub token_len: u32,
    pub block_ids: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PagedKvTlsfArena {
    total_blocks: usize,
    owners: Vec<u32>,
    free_stack: Vec<u32>,
    sequences: Vec<KvPageTable>,
    q2_storage: Vec<Q2E8Block>,
}

impl PagedKvTlsfArena {
    pub fn new(total_blocks: usize) -> Result<Self, TernaryKvError> {
        if total_blocks == 0 || total_blocks > (u32::MAX as usize) {
            return Err(TernaryKvError::InvalidDimension);
        }
        let mut free_stack = Vec::with_capacity(total_blocks);
        let mut idx = total_blocks;
        while idx > 0 {
            idx -= 1;
            free_stack.push(idx as u32);
        }
        Ok(Self {
            total_blocks,
            owners: vec![0u32; total_blocks],
            free_stack,
            sequences: Vec::new(),
            q2_storage: vec![
                Q2E8Block {
                    packed_bits: [0u8; 2],
                    scale_shift: 0,
                };
                total_blocks
            ],
        })
    }

    #[inline]
    pub const fn total_blocks(&self) -> usize {
        self.total_blocks
    }

    #[inline]
    pub fn free_blocks(&self) -> usize {
        self.free_stack.len()
    }

    #[inline]
    pub fn allocated_blocks(&self) -> usize {
        self.total_blocks - self.free_stack.len()
    }

    #[inline]
    pub fn active_sequences(&self) -> usize {
        self.sequences.len()
    }

    pub fn create_sequence(&mut self, seq_id: u32) -> Result<(), TernaryKvError> {
        if seq_id == 0 {
            return Err(TernaryKvError::InvalidSequenceId);
        }
        let mut i = 0usize;
        while i < self.sequences.len() {
            if self.sequences[i].seq_id == seq_id {
                return Err(TernaryKvError::SequenceAlreadyExists);
            }
            i += 1;
        }
        self.sequences.push(KvPageTable {
            seq_id,
            token_len: 0,
            block_ids: Vec::new(),
        });
        Ok(())
    }

    pub fn append_tokens(
        &mut self,
        seq_id: u32,
        num_tokens: u32,
        sample_kv: &[i16; E8_GROUP_LEN],
    ) -> Result<usize, TernaryKvError> {
        if seq_id == 0 {
            return Err(TernaryKvError::InvalidSequenceId);
        }
        let seq_pos = match self.find_seq_index(seq_id) {
            Some(p) => p,
            None => return Err(TernaryKvError::SequenceNotFound),
        };
        let new_len = self.sequences[seq_pos].token_len.saturating_add(num_tokens);
        let needed_blocks = (new_len as usize).div_ceil(KV_BLOCK_TOKENS);
        let current_blocks = self.sequences[seq_pos].block_ids.len();
        let to_alloc = needed_blocks.saturating_sub(current_blocks);
        if to_alloc > self.free_stack.len() {
            return Err(TernaryKvError::OutOfPhysicalBlocks);
        }
        let quant = Q2E8Block::quantize_8(sample_kv);
        let mut k = 0usize;
        while k < to_alloc {
            let block_id = match self.free_stack.pop() {
                Some(b) => b,
                None => return Err(TernaryKvError::OutOfPhysicalBlocks),
            };
            let b_idx = block_id as usize;
            if b_idx >= self.total_blocks || self.owners[b_idx] != 0 {
                return Err(TernaryKvError::BlockAliasingDetected);
            }
            self.owners[b_idx] = seq_id;
            self.q2_storage[b_idx] = quant;
            self.sequences[seq_pos].block_ids.push(block_id);
            k += 1;
        }
        self.sequences[seq_pos].token_len = new_len;
        Ok(self.sequences[seq_pos].block_ids.len())
    }

    pub fn free_sequence(&mut self, seq_id: u32) -> Result<usize, TernaryKvError> {
        let seq_pos = match self.find_seq_index(seq_id) {
            Some(p) => p,
            None => return Err(TernaryKvError::SequenceNotFound),
        };
        let table = self.sequences.swap_remove(seq_pos);
        let freed = table.block_ids.len();
        let mut i = 0usize;
        while i < freed {
            let b = table.block_ids[i] as usize;
            if b >= self.total_blocks || self.owners[b] != seq_id {
                return Err(TernaryKvError::BlockAliasingDetected);
            }
            self.owners[b] = 0;
            self.free_stack.push(table.block_ids[i]);
            i += 1;
        }
        Ok(freed)
    }

    pub fn page_table(&self, seq_id: u32) -> Result<&[u32], TernaryKvError> {
        let seq_pos = match self.find_seq_index(seq_id) {
            Some(p) => p,
            None => return Err(TernaryKvError::SequenceNotFound),
        };
        Ok(&self.sequences[seq_pos].block_ids)
    }

    pub fn read_q2_block(&self, phys_block: u32) -> Result<Q2E8Block, TernaryKvError> {
        let idx = phys_block as usize;
        if idx >= self.total_blocks {
            return Err(TernaryKvError::BlockOutOfBounds);
        }
        Ok(self.q2_storage[idx])
    }

    pub fn verify_no_aliasing(&self) -> Result<(), TernaryKvError> {
        let mut seen = vec![0u32; self.total_blocks];
        let mut s = 0usize;
        while s < self.sequences.len() {
            let seq_id = self.sequences[s].seq_id;
            if seq_id == 0 {
                return Err(TernaryKvError::InvalidSequenceId);
            }
            let mut p = 0usize;
            while p < self.sequences[s].block_ids.len() {
                let b = self.sequences[s].block_ids[p] as usize;
                if b >= self.total_blocks {
                    return Err(TernaryKvError::BlockOutOfBounds);
                }
                if seen[b] != 0 || self.owners[b] != seq_id {
                    return Err(TernaryKvError::BlockAliasingDetected);
                }
                seen[b] = seq_id;
                p += 1;
            }
            s += 1;
        }
        Ok(())
    }

    fn find_seq_index(&self, seq_id: u32) -> Option<usize> {
        let mut i = 0usize;
        while i < self.sequences.len() {
            if self.sequences[i].seq_id == seq_id {
                return Some(i);
            }
            i += 1;
        }
        None
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SabCl15TernaryKvTelemetry {
    pub magic: u32,
    pub version: u32,
    pub trits_per_byte: u32,
    pub lut4_entries: u32,
    pub kv_block_tokens: u32,
    pub total_kv_blocks: u32,
    pub allocated_kv_blocks: u32,
    pub active_sequences: u32,
    pub weight_reduction_x100: u32,
    pub kv_reduction_x100: u32,
    pub subgroups_enabled: u32,
    pub active_barriers: u32,
    pub active_shmem_elems: u32,
    pub aliasing_checks_passed: u32,
}

impl SabCl15TernaryKvTelemetry {
    pub fn write_to_sab_cl15(&self, sab_words: &mut [i32]) -> Result<(), TernaryKvError> {
        let end = SAB_CL15_WORD_OFFSET + SAB_CL15_WORD_COUNT;
        if sab_words.len() < end {
            return Err(TernaryKvError::InvalidTelemetryBuffer);
        }
        let base = SAB_CL15_WORD_OFFSET;
        sab_words[base] = self.magic as i32;
        sab_words[base + 1] = self.version as i32;
        sab_words[base + 2] = self.trits_per_byte as i32;
        sab_words[base + 3] = self.lut4_entries as i32;
        sab_words[base + 4] = self.kv_block_tokens as i32;
        sab_words[base + 5] = self.total_kv_blocks as i32;
        sab_words[base + 6] = self.allocated_kv_blocks as i32;
        sab_words[base + 7] = self.active_sequences as i32;
        sab_words[base + 8] = self.weight_reduction_x100 as i32;
        sab_words[base + 9] = self.kv_reduction_x100 as i32;
        sab_words[base + 10] = self.subgroups_enabled as i32;
        sab_words[base + 11] = self.active_barriers as i32;
        sab_words[base + 12] = self.active_shmem_elems as i32;
        sab_words[base + 13] = self.aliasing_checks_passed as i32;
        let mut i = 14usize;
        while i < SAB_CL15_WORD_COUNT {
            sab_words[base + i] = 0;
            i += 1;
        }
        Ok(())
    }

    pub fn read_from_sab_cl15(sab_words: &[i32]) -> Result<Self, TernaryKvError> {
        let end = SAB_CL15_WORD_OFFSET + SAB_CL15_WORD_COUNT;
        if sab_words.len() < end {
            return Err(TernaryKvError::InvalidTelemetryBuffer);
        }
        let base = SAB_CL15_WORD_OFFSET;
        let magic = sab_words[base] as u32;
        let version = sab_words[base + 1] as u32;
        if magic != SAB_CL15_MAGIC || version != SAB_CL15_VERSION {
            return Err(TernaryKvError::InvalidTelemetryHeader);
        }
        Ok(Self {
            magic,
            version,
            trits_per_byte: sab_words[base + 2] as u32,
            lut4_entries: sab_words[base + 3] as u32,
            kv_block_tokens: sab_words[base + 4] as u32,
            total_kv_blocks: sab_words[base + 5] as u32,
            allocated_kv_blocks: sab_words[base + 6] as u32,
            active_sequences: sab_words[base + 7] as u32,
            weight_reduction_x100: sab_words[base + 8] as u32,
            kv_reduction_x100: sab_words[base + 9] as u32,
            subgroups_enabled: sab_words[base + 10] as u32,
            active_barriers: sab_words[base + 11] as u32,
            active_shmem_elems: sab_words[base + 12] as u32,
            aliasing_checks_passed: sab_words[base + 13] as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ensure(cond: bool) -> Result<(), TernaryKvError> {
        if cond {
            Ok(())
        } else {
            Err(TernaryKvError::VerificationFailed)
        }
    }

    #[test]
    fn test_paged_kv_128k_footprint_and_no_aliasing() -> Result<(), TernaryKvError> {
        let fp = Kv128kFootprint::compute_128k();
        ensure(fp.matches_locked_128k_target())?;

        let mut arena = PagedKvTlsfArena::new(64)?;
        arena.create_sequence(1)?;
        arena.create_sequence(2)?;
        let sample_a = [-6i16, -2, 1, 5, -5, -1, 2, 6];
        let sample_b = [3i16, -3, 1, -1, 3, -3, 1, -1];

        let b1 = arena.append_tokens(1, 50, &sample_a)?;
        let b2 = arena.append_tokens(2, 64, &sample_b)?;
        ensure(b1 == 4 && b2 == 4)?;
        arena.verify_no_aliasing()?;

        let pt1 = arena.page_table(1)?;
        let q = arena.read_q2_block(pt1[0])?;
        let dq = q.dequantize_8();
        ensure(dq[0] < 0 && dq[3] > 0)?;

        let freed = arena.free_sequence(1)?;
        ensure(freed == 4 && arena.free_blocks() == 60)?;
        arena.verify_no_aliasing()
    }

    #[test]
    fn test_q2e8_dequantize_handles_corrupted_scale_shift() {
        let blk = Q2E8Block {
            packed_bits: [0xE4, 0x1B],
            scale_shift: 255,
        };
        let dq = blk.dequantize_8();
        assert_eq!(dq[0], i16::MIN);
        assert_eq!(dq[3], i16::MAX);
        for sh in 13u8..=255u8 {
            let b = Q2E8Block {
                packed_bits: [0xE4, 0x1B],
                scale_shift: sh,
            };
            let _ = b.dequantize_8();
        }
    }
}