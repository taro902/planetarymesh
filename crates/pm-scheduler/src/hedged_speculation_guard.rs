use crate::nig_bayesian_survival::NigPosteriorEstimate;

pub const MAX_HEDGE_OVERHEAD_BPS: u32 = 1_000;
pub const FLEET_THROTTLE_BREAKER_BPS: u32 = 3_500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HedgeGuardConfig {
    pub max_overhead_bps: u32,
    pub fleet_throttle_breaker_bps: u32,
    pub min_samples_before_hedge: u64,
    pub max_concurrent_hedges: u32,
}

impl HedgeGuardConfig {
    pub const DEFAULT: Self = Self {
        max_overhead_bps: MAX_HEDGE_OVERHEAD_BPS,
        fleet_throttle_breaker_bps: FLEET_THROTTLE_BREAKER_BPS,
        min_samples_before_hedge: 4,
        max_concurrent_hedges: 8,
    };
}

impl Default for HedgeGuardConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HedgeDecision {
    LaunchHedgedSpeculation,
    HoldWithinNormalLatency,
    BlockedInsufficientSamples,
    BlockedFleetThermalStorm,
    BlockedOverheadBudgetExhausted,
    BlockedConcurrencyCap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HedgedSpeculationGuard {
    cfg: HedgeGuardConfig,
    primary_shards_launched: u64,
    hedges_launched: u64,
    active_hedges: u32,
}

impl HedgedSpeculationGuard {
    #[must_use]
    pub const fn new(cfg: HedgeGuardConfig) -> Self {
        Self {
            cfg,
            primary_shards_launched: 0,
            hedges_launched: 0,
            active_hedges: 0,
        }
    }

    pub const fn record_primary_launch(&mut self) {
        self.primary_shards_launched = self.primary_shards_launched.saturating_add(1);
    }

    pub const fn record_hedge_completed(&mut self) {
        self.active_hedges = self.active_hedges.saturating_sub(1);
    }

    #[must_use]
    pub const fn current_overhead_bps(&self) -> u32 {
        if self.primary_shards_launched == 0 {
            return 0;
        }
        ((self.hedges_launched.saturating_mul(10_000)) / self.primary_shards_launched) as u32
    }

    #[must_use]
    pub fn evaluate_hedge(
        &mut self,
        elapsed_ms: f32,
        posterior: NigPosteriorEstimate,
        fleet_throttled_bps: u32,
    ) -> HedgeDecision {
        if posterior.sample_count < self.cfg.min_samples_before_hedge {
            return HedgeDecision::BlockedInsufficientSamples;
        }
        if fleet_throttled_bps >= self.cfg.fleet_throttle_breaker_bps {
            return HedgeDecision::BlockedFleetThermalStorm;
        }
        if !elapsed_ms.is_finite()
            || !posterior.p95_latency_ms.is_finite()
            || elapsed_ms <= posterior.p95_latency_ms
        {
            return HedgeDecision::HoldWithinNormalLatency;
        }
        if self.active_hedges >= self.cfg.max_concurrent_hedges {
            return HedgeDecision::BlockedConcurrencyCap;
        }
        let next_hedges = self.hedges_launched.saturating_add(1);
        let denom = self.primary_shards_launched.max(1);
        let projected_bps = next_hedges.saturating_mul(10_000) / denom;
        if projected_bps > (self.cfg.max_overhead_bps as u64) {
            return HedgeDecision::BlockedOverheadBudgetExhausted;
        }

        self.hedges_launched = next_hedges;
        self.active_hedges += 1;
        HedgeDecision::LaunchHedgedSpeculation
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hedge_guard_circuit_breaks_during_thermal_storm_and_enforces_10pct_cap() {
        let mut guard = HedgedSpeculationGuard::new(HedgeGuardConfig::DEFAULT);
        for _ in 0..10 {
            guard.record_primary_launch();
        }
        let post = NigPosteriorEstimate {
            log_mean: 4.0,
            pred_log_std: 0.2,
            median_latency_ms: 55.0,
            p95_latency_ms: 80.0,
            sample_count: 10,
        };

        assert_eq!(
            guard.evaluate_hedge(120.0, post, 4_000),
            HedgeDecision::BlockedFleetThermalStorm
        );
        assert_eq!(
            guard.evaluate_hedge(120.0, post, 500),
            HedgeDecision::LaunchHedgedSpeculation
        );
        assert_eq!(
            guard.evaluate_hedge(120.0, post, 500),
            HedgeDecision::BlockedOverheadBudgetExhausted
        );
        assert_eq!(
            guard.evaluate_hedge(f32::NAN, post, 500),
            HedgeDecision::HoldWithinNormalLatency
        );
    }
}