use core::sync::atomic::{AtomicU32, Ordering};

use pm_abi::{PlaneIndex, PlaneStateWord, SabControlPage, SabHeaderError};

pub const WAITFREE_MAX_CAS_ATTEMPTS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TripleBufferError {
    CorruptedPlaneState(u32),
    CasContentionBudgetExceeded,
    Header(SabHeaderError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TripleBufferAcquireResult {
    pub read_plane: PlaneIndex,
    pub swapped: bool,
    pub epoch_seq: u32,
}

pub struct TripleBufferProducer<'a> {
    plane_state_slot: &'a AtomicU32,
    published_epochs: u64,
}

impl<'a> TripleBufferProducer<'a> {
    #[must_use]
    pub const fn from_control_page(page: &'a SabControlPage) -> Self {
        Self {
            plane_state_slot: &page.header.plane_state_word,
            published_epochs: 0,
        }
    }

    #[must_use]
    pub const fn from_atomic(plane_state_slot: &'a AtomicU32) -> Self {
        Self {
            plane_state_slot,
            published_epochs: 0,
        }
    }

    #[must_use]
    pub const fn published_epochs(&self) -> u64 {
        self.published_epochs
    }

    #[must_use]
    pub fn active_write_plane(&self) -> Result<PlaneIndex, TripleBufferError> {
        let raw = self.plane_state_slot.load(Ordering::Acquire);
        match PlaneStateWord::from_raw(raw) {
            Some(w) => Ok(w.write_plane()),
            None => Err(TripleBufferError::CorruptedPlaneState(raw)),
        }
    }

    #[must_use]
    pub fn publish_write_plane(&mut self) -> Result<PlaneStateWord, TripleBufferError> {
        let mut cur_raw = self.plane_state_slot.load(Ordering::Acquire);
        let mut attempt = 0;
        while attempt < WAITFREE_MAX_CAS_ATTEMPTS {
            let Some(cur_word) = PlaneStateWord::from_raw(cur_raw) else {
                return Err(TripleBufferError::CorruptedPlaneState(cur_raw));
            };
            let next_word = cur_word.publish_write();
            match self.plane_state_slot.compare_exchange(
                cur_raw,
                next_word.to_raw(),
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    self.published_epochs = self.published_epochs.saturating_add(1);
                    return Ok(next_word);
                }
                Err(observed) => {
                    cur_raw = observed;
                }
            }
            attempt += 1;
        }
        Err(TripleBufferError::CasContentionBudgetExceeded)
    }
}

pub struct TripleBufferConsumer<'a> {
    plane_state_slot: &'a AtomicU32,
    swaps_completed: u64,
}

impl<'a> TripleBufferConsumer<'a> {
    #[must_use]
    pub const fn from_control_page(page: &'a SabControlPage) -> Self {
        Self {
            plane_state_slot: &page.header.plane_state_word,
            swaps_completed: 0,
        }
    }

    #[must_use]
    pub const fn from_atomic(plane_state_slot: &'a AtomicU32) -> Self {
        Self {
            plane_state_slot,
            swaps_completed: 0,
        }
    }

    #[must_use]
    pub const fn swaps_completed(&self) -> u64 {
        self.swaps_completed
    }

    #[must_use]
    pub fn active_read_plane(&self) -> Result<PlaneIndex, TripleBufferError> {
        let raw = self.plane_state_slot.load(Ordering::Acquire);
        match PlaneStateWord::from_raw(raw) {
            Some(w) => Ok(w.read_plane()),
            None => Err(TripleBufferError::CorruptedPlaneState(raw)),
        }
    }

    #[must_use]
    pub fn acquire_latest_plane(&mut self) -> Result<TripleBufferAcquireResult, TripleBufferError> {
        let mut cur_raw = self.plane_state_slot.load(Ordering::Acquire);
        let mut attempt = 0;
        while attempt < WAITFREE_MAX_CAS_ATTEMPTS {
            let Some(cur_word) = PlaneStateWord::from_raw(cur_raw) else {
                return Err(TripleBufferError::CorruptedPlaneState(cur_raw));
            };
            let (next_word, should_swap) = cur_word.acquire_read();
            if !should_swap {
                return Ok(TripleBufferAcquireResult {
                    read_plane: cur_word.read_plane(),
                    swapped: false,
                    epoch_seq: cur_word.epoch_seq(),
                });
            }
            match self.plane_state_slot.compare_exchange(
                cur_raw,
                next_word.to_raw(),
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    self.swaps_completed = self.swaps_completed.saturating_add(1);
                    return Ok(TripleBufferAcquireResult {
                        read_plane: next_word.read_plane(),
                        swapped: true,
                        epoch_seq: next_word.epoch_seq(),
                    });
                }
                Err(observed) => {
                    cur_raw = observed;
                }
            }
            attempt += 1;
        }
        Err(TripleBufferError::CasContentionBudgetExceeded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waitfree_triple_buffer_rotates_disjoint_planes_atomically() {
        let ctrl = SabControlPage::new_initialized();
        let mut prod = TripleBufferProducer::from_control_page(&ctrl);
        let mut cons = TripleBufferConsumer::from_control_page(&ctrl);

        assert_eq!(prod.active_write_plane(), Ok(PlaneIndex::Plane2));
        assert_eq!(cons.active_read_plane(), Ok(PlaneIndex::Plane0));

        let Ok(idle) = cons.acquire_latest_plane() else {
            assert_eq!(0, 1);
            return;
        };
        assert!(!idle.swapped);
        assert_eq!(idle.read_plane, PlaneIndex::Plane0);

        let Ok(pub1) = prod.publish_write_plane() else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(pub1.ready_plane(), PlaneIndex::Plane2);
        assert_eq!(pub1.write_plane(), PlaneIndex::Plane1);
        assert_eq!(pub1.read_plane(), PlaneIndex::Plane0);

        let Ok(acq1) = cons.acquire_latest_plane() else {
            assert_eq!(0, 1);
            return;
        };
        assert!(acq1.swapped);
        assert_eq!(acq1.read_plane, PlaneIndex::Plane2);
        assert_eq!(acq1.epoch_seq, 1);
        assert_ne!(prod.active_write_plane(), Ok(acq1.read_plane));
    }
}