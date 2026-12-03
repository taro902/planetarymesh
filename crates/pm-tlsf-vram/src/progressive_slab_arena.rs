use crate::tlsf_allocator::{TlsfAllocation, TlsfAllocator, TlsfError};

pub const PROGRESSIVE_SLAB_BYTES: usize = 16 * 1024 * 1024;
pub const ARENA_MAX_SLABS: usize = 16;
pub const SLAB_MAX_BLOCKS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SlabArenaError {
    ExceedsSingleSlabCapacity { requested: usize, slab_bytes: usize },
    BudgetCeilingReached { budget_bytes: usize, allocated_slabs_bytes: usize },
    MaxSlabCountReached,
    InvalidSlabId(u8),
    Tlsf(TlsfError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SlabAllocation {
    pub slab_id: u8,
    pub inner: TlsfAllocation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SlabArenaStats {
    pub active_slabs: usize,
    pub committed_bytes: usize,
    pub live_allocated_bytes: usize,
    pub max_budget_bytes: usize,
    pub active_allocations: usize,
}

pub struct ProgressiveSlabArena {
    slabs: [Option<TlsfAllocator<SLAB_MAX_BLOCKS>>; ARENA_MAX_SLABS],
    max_budget_bytes: usize,
    active_slabs: usize,
}

impl ProgressiveSlabArena {
    #[must_use]
    pub fn try_new(max_budget_bytes: usize) -> Result<Self, SlabArenaError> {
        if max_budget_bytes < PROGRESSIVE_SLAB_BYTES {
            return Err(SlabArenaError::BudgetCeilingReached {
                budget_bytes: max_budget_bytes,
                allocated_slabs_bytes: 0,
            });
        }
        let first_slab = match TlsfAllocator::<SLAB_MAX_BLOCKS>::try_new(PROGRESSIVE_SLAB_BYTES) {
            Ok(s) => s,
            Err(e) => return Err(SlabArenaError::Tlsf(e)),
        };

        let mut arena = Self {
            slabs: [const { None }; ARENA_MAX_SLABS],
            max_budget_bytes,
            active_slabs: 1,
        };
        arena.slabs[0] = Some(first_slab);
        Ok(arena)
    }

    pub fn set_budget_ceiling(&mut self, new_budget_bytes: usize) {
        self.max_budget_bytes = new_budget_bytes;
    }

    #[must_use]
    pub fn stats(&self) -> SlabArenaStats {
        let mut live = 0usize;
        let mut active_allocs = 0usize;
        let mut i = 0;
        while i < ARENA_MAX_SLABS {
            if let Some(ref slab) = self.slabs[i] {
                let st = slab.stats();
                live += st.allocated_bytes;
                active_allocs += st.active_allocations;
            }
            i += 1;
        }
        SlabArenaStats {
            active_slabs: self.active_slabs,
            committed_bytes: self.active_slabs * PROGRESSIVE_SLAB_BYTES,
            live_allocated_bytes: live,
            max_budget_bytes: self.max_budget_bytes,
            active_allocations: active_allocs,
        }
    }

    #[must_use]
    pub fn allocate(&mut self, bytes: usize) -> Result<SlabAllocation, SlabArenaError> {
        if bytes > PROGRESSIVE_SLAB_BYTES {
            return Err(SlabArenaError::ExceedsSingleSlabCapacity {
                requested: bytes,
                slab_bytes: PROGRESSIVE_SLAB_BYTES,
            });
        }

        let mut i = 0;
        while i < ARENA_MAX_SLABS {
            if let Some(ref mut slab) = self.slabs[i]
                && let Ok(inner) = slab.allocate(bytes) {
                    return Ok(SlabAllocation {
                        slab_id: i as u8,
                        inner,
                    });
                }
            i += 1;
        }

        let next_committed = (self.active_slabs + 1) * PROGRESSIVE_SLAB_BYTES;
        if next_committed > self.max_budget_bytes {
            return Err(SlabArenaError::BudgetCeilingReached {
                budget_bytes: self.max_budget_bytes,
                allocated_slabs_bytes: self.active_slabs * PROGRESSIVE_SLAB_BYTES,
            });
        }

        let mut free_slot: Option<usize> = None;
        let mut s = 0;
        while s < ARENA_MAX_SLABS {
            if self.slabs[s].is_none() {
                free_slot = Some(s);
                break;
            }
            s += 1;
        }
        let Some(slot_idx) = free_slot else {
            return Err(SlabArenaError::MaxSlabCountReached);
        };

        let mut new_slab = match TlsfAllocator::<SLAB_MAX_BLOCKS>::try_new(PROGRESSIVE_SLAB_BYTES) {
            Ok(sl) => sl,
            Err(e) => return Err(SlabArenaError::Tlsf(e)),
        };
        let inner = match new_slab.allocate(bytes) {
            Ok(a) => a,
            Err(e) => return Err(SlabArenaError::Tlsf(e)),
        };
        self.slabs[slot_idx] = Some(new_slab);
        self.active_slabs += 1;
        Ok(SlabAllocation {
            slab_id: slot_idx as u8,
            inner,
        })
    }

    #[must_use]
    pub fn free(&mut self, alloc: SlabAllocation) -> Result<(), SlabArenaError> {
        let idx = alloc.slab_id as usize;
        if idx >= ARENA_MAX_SLABS {
            return Err(SlabArenaError::InvalidSlabId(alloc.slab_id));
        }
        let Some(ref mut slab) = self.slabs[idx] else {
            return Err(SlabArenaError::InvalidSlabId(alloc.slab_id));
        };
        match slab.free(alloc.inner) {
            Ok(()) => Ok(()),
            Err(e) => Err(SlabArenaError::Tlsf(e)),
        }
    }

    #[must_use]
    pub fn reclaim_idle_slabs(&mut self, keep_minimum_slabs: usize) -> usize {
        let min_keep = if keep_minimum_slabs == 0 {
            1
        } else {
            keep_minimum_slabs
        };
        let mut reclaimed = 0usize;
        let mut i = ARENA_MAX_SLABS;
        while i > 0 && self.active_slabs > min_keep {
            i -= 1;
            let is_idle = match self.slabs[i] {
                Some(ref slab) => slab.is_completely_free(),
                None => false,
            };
            if is_idle {
                self.slabs[i] = None;
                self.active_slabs -= 1;
                reclaimed += 1;
            }
        }
        reclaimed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progressive_16mib_slab_growth_and_reclaim() {
        let Ok(mut arena) = ProgressiveSlabArena::try_new(3 * PROGRESSIVE_SLAB_BYTES) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(arena.stats().active_slabs, 1);

        let Ok(a0) = arena.allocate(12 * 1024 * 1024) else {
            assert_eq!(0, 1);
            return;
        };
        let Ok(a1) = arena.allocate(12 * 1024 * 1024) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(a0.slab_id, 0);
        assert_eq!(a1.slab_id, 1);
        assert_eq!(arena.stats().active_slabs, 2);

        assert_eq!(arena.free(a1), Ok(()));
        assert_eq!(arena.reclaim_idle_slabs(1), 1);
        assert_eq!(arena.stats().active_slabs, 1);
        assert_eq!(arena.free(a0), Ok(()));
    }
}