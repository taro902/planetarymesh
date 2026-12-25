pub const DEFCON_GUARDED_BPS: u32 = 25;
pub const DEFCON_ELEVATED_BPS: u32 = 100;
pub const DEFCON_CIRCUIT_TRIP_BPS: u32 = 200;
pub const DEFCON_MIN_WINDOW_AUDITS: u64 = 50;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DefconLevel {
    Defcon5Nominal = 0,
    Defcon4Guarded = 1,
    Defcon3Elevated = 2,
    Defcon2CircuitTripped = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefconAction {
    pub level: DefconLevel,
    pub fault_rate_bps: u32,
    pub audit_rate_multiplier: u8,
    pub force_strict_bit_exact: bool,
    pub freeze_outer_aggregation: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefconCircuitBreaker {
    audited_in_window: u64,
    faults_in_window: u64,
    level: DefconLevel,
    trip_count: u32,
}

impl DefconCircuitBreaker {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            audited_in_window: 0,
            faults_in_window: 0,
            level: DefconLevel::Defcon5Nominal,
            trip_count: 0,
        }
    }

    #[must_use]
    pub const fn level(&self) -> DefconLevel {
        self.level
    }

    #[must_use]
    pub const fn trip_count(&self) -> u32 {
        self.trip_count
    }

    #[must_use]
    pub const fn fault_rate_bps(&self) -> u32 {
        if self.audited_in_window == 0 {
            return 0;
        }
        let bps = ((self.faults_in_window as u128) * 10_000u128) / (self.audited_in_window as u128);
        if bps > (u32::MAX as u128) {
            u32::MAX
        } else {
            bps as u32
        }
    }

    #[must_use]
    pub fn record_audit_outcome(&mut self, byzantine_fault: bool) -> DefconAction {
        self.audited_in_window = self.audited_in_window.saturating_add(1);
        if byzantine_fault {
            self.faults_in_window = self.faults_in_window.saturating_add(1);
        }

        let bps = self.fault_rate_bps();
        if self.audited_in_window >= DEFCON_MIN_WINDOW_AUDITS {
            let next = if bps >= DEFCON_CIRCUIT_TRIP_BPS {
                DefconLevel::Defcon2CircuitTripped
            } else if bps >= DEFCON_ELEVATED_BPS {
                DefconLevel::Defcon3Elevated
            } else if bps >= DEFCON_GUARDED_BPS {
                DefconLevel::Defcon4Guarded
            } else {
                DefconLevel::Defcon5Nominal
            };
            if next == DefconLevel::Defcon2CircuitTripped
                && self.level != DefconLevel::Defcon2CircuitTripped
            {
                self.trip_count = self.trip_count.saturating_add(1);
            }
            self.level = next;
        }

        self.current_action()
    }

    pub const fn reset_after_quarantine_sweep(&mut self) {
        self.audited_in_window = 0;
        self.faults_in_window = 0;
        self.level = DefconLevel::Defcon4Guarded;
    }

    #[must_use]
    pub const fn current_action(&self) -> DefconAction {
        let (mult, strict, freeze) = match self.level {
            DefconLevel::Defcon5Nominal => (1u8, false, false),
            DefconLevel::Defcon4Guarded => (2u8, false, false),
            DefconLevel::Defcon3Elevated => (4u8, true, false),
            DefconLevel::Defcon2CircuitTripped => (10u8, true, true),
        };
        DefconAction {
            level: self.level,
            fault_rate_bps: self.fault_rate_bps(),
            audit_rate_multiplier: mult,
            force_strict_bit_exact: strict,
            freeze_outer_aggregation: freeze,
        }
    }
}

impl Default for DefconCircuitBreaker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defcon_trips_at_exact_2_percent_fault_rate() {
        let mut cb = DefconCircuitBreaker::new();
        for _ in 0..98 {
            let _ = cb.record_audit_outcome(false);
        }
        let a1 = cb.record_audit_outcome(true);
        assert_eq!(a1.level, DefconLevel::Defcon3Elevated);
        assert!(!a1.freeze_outer_aggregation);

        let a2 = cb.record_audit_outcome(true);
        assert_eq!(a2.fault_rate_bps, 200);
        assert_eq!(a2.level, DefconLevel::Defcon2CircuitTripped);
        assert!(a2.freeze_outer_aggregation);
        assert_eq!(cb.trip_count(), 1);
        let max_cb = DefconCircuitBreaker {
            audited_in_window: u64::MAX,
            faults_in_window: u64::MAX,
            level: DefconLevel::Defcon2CircuitTripped,
            trip_count: 1,
        };
        assert_eq!(max_cb.fault_rate_bps(), 10_000);
    }
}