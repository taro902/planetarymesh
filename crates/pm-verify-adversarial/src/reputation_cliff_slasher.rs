use pm_scheduler::{DILOCO_OUTER_ROUNDS_PER_REP_EPOCH, OUTER_ROUND_DURATION_SECS};

pub const REPUTATION_INITIAL: f64 = 0.05;
pub const REPUTATION_ALPHA: f64 = 0.015;
pub const REPUTATION_ELIGIBLE_THRESHOLD: f64 = 0.70;
pub const REPUTATION_EPOCHS_TO_ELIGIBLE: u32 = 77;
pub const REPUTATION_MINUTES_PER_EPOCH: u32 =
    (DILOCO_OUTER_ROUNDS_PER_REP_EPOCH * OUTER_ROUND_DURATION_SECS) / 60;
pub const REPUTATION_TOTAL_MINUTES_TO_ELIGIBLE: u32 =
    REPUTATION_EPOCHS_TO_ELIGIBLE * REPUTATION_MINUTES_PER_EPOCH;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReputationStatus {
    Probationary = 0,
    EligibleValidator = 1,
    SlashedQuarantined = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReputationError {
    AlreadySlashed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeerReputation {
    score: f64,
    honest_epochs: u32,
    slash_count: u32,
    status: ReputationStatus,
}

impl PeerReputation {
    #[must_use]
    pub const fn new_probationary() -> Self {
        Self {
            score: REPUTATION_INITIAL,
            honest_epochs: 0,
            slash_count: 0,
            status: ReputationStatus::Probationary,
        }
    }

    #[must_use]
    pub const fn score(&self) -> f64 {
        self.score
    }

    #[must_use]
    pub const fn honest_epochs(&self) -> u32 {
        self.honest_epochs
    }

    #[must_use]
    pub const fn status(&self) -> ReputationStatus {
        self.status
    }

    #[must_use]
    pub const fn is_eligible_validator(&self) -> bool {
        matches!(self.status, ReputationStatus::EligibleValidator)
    }

    #[must_use]
    pub fn to_q8(&self) -> u8 {
        if self.score <= 0.0 {
            return 0;
        }
        if self.score >= 1.0 {
            return 255;
        }
        let scaled = (self.score * 255.0 + 0.5) as u32;
        if scaled > 255 { 255 } else { scaled as u8 }
    }

    #[must_use]
    pub fn record_honest_epoch(&mut self) -> Result<ReputationStatus, ReputationError> {
        if self.status == ReputationStatus::SlashedQuarantined {
            return Err(ReputationError::AlreadySlashed);
        }
        self.score = self.score + REPUTATION_ALPHA * (1.0 - self.score);
        if self.score > 1.0 {
            self.score = 1.0;
        }
        self.honest_epochs = self.honest_epochs.saturating_add(1);
        if self.score >= REPUTATION_ELIGIBLE_THRESHOLD {
            self.status = ReputationStatus::EligibleValidator;
        }
        Ok(self.status)
    }

    pub const fn cliff_slash(&mut self) {
        self.score = 0.0;
        self.slash_count = self.slash_count.saturating_add(1);
        self.status = ReputationStatus::SlashedQuarantined;
    }
}

impl Default for PeerReputation {
    fn default() -> Self {
        Self::new_probationary()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reputation_reaches_0_70_at_exact_epoch_77_and_cliff_slashes_to_zero() {
        let mut rep = PeerReputation::new_probationary();
        for _ in 0..76 {
            assert_eq!(rep.record_honest_epoch(), Ok(ReputationStatus::Probationary));
        }
        assert!(rep.score() < 0.70 && rep.score() > 0.698);

        assert_eq!(
            rep.record_honest_epoch(),
            Ok(ReputationStatus::EligibleValidator)
        );
        assert!(rep.score() >= 0.703);
        assert!(rep.is_eligible_validator());
        assert_eq!(rep.honest_epochs(), 77);

        rep.cliff_slash();
        assert_eq!(rep.score(), 0.0);
        assert_eq!(rep.to_q8(), 0);
        assert_eq!(rep.record_honest_epoch(), Err(ReputationError::AlreadySlashed));
    }
}