pub const STAGING_SLOT_COUNT: usize = 3;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StagingSlotState {
    Free = 0,
    CpuWriting = 1,
    GpuInFlight = 2,
    MappedReady = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StagingError {
    NoFreeSlotAvailable,
    NoMappedSlotReady,
    InvalidSlotIndex(usize),
    InvalidStateTransition {
        slot: usize,
        expected: StagingSlotState,
        actual: StagingSlotState,
    },
    PayloadExceedsSlotCapacity { requested: usize, capacity: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StagingSlotHandle {
    pub slot_index: usize,
    pub ticket_seq: u64,
    pub byte_len: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SlotMeta {
    state: StagingSlotState,
    ticket_seq: u64,
    valid_bytes: usize,
}

impl SlotMeta {
    const EMPTY: Self = Self {
        state: StagingSlotState::Free,
        ticket_seq: 0,
        valid_bytes: 0,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TripleBufferStagingRing {
    slot_capacity_bytes: usize,
    slots: [SlotMeta; STAGING_SLOT_COUNT],
    next_ticket_seq: u64,
    write_cursor: usize,
}

impl TripleBufferStagingRing {
    #[must_use]
    pub const fn new(slot_capacity_bytes: usize) -> Self {
        Self {
            slot_capacity_bytes,
            slots: [SlotMeta::EMPTY; STAGING_SLOT_COUNT],
            next_ticket_seq: 1,
            write_cursor: 0,
        }
    }

    #[must_use]
    pub const fn slot_capacity_bytes(&self) -> usize {
        self.slot_capacity_bytes
    }

    #[must_use]
    pub const fn total_ring_bytes(&self) -> usize {
        self.slot_capacity_bytes.saturating_mul(STAGING_SLOT_COUNT)
    }

    #[must_use]
    pub const fn slot_state(&self, idx: usize) -> Option<StagingSlotState> {
        if idx >= STAGING_SLOT_COUNT {
            return None;
        }
        Some(self.slots[idx].state)
    }

    #[must_use]
    pub fn acquire_for_cpu_write(&mut self, byte_len: usize) -> Result<StagingSlotHandle, StagingError> {
        if byte_len > self.slot_capacity_bytes {
            return Err(StagingError::PayloadExceedsSlotCapacity {
                requested: byte_len,
                capacity: self.slot_capacity_bytes,
            });
        }
        let mut offset = 0;
        while offset < STAGING_SLOT_COUNT {
            let idx = (self.write_cursor + offset) % STAGING_SLOT_COUNT;
            if self.slots[idx].state == StagingSlotState::Free {
                let seq = self.next_ticket_seq;
                self.next_ticket_seq += 1;
                self.slots[idx] = SlotMeta {
                    state: StagingSlotState::CpuWriting,
                    ticket_seq: seq,
                    valid_bytes: byte_len,
                };
                self.write_cursor = (idx + 1) % STAGING_SLOT_COUNT;
                return Ok(StagingSlotHandle {
                    slot_index: idx,
                    ticket_seq: seq,
                    byte_len,
                });
            }
            offset += 1;
        }
        Err(StagingError::NoFreeSlotAvailable)
    }

    #[must_use]
    pub fn submit_to_gpu(&mut self, slot_index: usize) -> Result<(), StagingError> {
        if slot_index >= STAGING_SLOT_COUNT {
            return Err(StagingError::InvalidSlotIndex(slot_index));
        }
        let actual = self.slots[slot_index].state;
        if actual != StagingSlotState::CpuWriting {
            return Err(StagingError::InvalidStateTransition {
                slot: slot_index,
                expected: StagingSlotState::CpuWriting,
                actual,
            });
        }
        self.slots[slot_index].state = StagingSlotState::GpuInFlight;
        Ok(())
    }

    #[must_use]
    pub fn mark_gpu_complete(&mut self, slot_index: usize) -> Result<(), StagingError> {
        if slot_index >= STAGING_SLOT_COUNT {
            return Err(StagingError::InvalidSlotIndex(slot_index));
        }
        let actual = self.slots[slot_index].state;
        if actual != StagingSlotState::GpuInFlight {
            return Err(StagingError::InvalidStateTransition {
                slot: slot_index,
                expected: StagingSlotState::GpuInFlight,
                actual,
            });
        }
        self.slots[slot_index].state = StagingSlotState::MappedReady;
        Ok(())
    }

    #[must_use]
    pub fn pop_oldest_mapped_ready(&mut self) -> Result<StagingSlotHandle, StagingError> {
        let mut best: Option<(usize, u64, usize)> = None;
        let mut i = 0;
        while i < STAGING_SLOT_COUNT {
            if self.slots[i].state == StagingSlotState::MappedReady {
                let seq = self.slots[i].ticket_seq;
                let len = self.slots[i].valid_bytes;
                match best {
                    Some((_, best_seq, _)) if seq >= best_seq => {}
                    _ => best = Some((i, seq, len)),
                }
            }
            i += 1;
        }
        let Some((idx, seq, len)) = best else {
            return Err(StagingError::NoMappedSlotReady);
        };
        Ok(StagingSlotHandle {
            slot_index: idx,
            ticket_seq: seq,
            byte_len: len,
        })
    }

    #[must_use]
    pub fn release_slot(&mut self, slot_index: usize) -> Result<(), StagingError> {
        if slot_index >= STAGING_SLOT_COUNT {
            return Err(StagingError::InvalidSlotIndex(slot_index));
        }
        let actual = self.slots[slot_index].state;
        if actual != StagingSlotState::MappedReady && actual != StagingSlotState::CpuWriting {
            return Err(StagingError::InvalidStateTransition {
                slot: slot_index,
                expected: StagingSlotState::MappedReady,
                actual,
            });
        }
        self.slots[slot_index] = SlotMeta::EMPTY;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triple_staging_ring_zero_stall_pipeline() {
        let mut ring = TripleBufferStagingRing::new(4 * 1024 * 1024);
        let Ok(h0) = ring.acquire_for_cpu_write(1_024) else {
            assert_eq!(0, 1);
            return;
        };
        let Ok(h1) = ring.acquire_for_cpu_write(2_048) else {
            assert_eq!(0, 1);
            return;
        };
        let Ok(h2) = ring.acquire_for_cpu_write(4_096) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(ring.acquire_for_cpu_write(512), Err(StagingError::NoFreeSlotAvailable));

        assert_eq!(ring.submit_to_gpu(h0.slot_index), Ok(()));
        assert_eq!(ring.submit_to_gpu(h1.slot_index), Ok(()));
        assert_eq!(ring.mark_gpu_complete(h1.slot_index), Ok(()));
        assert_eq!(ring.mark_gpu_complete(h0.slot_index), Ok(()));

        let Ok(oldest) = ring.pop_oldest_mapped_ready() else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(oldest.ticket_seq, h0.ticket_seq);
        assert_eq!(ring.release_slot(oldest.slot_index), Ok(()));
        assert!(ring.acquire_for_cpu_write(512).is_ok());
        assert_eq!(ring.release_slot(h2.slot_index), Ok(()));
    }
}