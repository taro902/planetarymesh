pub const WATERMARK_ELEVATED_BPS: u32 = 7_000;
pub const WATERMARK_PRESSURE_BPS: u32 = 8_500;
pub const WATERMARK_CRITICAL_BPS: u32 = 9_200;

pub const WATERMARK_ELEVATED_RELEASE_BPS: u32 = 6_700;
pub const WATERMARK_PRESSURE_RELEASE_BPS: u32 = 8_200;
pub const WATERMARK_CRITICAL_RELEASE_BPS: u32 = 8_900;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WatermarkTier {
    Nominal = 0,
    Elevated = 1,
    Pressure = 2,
    Critical = 3,
}

impl WatermarkTier {
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WatermarkAction {
    pub tier: WatermarkTier,
    pub utilization_bps: u32,
    pub allow_speculative_prefetch: bool,
    pub allow_new_slab_growth: bool,
    pub trigger_cold_eviction: bool,
    pub trigger_emergency_reclaim: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatermarkController {
    current_tier: WatermarkTier,
    peak_bps: u32,
    transitions: u64,
}

#[must_use]
pub const fn utilization_bps(used_bytes: usize, budget_bytes: usize) -> u32 {
    if budget_bytes == 0 {
        return 10_000;
    }
    let scaled = (used_bytes as u128).saturating_mul(10_000u128);
    let bps = scaled / (budget_bytes as u128);
    if bps > 10_000 {
        10_000
    } else {
        bps as u32
    }
}

impl WatermarkController {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            current_tier: WatermarkTier::Nominal,
            peak_bps: 0,
            transitions: 0,
        }
    }

    #[must_use]
    pub const fn current_tier(&self) -> WatermarkTier {
        self.current_tier
    }

    #[must_use]
    pub const fn peak_bps(&self) -> u32 {
        self.peak_bps
    }

    #[must_use]
    pub const fn transitions(&self) -> u64 {
        self.transitions
    }

    #[must_use]
    pub fn update(&mut self, used_bytes: usize, budget_bytes: usize) -> WatermarkAction {
        let bps = utilization_bps(used_bytes, budget_bytes);
        if bps > self.peak_bps {
            self.peak_bps = bps;
        }

        let next_tier = if bps >= WATERMARK_CRITICAL_BPS {
            WatermarkTier::Critical
        } else if bps >= WATERMARK_PRESSURE_BPS {
            if self.current_tier == WatermarkTier::Critical && bps >= WATERMARK_CRITICAL_RELEASE_BPS {
                WatermarkTier::Critical
            } else {
                WatermarkTier::Pressure
            }
        } else if bps >= WATERMARK_ELEVATED_BPS {
            if self.current_tier == WatermarkTier::Critical && bps >= WATERMARK_CRITICAL_RELEASE_BPS {
                WatermarkTier::Critical
            } else if self.current_tier >= WatermarkTier::Pressure
                && bps >= WATERMARK_PRESSURE_RELEASE_BPS
            {
                WatermarkTier::Pressure
            } else {
                WatermarkTier::Elevated
            }
        } else if self.current_tier == WatermarkTier::Elevated
            && bps >= WATERMARK_ELEVATED_RELEASE_BPS
        {
            WatermarkTier::Elevated
        } else {
            WatermarkTier::Nominal
        };

        if next_tier != self.current_tier {
            self.current_tier = next_tier;
            self.transitions += 1;
        }

        WatermarkAction {
            tier: self.current_tier,
            utilization_bps: bps,
            allow_speculative_prefetch: self.current_tier == WatermarkTier::Nominal,
            allow_new_slab_growth: self.current_tier < WatermarkTier::Critical,
            trigger_cold_eviction: self.current_tier >= WatermarkTier::Pressure,
            trigger_emergency_reclaim: self.current_tier == WatermarkTier::Critical,
        }
    }
}

impl Default for WatermarkController {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watermark_70_85_92_transitions_and_hysteresis() {
        let mut ctrl = WatermarkController::new();
        let a0 = ctrl.update(69, 100);
        assert_eq!(a0.tier, WatermarkTier::Nominal);
        assert!(a0.allow_speculative_prefetch);

        let a1 = ctrl.update(70, 100);
        assert_eq!(a1.tier, WatermarkTier::Elevated);
        assert!(!a1.allow_speculative_prefetch);

        let a1_hyst = ctrl.update(68, 100);
        assert_eq!(a1_hyst.tier, WatermarkTier::Elevated);

        let a2 = ctrl.update(85, 100);
        assert_eq!(a2.tier, WatermarkTier::Pressure);
        assert!(a2.trigger_cold_eviction);
        assert!(!a2.trigger_emergency_reclaim);

        let a3 = ctrl.update(92, 100);
        assert_eq!(a3.tier, WatermarkTier::Critical);
        assert!(a3.trigger_emergency_reclaim);
        assert!(!a3.allow_new_slab_growth);

        let a_drop = ctrl.update(60, 100);
        assert_eq!(a_drop.tier, WatermarkTier::Nominal);
    }
}