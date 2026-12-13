use core::sync::atomic::Ordering;

use pm_abi::{HistogramSummary256, SabControlPage};

pub const HISTOGRAM_READBACK_SLOTS: usize = 2;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HistogramSlotState {
    Idle = 0,
    GpuWriting = 1,
    MapPending = 2,
    CpuReady = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HistogramCtrlError {
    SlotBusy { slot: usize, state: HistogramSlotState },
    InvalidSlot(usize),
    InvalidStateTransition {
        slot: usize,
        expected: HistogramSlotState,
        actual: HistogramSlotState,
    },
    NoCompletedHistogramReady,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HistogramN2ReadbackCtrl {
    slot_states: [HistogramSlotState; HISTOGRAM_READBACK_SLOTS],
    slot_frame_seq: [u32; HISTOGRAM_READBACK_SLOTS],
    cached_summaries: [HistogramSummary256; HISTOGRAM_READBACK_SLOTS],
    active_write_slot: usize,
    frame_counter: u32,
    dropped_readbacks: u64,
}

impl HistogramN2ReadbackCtrl {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slot_states: [HistogramSlotState::Idle; HISTOGRAM_READBACK_SLOTS],
            slot_frame_seq: [0; HISTOGRAM_READBACK_SLOTS],
            cached_summaries: [HistogramSummary256::zeroed(); HISTOGRAM_READBACK_SLOTS],
            active_write_slot: 0,
            frame_counter: 0,
            dropped_readbacks: 0,
        }
    }

    #[must_use]
    pub const fn slot_state(&self, slot: usize) -> Option<HistogramSlotState> {
        if slot >= HISTOGRAM_READBACK_SLOTS {
            return None;
        }
        Some(self.slot_states[slot])
    }

    #[must_use]
    pub const fn dropped_readbacks(&self) -> u64 {
        self.dropped_readbacks
    }

    #[must_use]
    pub fn begin_gpu_frame(
        &mut self,
        ctrl: Option<&SabControlPage>,
    ) -> Result<(usize, u32), HistogramCtrlError> {
        let slot = self.active_write_slot;
        if self.slot_states[slot] != HistogramSlotState::Idle {
            self.dropped_readbacks = self.dropped_readbacks.saturating_add(1);
            return Err(HistogramCtrlError::SlotBusy {
                slot,
                state: self.slot_states[slot],
            });
        }

        self.frame_counter = self.frame_counter.wrapping_add(1);
        self.slot_states[slot] = HistogramSlotState::GpuWriting;
        self.slot_frame_seq[slot] = self.frame_counter;
        self.active_write_slot = (slot + 1) & 1;

        if let Some(page) = ctrl {
            page.histogram_ctrl
                .hist_active_slot
                .store(slot as u32, Ordering::Release);
        }
        Ok((slot, self.frame_counter))
    }

    #[must_use]
    pub fn submit_async_map(&mut self, slot: usize) -> Result<(), HistogramCtrlError> {
        if slot >= HISTOGRAM_READBACK_SLOTS {
            return Err(HistogramCtrlError::InvalidSlot(slot));
        }
        if self.slot_states[slot] != HistogramSlotState::GpuWriting {
            return Err(HistogramCtrlError::InvalidStateTransition {
                slot,
                expected: HistogramSlotState::GpuWriting,
                actual: self.slot_states[slot],
            });
        }
        self.slot_states[slot] = HistogramSlotState::MapPending;
        Ok(())
    }

    #[must_use]
    pub fn on_map_async_resolved(
        &mut self,
        slot: usize,
        summary: HistogramSummary256,
        ctrl: Option<&SabControlPage>,
    ) -> Result<(), HistogramCtrlError> {
        if slot >= HISTOGRAM_READBACK_SLOTS {
            return Err(HistogramCtrlError::InvalidSlot(slot));
        }
        if self.slot_states[slot] != HistogramSlotState::MapPending {
            return Err(HistogramCtrlError::InvalidStateTransition {
                slot,
                expected: HistogramSlotState::MapPending,
                actual: self.slot_states[slot],
            });
        }
        self.cached_summaries[slot] = summary;
        self.slot_states[slot] = HistogramSlotState::CpuReady;
        if let Some(page) = ctrl {
            page.histogram_ctrl
                .hist_ready_seq
                .store(self.slot_frame_seq[slot], Ordering::Release);
        }
        Ok(())
    }

    #[must_use]
    pub fn consume_completed_n2(&mut self) -> Result<HistogramSummary256, HistogramCtrlError> {
        let mut best: Option<(usize, u32)> = None;
        let mut i = 0;
        while i < HISTOGRAM_READBACK_SLOTS {
            if self.slot_states[i] == HistogramSlotState::CpuReady {
                let seq = self.slot_frame_seq[i];
                match best {
                    Some((_, best_seq)) if seq.wrapping_sub(best_seq) >= (u32::MAX / 2) => {}
                    _ => best = Some((i, seq)),
                }
            }
            i += 1;
        }
        let Some((slot, _)) = best else {
            return Err(HistogramCtrlError::NoCompletedHistogramReady);
        };
        let summary = self.cached_summaries[slot];
        self.slot_states[slot] = HistogramSlotState::Idle;
        Ok(summary)
    }
}

impl Default for HistogramN2ReadbackCtrl {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn n2_double_buffered_readback_never_stalls_gpu_slot() {
        let ctrl = SabControlPage::new_initialized();
        let mut h = HistogramN2ReadbackCtrl::new();

        let Ok((s0, seq0)) = h.begin_gpu_frame(Some(&ctrl)) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!((s0, seq0), (0, 1));
        assert_eq!(h.submit_async_map(s0), Ok(()));

        let Ok((s1, seq1)) = h.begin_gpu_frame(Some(&ctrl)) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!((s1, seq1), (1, 2));
        assert_eq!(h.submit_async_map(s1), Ok(()));

        let mut sum0 = HistogramSummary256::zeroed();
        sum0.frame_seq = seq0;
        sum0.gpu_pass_total_us = 275;
        assert_eq!(h.on_map_async_resolved(s0, sum0, Some(&ctrl)), Ok(()));

        let Ok(read_back) = h.consume_completed_n2() else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(read_back.frame_seq, seq0);
        assert_eq!(read_back.gpu_pass_total_us, 275);
        assert_eq!(h.slot_state(s0), Some(HistogramSlotState::Idle));

        let Ok((s2, seq2)) = h.begin_gpu_frame(Some(&ctrl)) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!((s2, seq2), (0, 3));
    }
}