pub const BISECTION_MAX_ROUNDS: u8 = 6;
pub const BISECTION_DEFAULT_RADIX: u64 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BisectionError {
    InvalidInterval { lo: u64, hi: u64 },
    InvalidRadix(u64),
    DisputeAlreadyResolved,
    UnexpectedSegmentIndex { idx: usize, segments: usize },
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BisectionState {
    AwaitingDefenderCommitment = 0,
    AwaitingChallengerSelection = 1,
    ReadyForOneStepAdjudication = 2,
    ResolvedChallengerWins = 3,
    ResolvedDefenderWins = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BisectionEvent {
    DefenderCommitsSegments { segment_count: usize },
    ChallengerSelectsSegment { segment_index: usize },
    DefenderTimedOut,
    ChallengerTimedOut,
    OneStepVerdict { challenger_won: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BisectionOutcome {
    pub state: BisectionState,
    pub lo: u64,
    pub hi: u64,
    pub round: u8,
    pub slashed_defender: bool,
    pub slashed_challenger: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LazyBisectionFsm {
    lo: u64,
    hi: u64,
    radix: u64,
    round: u8,
    pending_segments: usize,
    state: BisectionState,
    defender_bond: u64,
    challenger_bond: u64,
}

impl LazyBisectionFsm {
    #[must_use]
    pub const fn try_new(
        lo: u64,
        hi: u64,
        radix: u64,
        defender_bond: u64,
        challenger_bond: u64,
    ) -> Result<Self, BisectionError> {
        if hi <= lo {
            return Err(BisectionError::InvalidInterval { lo, hi });
        }
        if radix < 2 || radix > 64 {
            return Err(BisectionError::InvalidRadix(radix));
        }
        let initial_state = if hi - lo == 1 {
            BisectionState::ReadyForOneStepAdjudication
        } else {
            BisectionState::AwaitingDefenderCommitment
        };
        Ok(Self {
            lo,
            hi,
            radix,
            round: 0,
            pending_segments: 0,
            state: initial_state,
            defender_bond,
            challenger_bond,
        })
    }

    #[must_use]
    pub const fn state(&self) -> BisectionState {
        self.state
    }

    #[must_use]
    pub const fn interval(&self) -> (u64, u64) {
        (self.lo, self.hi)
    }

    #[must_use]
    pub const fn round(&self) -> u8 {
        self.round
    }

    #[must_use]
    pub const fn bonds(&self) -> (u64, u64) {
        (self.defender_bond, self.challenger_bond)
    }

    #[must_use]
    pub const fn segment_bounds(&self, segment_index: usize) -> Option<(u64, u64)> {
        let width = self.hi - self.lo;
        let seg_count = if width < self.radix { width } else { self.radix };
        if (segment_index as u64) >= seg_count {
            return None;
        }
        let step = width.div_ceil(seg_count);
        let seg_lo = self.lo.saturating_add((segment_index as u64).saturating_mul(step));
        if seg_lo >= self.hi {
            return None;
        }
        let raw_hi = seg_lo.saturating_add(step);
        let seg_hi = if raw_hi < self.hi { raw_hi } else { self.hi };
        Some((seg_lo, seg_hi))
    }

    #[must_use]
    pub fn step(&mut self, event: BisectionEvent) -> Result<BisectionOutcome, BisectionError> {
        if matches!(
            self.state,
            BisectionState::ResolvedChallengerWins | BisectionState::ResolvedDefenderWins
        ) {
            return Err(BisectionError::DisputeAlreadyResolved);
        }

        match (self.state, event) {
            (
                BisectionState::AwaitingDefenderCommitment,
                BisectionEvent::DefenderCommitsSegments { segment_count },
            ) => {
                let width = self.hi - self.lo;
                let expected = width.min(self.radix) as usize;
                if segment_count != expected {
                    return Err(BisectionError::UnexpectedSegmentIndex {
                        idx: segment_count,
                        segments: expected,
                    });
                }
                self.pending_segments = segment_count;
                self.state = BisectionState::AwaitingChallengerSelection;
            }
            (
                BisectionState::AwaitingChallengerSelection,
                BisectionEvent::ChallengerSelectsSegment { segment_index },
            ) => {
                if segment_index >= self.pending_segments {
                    return Err(BisectionError::UnexpectedSegmentIndex {
                        idx: segment_index,
                        segments: self.pending_segments,
                    });
                }
                let Some((new_lo, new_hi)) = self.segment_bounds(segment_index) else {
                    return Err(BisectionError::UnexpectedSegmentIndex {
                        idx: segment_index,
                        segments: self.pending_segments,
                    });
                };
                self.lo = new_lo;
                self.hi = new_hi;
                self.round = self.round.saturating_add(1);
                if self.hi - self.lo <= 1 {
                    self.state = BisectionState::ReadyForOneStepAdjudication;
                } else {
                    self.state = BisectionState::AwaitingDefenderCommitment;
                }
            }
            (_, BisectionEvent::DefenderTimedOut) => {
                self.state = BisectionState::ResolvedChallengerWins;
                self.defender_bond = 0;
            }
            (_, BisectionEvent::ChallengerTimedOut) => {
                self.state = BisectionState::ResolvedDefenderWins;
                self.challenger_bond = 0;
            }
            (
                BisectionState::ReadyForOneStepAdjudication,
                BisectionEvent::OneStepVerdict { challenger_won },
            ) => {
                if challenger_won {
                    self.state = BisectionState::ResolvedChallengerWins;
                    self.defender_bond = 0;
                } else {
                    self.state = BisectionState::ResolvedDefenderWins;
                    self.challenger_bond = 0;
                }
            }
            _ => {
                return Err(BisectionError::InvalidInterval {
                    lo: self.lo,
                    hi: self.hi,
                });
            }
        }

        Ok(BisectionOutcome {
            state: self.state,
            lo: self.lo,
            hi: self.hi,
            round: self.round,
            slashed_defender: self.state == BisectionState::ResolvedChallengerWins,
            slashed_challenger: self.state == BisectionState::ResolvedDefenderWins,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radix16_bisection_pinpoints_16m_trace_in_exact_6_rounds() {
        let Ok(mut fsm) = LazyBisectionFsm::try_new(0, 16_777_216, 16, 1_000, 1_000) else {
            assert_eq!(0, 1);
            return;
        };
        for _ in 0..6 {
            assert!(fsm
                .step(BisectionEvent::DefenderCommitsSegments { segment_count: 16 })
                .is_ok());
            assert!(fsm
                .step(BisectionEvent::ChallengerSelectsSegment { segment_index: 7 })
                .is_ok());
        }
        assert_eq!(fsm.round(), 6);
        assert_eq!(fsm.state(), BisectionState::ReadyForOneStepAdjudication);
        let (lo, hi) = fsm.interval();
        assert_eq!(hi - lo, 1);

        let Ok(verdict) = fsm.step(BisectionEvent::OneStepVerdict {
            challenger_won: true,
        }) else {
            assert_eq!(0, 1);
            return;
        };
        assert!(verdict.slashed_defender);
        assert_eq!(fsm.bonds(), (0, 1_000));
        let Ok(mut short_fsm) = LazyBisectionFsm::try_new(0, 16_777_216, 16, 1_000, 1_000) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(
            short_fsm.step(BisectionEvent::DefenderCommitsSegments { segment_count: 1 }),
            Err(BisectionError::UnexpectedSegmentIndex { idx: 1, segments: 16 })
        );
    }
}