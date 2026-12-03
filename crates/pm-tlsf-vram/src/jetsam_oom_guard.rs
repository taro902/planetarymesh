use pm_profiler::{ComputeTier, HardwareProfileSummary};

use crate::four_tier_watermarks::{WatermarkAction, WatermarkController, WatermarkTier};
use crate::progressive_slab_arena::PROGRESSIVE_SLAB_BYTES;

pub const JETSAM_MIN_BUDGET_BYTES: usize = 32 * 1024 * 1024;
pub const DEFAULT_MOBILE_TBDR_BUDGET_BYTES: usize = 192 * 1024 * 1024;
pub const DEFAULT_INTEGRATED_BUDGET_BYTES: usize = 512 * 1024 * 1024;
pub const DEFAULT_DISCRETE_BUDGET_BYTES: usize = 1_024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JetsamProfile {
    pub hard_budget_bytes: usize,
    pub per_tab_budget_bytes: usize,
    pub active_tabs: u32,
    pub is_mobile_tbdr: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JetsamDecision {
    Allow,
    AllowAfterEviction,
    ShedSpeculativeAndRetry,
    RejectPreserveStability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JetsamOomGuard {
    profile: JetsamProfile,
    watermarks: WatermarkController,
    oom_events_observed: u32,
}

impl JetsamOomGuard {
    #[must_use]
    pub fn from_hardware_profile(hw: &HardwareProfileSummary, active_tabs: u32) -> Self {
        let base_budget = match hw.tier {
            ComputeTier::WasmCpuFallback => 64 * 1024 * 1024,
            ComputeTier::MobileTbdrLow => 128 * 1024 * 1024,
            ComputeTier::MobileTbdrHigh => DEFAULT_MOBILE_TBDR_BUDGET_BYTES,
            ComputeTier::IntegratedLow => 256 * 1024 * 1024,
            ComputeTier::IntegratedHigh => DEFAULT_INTEGRATED_BUDGET_BYTES,
            ComputeTier::DiscreteMid => 768 * 1024 * 1024,
            ComputeTier::AppleUnified => 768 * 1024 * 1024,
            ComputeTier::DiscreteHigh => DEFAULT_DISCRETE_BUDGET_BYTES,
        };
        let tabs = if active_tabs == 0 { 1 } else { active_tabs };
        let shared_budget = align_down_slab(base_budget / (tabs as usize));
        let clamped = if shared_budget < JETSAM_MIN_BUDGET_BYTES {
            JETSAM_MIN_BUDGET_BYTES
        } else {
            shared_budget
        };

        Self {
            profile: JetsamProfile {
                hard_budget_bytes: base_budget,
                per_tab_budget_bytes: clamped,
                active_tabs: tabs,
                is_mobile_tbdr: hw.is_tbdr,
            },
            watermarks: WatermarkController::new(),
            oom_events_observed: 0,
        }
    }

    #[must_use]
    pub const fn effective_budget_bytes(&self) -> usize {
        self.profile.per_tab_budget_bytes
    }

    #[must_use]
    pub const fn current_tier(&self) -> WatermarkTier {
        self.watermarks.current_tier()
    }

    #[must_use]
    pub const fn oom_events_observed(&self) -> u32 {
        self.oom_events_observed
    }

    pub fn update_active_tabs(&mut self, active_tabs: u32) {
        let tabs = if active_tabs == 0 { 1 } else { active_tabs };
        self.profile.active_tabs = tabs;
        let scaled = align_down_slab(self.profile.hard_budget_bytes / (tabs as usize));
        self.profile.per_tab_budget_bytes = if scaled < JETSAM_MIN_BUDGET_BYTES {
            JETSAM_MIN_BUDGET_BYTES
        } else {
            scaled
        };
    }

    pub fn record_driver_oom_signal(&mut self) {
        self.oom_events_observed = self.oom_events_observed.saturating_add(1);
        let halved = align_down_slab((self.profile.per_tab_budget_bytes * 3) / 4);
        self.profile.per_tab_budget_bytes = if halved < JETSAM_MIN_BUDGET_BYTES {
            JETSAM_MIN_BUDGET_BYTES
        } else {
            halved
        };
    }

    #[must_use]
    pub fn evaluate_allocation(
        &mut self,
        current_used_bytes: usize,
        requested_bytes: usize,
        is_essential: bool,
    ) -> (JetsamDecision, WatermarkAction) {
        let projected = current_used_bytes.saturating_add(requested_bytes);
        let action = self.watermarks.update(projected, self.profile.per_tab_budget_bytes);

        if projected > self.profile.per_tab_budget_bytes {
            return (JetsamDecision::RejectPreserveStability, action);
        }

        let decision = match action.tier {
            WatermarkTier::Nominal => JetsamDecision::Allow,
            WatermarkTier::Elevated => {
                if is_essential {
                    JetsamDecision::Allow
                } else {
                    JetsamDecision::ShedSpeculativeAndRetry
                }
            }
            WatermarkTier::Pressure => {
                if is_essential {
                    JetsamDecision::AllowAfterEviction
                } else {
                    JetsamDecision::RejectPreserveStability
                }
            }
            WatermarkTier::Critical => JetsamDecision::RejectPreserveStability,
        };
        (decision, action)
    }
}

#[must_use]
const fn align_down_slab(bytes: usize) -> usize {
    (bytes / PROGRESSIVE_SLAB_BYTES) * PROGRESSIVE_SLAB_BYTES
}

#[cfg(test)]
mod tests {
    use super::*;
    use pm_profiler::{DeterminismGrade, GpuArchitectureClass};

    #[test]
    fn mobile_tbdr_jetsam_shrinks_budget_on_oom_and_multitab() {
        let hw = HardwareProfileSummary {
            tier: ComputeTier::MobileTbdrHigh,
            arch_class: GpuArchitectureClass::MobileTbdr,
            determinism_grade: DeterminismGrade::BitExactVerified,
            effective_bandwidth_gbps: 42.0,
            peak_fp32_gflops: 1_000.0,
            ridge_point_flops_per_byte: 23.8,
            subgroup_size: 32,
            estimated_compute_units: 8,
            max_smem_bytes: 16_384,
            max_invocations: 256,
            max_regs_per_thread: 48,
            is_tbdr: true,
            has_shader_f16: true,
            baseline_cadence_us: 2_900.0,
            requires_async_rfp_fine_pass: false,
            measurement_rel_error: 0.004,
        };
        let mut guard = JetsamOomGuard::from_hardware_profile(&hw, 2);
        assert_eq!(guard.effective_budget_bytes(), 96 * 1024 * 1024);

        let (dec, _) = guard.evaluate_allocation(90 * 1024 * 1024, 4 * 1024 * 1024, false);
        assert_eq!(dec, JetsamDecision::RejectPreserveStability);

        guard.record_driver_oom_signal();
        assert_eq!(guard.oom_events_observed(), 1);
        assert!(guard.effective_budget_bytes() < 96 * 1024 * 1024);
    }
}