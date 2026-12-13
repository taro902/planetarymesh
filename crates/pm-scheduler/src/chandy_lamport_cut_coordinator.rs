pub const CHANDY_MAX_WORKERS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChandyCutError {
    InvalidWorkerCount,
    CutAlreadyInProgress { epoch: u64 },
    NoCutInProgress,
    InvalidWorkerIndex(usize),
    EpochMismatch { expected: u64, actual: u64 },
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChandyCutState {
    Idle = 0,
    MarkersPropagating = 1,
    ConsistentCutComplete = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlobalCutSummary {
    pub epoch: u64,
    pub worker_count: usize,
    pub total_channel_messages_logged: u64,
    pub root_opfs_digest: [u8; 32],
}

pub struct ChandyLamportCutCoordinator {
    worker_count: usize,
    state: ChandyCutState,
    active_epoch: u64,
    local_state_recorded: [bool; CHANDY_MAX_WORKERS],
    incoming_markers_received: [u16; CHANDY_MAX_WORKERS],
    in_flight_messages_logged: u64,
    worker_digests: [[u8; 32]; CHANDY_MAX_WORKERS],
    completed_cuts: u64,
}

impl ChandyLamportCutCoordinator {
    #[must_use]
    pub const fn try_new(worker_count: usize) -> Result<Self, ChandyCutError> {
        if worker_count == 0 || worker_count > CHANDY_MAX_WORKERS {
            return Err(ChandyCutError::InvalidWorkerCount);
        }
        Ok(Self {
            worker_count,
            state: ChandyCutState::Idle,
            active_epoch: 0,
            local_state_recorded: [false; CHANDY_MAX_WORKERS],
            incoming_markers_received: [0; CHANDY_MAX_WORKERS],
            in_flight_messages_logged: 0,
            worker_digests: [[0; 32]; CHANDY_MAX_WORKERS],
            completed_cuts: 0,
        })
    }

    #[must_use]
    pub const fn state(&self) -> ChandyCutState {
        self.state
    }

    #[must_use]
    pub const fn completed_cuts(&self) -> u64 {
        self.completed_cuts
    }

    #[must_use]
    pub fn initiate_cut(&mut self, next_epoch: u64) -> Result<(), ChandyCutError> {
        if self.state == ChandyCutState::MarkersPropagating {
            return Err(ChandyCutError::CutAlreadyInProgress {
                epoch: self.active_epoch,
            });
        }
        self.state = ChandyCutState::MarkersPropagating;
        self.active_epoch = next_epoch;
        self.local_state_recorded = [false; CHANDY_MAX_WORKERS];
        self.incoming_markers_received = [0; CHANDY_MAX_WORKERS];
        self.in_flight_messages_logged = 0;
        self.worker_digests = [[0; 32]; CHANDY_MAX_WORKERS];
        Ok(())
    }

    #[must_use]
    pub fn on_worker_marker(
        &mut self,
        worker_idx: usize,
        epoch: u64,
        local_opfs_digest: [u8; 32],
    ) -> Result<Option<GlobalCutSummary>, ChandyCutError> {
        if self.state != ChandyCutState::MarkersPropagating {
            return Err(ChandyCutError::NoCutInProgress);
        }
        if worker_idx >= self.worker_count {
            return Err(ChandyCutError::InvalidWorkerIndex(worker_idx));
        }
        if epoch != self.active_epoch {
            return Err(ChandyCutError::EpochMismatch {
                expected: self.active_epoch,
                actual: epoch,
            });
        }

        if !self.local_state_recorded[worker_idx] {
            self.local_state_recorded[worker_idx] = true;
            self.worker_digests[worker_idx] = local_opfs_digest;
        }
        let needed_markers = self.worker_count.saturating_sub(1) as u16;
        if self.incoming_markers_received[worker_idx] < needed_markers {
            self.incoming_markers_received[worker_idx] += 1;
        }

        let mut all_done = true;
        let mut i = 0;
        while i < self.worker_count {
            if !self.local_state_recorded[i] || self.incoming_markers_received[i] < needed_markers {
                all_done = false;
                break;
            }
            i += 1;
        }

        if all_done {
            let mut combined = [0u8; 32];
            let mut w = 0;
            while w < self.worker_count {
                let mut b = 0;
                while b < 32 {
                    combined[b] ^= self.worker_digests[w][b];
                    b += 1;
                }
                w += 1;
            }
            self.state = ChandyCutState::ConsistentCutComplete;
            self.completed_cuts += 1;
            return Ok(Some(GlobalCutSummary {
                epoch: self.active_epoch,
                worker_count: self.worker_count,
                total_channel_messages_logged: self.in_flight_messages_logged,
                root_opfs_digest: combined,
            }));
        }
        Ok(None)
    }

    pub fn record_in_flight_channel_message(&mut self) {
        if self.state == ChandyCutState::MarkersPropagating {
            self.in_flight_messages_logged = self.in_flight_messages_logged.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chandy_lamport_completes_global_cut_after_all_channel_markers() {
        let Ok(mut coord) = ChandyLamportCutCoordinator::try_new(3) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(coord.initiate_cut(10), Ok(()));
        coord.record_in_flight_channel_message();

        let d = [0x5Au8; 32];
        assert_eq!(coord.on_worker_marker(0, 10, d), Ok(None));
        assert_eq!(coord.on_worker_marker(0, 10, d), Ok(None));
        assert_eq!(coord.on_worker_marker(1, 10, d), Ok(None));
        assert_eq!(coord.on_worker_marker(1, 10, d), Ok(None));
        assert_eq!(coord.on_worker_marker(2, 10, d), Ok(None));
        let Ok(Some(summary)) = coord.on_worker_marker(2, 10, d) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(summary.epoch, 10);
        assert_eq!(summary.total_channel_messages_logged, 1);
        assert_eq!(coord.state(), ChandyCutState::ConsistentCutComplete);
    }
}