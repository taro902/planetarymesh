pub const TLSF_MIN_BLOCK_BYTES: usize = 256;
pub const TLSF_FL_MIN_SHIFT: u32 = 8;
pub const TLSF_SL_BITS: u32 = 4;
pub const TLSF_SL_COUNT: usize = 1 << TLSF_SL_BITS;
pub const TLSF_FL_COUNT: usize = 20;
pub const TLSF_MAX_POOL_BYTES: usize = 1usize << (TLSF_FL_MIN_SHIFT + (TLSF_FL_COUNT as u32) - 1);

const NONE_IDX: u16 = u16::MAX;
const FLAG_IN_USE: u16 = 1 << 0;
const FLAG_ALLOCATED: u16 = 1 << 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TlsfError {
    ZeroSizeRequest,
    InvalidPoolSize { size: usize },
    OutOfMemory,
    BlockPoolExhausted,
    InvalidHandle,
    DoubleFree,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TlsfAllocation {
    pub block_index: u16,
    pub generation: u16,
    pub offset: usize,
    pub size: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TlsfStats {
    pub pool_size: usize,
    pub allocated_bytes: usize,
    pub free_bytes: usize,
    pub active_allocations: usize,
    pub total_blocks: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BlockHeader {
    offset: u32,
    size: u32,
    prev_phys: u16,
    next_phys: u16,
    prev_free: u16,
    next_free: u16,
    flags: u16,
    generation: u16,
}

impl BlockHeader {
    const EMPTY: Self = Self {
        offset: 0,
        size: 0,
        prev_phys: NONE_IDX,
        next_phys: NONE_IDX,
        prev_free: NONE_IDX,
        next_free: NONE_IDX,
        flags: 0,
        generation: 0,
    };

    const fn is_in_use(self) -> bool {
        (self.flags & FLAG_IN_USE) != 0
    }

    const fn is_allocated(self) -> bool {
        (self.flags & FLAG_ALLOCATED) != 0
    }

    const fn is_free_block(self) -> bool {
        self.is_in_use() && !self.is_allocated()
    }
}

#[must_use]
pub const fn align_up_256(size: usize) -> Option<usize> {
    let min_sz = if size < TLSF_MIN_BLOCK_BYTES {
        TLSF_MIN_BLOCK_BYTES
    } else {
        size
    };
    match min_sz.checked_add(TLSF_MIN_BLOCK_BYTES - 1) {
        Some(s) => Some(s & !(TLSF_MIN_BLOCK_BYTES - 1)),
        None => None,
    }
}

#[must_use]
pub const fn tlsf_mapping_insert(size: usize) -> Option<(usize, usize)> {
    if size < TLSF_MIN_BLOCK_BYTES || size > TLSF_MAX_POOL_BYTES {
        return None;
    }
    let fl_raw = (usize::BITS - 1) - size.leading_zeros();
    if fl_raw < TLSF_FL_MIN_SHIFT {
        return None;
    }
    let fl = (fl_raw - TLSF_FL_MIN_SHIFT) as usize;
    if fl >= TLSF_FL_COUNT {
        return None;
    }
    let sl = (size >> (fl_raw - TLSF_SL_BITS)) ^ TLSF_SL_COUNT;
    Some((fl, sl))
}

#[must_use]
pub const fn tlsf_mapping_search(size: usize) -> Option<(usize, usize)> {
    if size < TLSF_MIN_BLOCK_BYTES || size > TLSF_MAX_POOL_BYTES {
        return None;
    }
    let fl_raw = (usize::BITS - 1) - size.leading_zeros();
    let step_mask = (1usize << (fl_raw - TLSF_SL_BITS)) - 1;
    let rounded = if (size & step_mask) == 0 {
        size
    } else {
        match size.checked_add(step_mask) {
            Some(v) => v & !step_mask,
            None => return None,
        }
    };
    tlsf_mapping_insert(rounded)
}

pub struct TlsfAllocator<const MAX_BLOCKS: usize> {
    pool_size: usize,
    fl_bitmap: u32,
    sl_bitmaps: [u16; TLSF_FL_COUNT],
    free_heads: [[u16; TLSF_SL_COUNT]; TLSF_FL_COUNT],
    blocks: [BlockHeader; MAX_BLOCKS],
    free_slot_head: u16,
    allocated_bytes: usize,
    active_allocations: usize,
    total_blocks: usize,
}

impl<const MAX_BLOCKS: usize> TlsfAllocator<MAX_BLOCKS> {
    #[must_use]
    pub fn try_new(pool_size: usize) -> Result<Self, TlsfError> {
        if MAX_BLOCKS < 2
            || MAX_BLOCKS > (NONE_IDX as usize)
            || !(TLSF_MIN_BLOCK_BYTES..=TLSF_MAX_POOL_BYTES).contains(&pool_size)
            || (pool_size & (TLSF_MIN_BLOCK_BYTES - 1)) != 0
            || pool_size > (u32::MAX as usize)
        {
            return Err(TlsfError::InvalidPoolSize { size: pool_size });
        }

        let mut alloc = Self {
            pool_size,
            fl_bitmap: 0,
            sl_bitmaps: [0; TLSF_FL_COUNT],
            free_heads: [[NONE_IDX; TLSF_SL_COUNT]; TLSF_FL_COUNT],
            blocks: [BlockHeader::EMPTY; MAX_BLOCKS],
            free_slot_head: 1,
            allocated_bytes: 0,
            active_allocations: 0,
            total_blocks: 1,
        };

        let mut i = 1usize;
        while i < MAX_BLOCKS {
            let next = if i + 1 < MAX_BLOCKS {
                (i + 1) as u16
            } else {
                NONE_IDX
            };
            alloc.blocks[i].next_free = next;
            i += 1;
        }

        alloc.blocks[0] = BlockHeader {
            offset: 0,
            size: pool_size as u32,
            prev_phys: NONE_IDX,
            next_phys: NONE_IDX,
            prev_free: NONE_IDX,
            next_free: NONE_IDX,
            flags: FLAG_IN_USE,
            generation: 1,
        };
        alloc.insert_free_list(0);
        Ok(alloc)
    }

    #[must_use]
    pub const fn stats(&self) -> TlsfStats {
        TlsfStats {
            pool_size: self.pool_size,
            allocated_bytes: self.allocated_bytes,
            free_bytes: self.pool_size - self.allocated_bytes,
            active_allocations: self.active_allocations,
            total_blocks: self.total_blocks,
        }
    }

    #[must_use]
    pub const fn is_completely_free(&self) -> bool {
        self.active_allocations == 0 && self.allocated_bytes == 0
    }

    fn alloc_header_slot(&mut self) -> Result<u16, TlsfError> {
        let slot = self.free_slot_head;
        if slot == NONE_IDX {
            return Err(TlsfError::BlockPoolExhausted);
        }
        self.free_slot_head = self.blocks[slot as usize].next_free;
        let next_gen = self.blocks[slot as usize].generation.wrapping_add(1);
        let generation = if next_gen == 0 { 1 } else { next_gen };
        self.blocks[slot as usize] = BlockHeader::EMPTY;
        self.blocks[slot as usize].generation = generation;
        self.total_blocks += 1;
        Ok(slot)
    }

    fn release_header_slot(&mut self, idx: u16) {
        let generation = self.blocks[idx as usize].generation.wrapping_add(1);
        self.blocks[idx as usize] = BlockHeader::EMPTY;
        self.blocks[idx as usize].generation = if generation == 0 { 1 } else { generation };
        self.blocks[idx as usize].next_free = self.free_slot_head;
        self.free_slot_head = idx;
        self.total_blocks -= 1;
    }

    fn insert_free_list(&mut self, idx: u16) {
        let size = self.blocks[idx as usize].size as usize;
        let Some((fl, sl)) = tlsf_mapping_insert(size) else {
            return;
        };
        let old_head = self.free_heads[fl][sl];
        self.blocks[idx as usize].prev_free = NONE_IDX;
        self.blocks[idx as usize].next_free = old_head;
        if old_head != NONE_IDX {
            self.blocks[old_head as usize].prev_free = idx;
        }
        self.free_heads[fl][sl] = idx;
        self.sl_bitmaps[fl] |= 1u16 << sl;
        self.fl_bitmap |= 1u32 << fl;
    }

    fn remove_free_list(&mut self, idx: u16) {
        let size = self.blocks[idx as usize].size as usize;
        let Some((fl, sl)) = tlsf_mapping_insert(size) else {
            return;
        };
        let prev = self.blocks[idx as usize].prev_free;
        let next = self.blocks[idx as usize].next_free;

        if prev != NONE_IDX {
            self.blocks[prev as usize].next_free = next;
        } else {
            self.free_heads[fl][sl] = next;
        }
        if next != NONE_IDX {
            self.blocks[next as usize].prev_free = prev;
        }
        self.blocks[idx as usize].prev_free = NONE_IDX;
        self.blocks[idx as usize].next_free = NONE_IDX;

        if self.free_heads[fl][sl] == NONE_IDX {
            self.sl_bitmaps[fl] &= !(1u16 << sl);
            if self.sl_bitmaps[fl] == 0 {
                self.fl_bitmap &= !(1u32 << fl);
            }
        }
    }

    fn find_suitable_block(&self, aligned_size: usize) -> Option<u16> {
        if let Some((fl_s, sl_s)) = tlsf_mapping_search(aligned_size) {
            let sl_mask = self.sl_bitmaps[fl_s] & (!0u16 << sl_s);
            if sl_mask != 0 {
                let sl = sl_mask.trailing_zeros() as usize;
                let head = self.free_heads[fl_s][sl];
                if head != NONE_IDX {
                    return Some(head);
                }
            }
            if fl_s + 1 < TLSF_FL_COUNT {
                let fl_mask = self.fl_bitmap & (!0u32 << (fl_s + 1));
                if fl_mask != 0 {
                    let fl = fl_mask.trailing_zeros() as usize;
                    let sl = self.sl_bitmaps[fl].trailing_zeros() as usize;
                    let head = self.free_heads[fl][sl];
                    if head != NONE_IDX {
                        return Some(head);
                    }
                }
            }
        }

        if let Some((fl_i, sl_i)) = tlsf_mapping_insert(aligned_size) {
            let mut cur = self.free_heads[fl_i][sl_i];
            let mut guard = 0usize;
            while cur != NONE_IDX && guard < 16 {
                if (self.blocks[cur as usize].size as usize) >= aligned_size {
                    return Some(cur);
                }
                cur = self.blocks[cur as usize].next_free;
                guard += 1;
            }
        }
        None
    }

    #[must_use]
    pub fn allocate(&mut self, requested_bytes: usize) -> Result<TlsfAllocation, TlsfError> {
        if requested_bytes == 0 {
            return Err(TlsfError::ZeroSizeRequest);
        }
        let Some(aligned_size) = align_up_256(requested_bytes) else {
            return Err(TlsfError::OutOfMemory);
        };
        if aligned_size > self.pool_size {
            return Err(TlsfError::OutOfMemory);
        }

        let Some(block_idx) = self.find_suitable_block(aligned_size) else {
            return Err(TlsfError::OutOfMemory);
        };

        let block_size = self.blocks[block_idx as usize].size as usize;
        let remainder = block_size - aligned_size;
        let mut final_size = block_size;

        if remainder >= TLSF_MIN_BLOCK_BYTES {
            let rem_idx = self.alloc_header_slot()?;
            self.remove_free_list(block_idx);

            let old_next_phys = self.blocks[block_idx as usize].next_phys;
            let block_offset = self.blocks[block_idx as usize].offset;

            self.blocks[block_idx as usize].size = aligned_size as u32;
            self.blocks[block_idx as usize].next_phys = rem_idx;

            self.blocks[rem_idx as usize].offset = block_offset + (aligned_size as u32);
            self.blocks[rem_idx as usize].size = remainder as u32;
            self.blocks[rem_idx as usize].prev_phys = block_idx;
            self.blocks[rem_idx as usize].next_phys = old_next_phys;
            self.blocks[rem_idx as usize].flags = FLAG_IN_USE;

            if old_next_phys != NONE_IDX {
                self.blocks[old_next_phys as usize].prev_phys = rem_idx;
            }

            self.insert_free_list(rem_idx);
            final_size = aligned_size;
        } else {
            self.remove_free_list(block_idx);
        }

        self.blocks[block_idx as usize].flags = FLAG_IN_USE | FLAG_ALLOCATED;
        let generation = self.blocks[block_idx as usize].generation;
        let offset = self.blocks[block_idx as usize].offset as usize;
        self.allocated_bytes += final_size;
        self.active_allocations += 1;

        Ok(TlsfAllocation {
            block_index: block_idx,
            generation,
            offset,
            size: final_size,
        })
    }

    #[must_use]
    pub fn free(&mut self, alloc: TlsfAllocation) -> Result<(), TlsfError> {
        let idx_usize = alloc.block_index as usize;
        if idx_usize >= MAX_BLOCKS {
            return Err(TlsfError::InvalidHandle);
        }
        let hdr = self.blocks[idx_usize];
        if !hdr.is_in_use() || hdr.generation != alloc.generation {
            return Err(TlsfError::InvalidHandle);
        }
        if !hdr.is_allocated() {
            return Err(TlsfError::DoubleFree);
        }
        if (hdr.offset as usize) != alloc.offset || (hdr.size as usize) != alloc.size {
            return Err(TlsfError::InvalidHandle);
        }

        self.allocated_bytes -= hdr.size as usize;
        self.active_allocations -= 1;

        let mut merged_idx = alloc.block_index;
        self.blocks[merged_idx as usize].flags = FLAG_IN_USE;

        let next_phys = self.blocks[merged_idx as usize].next_phys;
        if next_phys != NONE_IDX && self.blocks[next_phys as usize].is_free_block() {
            self.remove_free_list(next_phys);
            let next_next = self.blocks[next_phys as usize].next_phys;
            self.blocks[merged_idx as usize].size += self.blocks[next_phys as usize].size;
            self.blocks[merged_idx as usize].next_phys = next_next;
            if next_next != NONE_IDX {
                self.blocks[next_next as usize].prev_phys = merged_idx;
            }
            self.release_header_slot(next_phys);
        }

        let prev_phys = self.blocks[merged_idx as usize].prev_phys;
        if prev_phys != NONE_IDX && self.blocks[prev_phys as usize].is_free_block() {
            self.remove_free_list(prev_phys);
            let cur_next = self.blocks[merged_idx as usize].next_phys;
            let cur_size = self.blocks[merged_idx as usize].size;
            self.blocks[prev_phys as usize].size += cur_size;
            self.blocks[prev_phys as usize].next_phys = cur_next;
            if cur_next != NONE_IDX {
                self.blocks[cur_next as usize].prev_phys = prev_phys;
            }
            self.release_header_slot(merged_idx);
            merged_idx = prev_phys;
        }

        self.insert_free_list(merged_idx);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tlsf_allocate_split_coalesce_and_full_slab_reuse() {
        let slab = 16 * 1024 * 1024;
        let Ok(mut tlsf) = TlsfAllocator::<128>::try_new(slab) else {
            assert_eq!(0, 1);
            return;
        };

        let Ok(a) = tlsf.allocate(1_000) else {
            assert_eq!(0, 1);
            return;
        };
        let Ok(b) = tlsf.allocate(4_096) else {
            assert_eq!(0, 1);
            return;
        };
        let Ok(c) = tlsf.allocate(65_536) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(a.size, 1_024);
        assert_eq!(a.offset, 0);
        assert_eq!(b.offset, 1_024);
        assert_eq!(c.offset, 5_120);

        assert_eq!(tlsf.free(b), Ok(()));
        assert_eq!(tlsf.free(a), Ok(()));
        assert_eq!(tlsf.free(c), Ok(()));
        assert!(tlsf.is_completely_free());
        assert_eq!(tlsf.stats().total_blocks, 1);

        let Ok(full) = tlsf.allocate(slab) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(full.offset, 0);
        assert_eq!(full.size, slab);
        assert_eq!(tlsf.free(full), Ok(()));
    }

    #[test]
    fn tlsf_max_pool_near_ceiling_allocation() {
        let Ok(mut tlsf) = TlsfAllocator::<4>::try_new(TLSF_MAX_POOL_BYTES) else {
            assert_eq!(0, 1);
            return;
        };
        let req = TLSF_MAX_POOL_BYTES - TLSF_MIN_BLOCK_BYTES;
        let Ok(alloc) = tlsf.allocate(req) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(alloc.size, req);
        assert_eq!(tlsf.free(alloc), Ok(()));
    }
}