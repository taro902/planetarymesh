use crate::epoch0_adapter_limits::{Epoch0Report, relative_timer_error};
use crate::epoch1_adaptive_iter_bandwidth::Epoch1Report;
use crate::epoch2_roofline_cu_subgroup::{Epoch2Report, compute_ridge_point};
use crate::epoch3_bank_tbdr_detector::{Epoch3Report, GpuArchitectureClass};
use crate::epoch4_golden_determinism_gate::{DeterminismGrade, Epoch4Report};

pub const TOTAL_BOOT_BUDGET_US: u32 = 20_000;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ComputeTier {
    WasmCpuFallback = 0,
    MobileTbdrLow = 1,
    MobileTbdrHigh = 2,
    IntegratedLow = 3,
    IntegratedHigh = 4,
    DiscreteMid = 5,
    AppleUnified = 6,
    DiscreteHigh = 7,
}

impl ComputeTier {
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub const fn max_regs_per_thread(self) -> u32 {
        match self {
            Self::WasmCpuFallback => 32,
            Self::MobileTbdrLow => 32,
            Self::MobileTbdrHigh => 48,
            Self::IntegratedLow => 48,
            Self::IntegratedHigh => 64,
            Self::DiscreteMid => 96,
            Self::AppleUnified => 64,
            Self::DiscreteHigh => 128,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HardwareProfileSummary {
    pub tier: ComputeTier,
    pub arch_class: GpuArchitectureClass,
    pub determinism_grade: DeterminismGrade,
    pub effective_bandwidth_gbps: f32,
    pub peak_fp32_gflops: f32,
    pub ridge_point_flops_per_byte: f32,
    pub subgroup_size: u32,
    pub estimated_compute_units: u32,
    pub max_smem_bytes: u32,
    pub max_invocations: u32,
    pub max_regs_per_thread: u32,
    pub is_tbdr: bool,
    pub has_shader_f16: bool,
    pub baseline_cadence_us: f32,
    pub requires_async_rfp_fine_pass: bool,
    pub measurement_rel_error: f32,
}

#[must_use]
pub fn classify_tier_from_metrics(
    arch_class: GpuArchitectureClass,
    peak_gflops: f32,
    bandwidth_gbps: f32,
    grade: DeterminismGrade,
) -> ComputeTier {
    if grade == DeterminismGrade::QuarantinedNonDeterministic
        || arch_class == GpuArchitectureClass::SoftwareFallback
        || peak_gflops < 50.0
    {
        return ComputeTier::WasmCpuFallback;
    }

    match arch_class {
        GpuArchitectureClass::UnifiedTileMemory => ComputeTier::AppleUnified,
        GpuArchitectureClass::MobileTbdr => {
            if peak_gflops >= 900.0 && bandwidth_gbps >= 35.0 {
                ComputeTier::MobileTbdrHigh
            } else {
                ComputeTier::MobileTbdrLow
            }
        }
        GpuArchitectureClass::ImmediateModeDiscrete => {
            if peak_gflops >= 12_000.0 && bandwidth_gbps >= 320.0 {
                ComputeTier::DiscreteHigh
            } else if peak_gflops >= 4_000.0 && bandwidth_gbps >= 140.0 {
                ComputeTier::DiscreteMid
            } else if peak_gflops >= 1_200.0 && bandwidth_gbps >= 50.0 {
                ComputeTier::IntegratedHigh
            } else {
                ComputeTier::IntegratedLow
            }
        }
        GpuArchitectureClass::SoftwareFallback => ComputeTier::WasmCpuFallback,
    }
}

#[must_use]
pub fn classify_hardware_profile(
    e0: &Epoch0Report,
    e1: &Epoch1Report,
    e2: &Epoch2Report,
    e3: &Epoch3Report,
    e4: &Epoch4Report,
) -> HardwareProfileSummary {
    let tier = classify_tier_from_metrics(
        e3.arch_class,
        e2.peak_fp32_gflops,
        e1.effective_bandwidth_gbps,
        e4.golden.grade,
    );

    HardwareProfileSummary {
        tier,
        arch_class: e3.arch_class,
        determinism_grade: e4.golden.grade,
        effective_bandwidth_gbps: e1.effective_bandwidth_gbps,
        peak_fp32_gflops: e2.peak_fp32_gflops,
        ridge_point_flops_per_byte: e2.ridge_point_flops_per_byte,
        subgroup_size: e2.detected_subgroup_size,
        estimated_compute_units: e2.estimated_compute_units,
        max_smem_bytes: e0.effective_smem_bytes,
        max_invocations: e0.effective_max_invocations,
        max_regs_per_thread: tier.max_regs_per_thread(),
        is_tbdr: e3.is_tbdr,
        has_shader_f16: e0.has_shader_f16,
        baseline_cadence_us: e4.baseline_cadence_us,
        requires_async_rfp_fine_pass: e0.timer.requires_async_rfp_fine_pass,
        measurement_rel_error: e0.timer.boot_worst_case_rel_error,
    }
}

#[must_use]
pub fn apply_async_rfp_fine_pass(
    mut summary: HardwareProfileSummary,
    fine_bandwidth_gbps: f32,
    fine_peak_gflops: f32,
    granularity_us: f32,
) -> HardwareProfileSummary {
    summary.effective_bandwidth_gbps = fine_bandwidth_gbps;
    summary.peak_fp32_gflops = fine_peak_gflops;
    summary.ridge_point_flops_per_byte = compute_ridge_point(fine_peak_gflops, fine_bandwidth_gbps);
    summary.tier = classify_tier_from_metrics(
        summary.arch_class,
        fine_peak_gflops,
        fine_bandwidth_gbps,
        summary.determinism_grade,
    );
    summary.max_regs_per_thread = summary.tier.max_regs_per_thread();
    summary.requires_async_rfp_fine_pass = false;
    summary.measurement_rel_error = relative_timer_error(20_000.0, granularity_us);
    summary
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::epoch0_adapter_limits::{AdapterLimitsInput, evaluate_epoch0};
    use crate::epoch1_adaptive_iter_bandwidth::{BANDWIDTH_PROBE_BYTES, evaluate_epoch1};
    use crate::epoch2_roofline_cu_subgroup::evaluate_epoch2;
    use crate::epoch3_bank_tbdr_detector::evaluate_epoch3;
    use crate::epoch4_golden_determinism_gate::{compute_expected_golden_words, evaluate_epoch4};

    #[test]
    fn full_5epoch_classification_and_async_rfp_refinement() {
        let limits = AdapterLimitsInput {
            max_storage_buffer_binding_size: 512 * 1024 * 1024,
            max_buffer_size: 1024 * 1024 * 1024,
            max_compute_workgroup_storage_size: 32_768,
            max_compute_invocations_per_workgroup: 256,
            max_compute_workgroup_size_x: 256,
            max_compute_workgroup_size_y: 256,
            max_compute_workgroup_size_z: 64,
            min_storage_buffer_offset_alignment: 256,
            oom_probe_16mib_passed: true,
            has_shader_f16: true,
            has_subgroups: true,
            has_timestamp_query: false,
        };
        let rfp_samples = [0.0, 1000.0, 2000.0];
        let Ok(e0) = evaluate_epoch0(limits, &rfp_samples) else {
            assert_eq!(0, 1);
            return;
        };
        let e1 = evaluate_epoch1(
            32,
            BANDWIDTH_PROBE_BYTES as u64,
            2_000.0,
            e0.timer.observed_granularity_us,
            &[10.0, 12.0, 25.0, 40.0, 120.0],
        );
        let e2 = evaluate_epoch2(
            131_072,
            1_000,
            2_000.0,
            e0.timer.observed_granularity_us,
            e1.effective_bandwidth_gbps,
            &[480.0, 470.0, 465.0, 240.0, 238.0],
        );
        let e3 = evaluate_epoch3(
            &[100.0, 140.0, 220.0, 380.0, 900.0],
            110.0,
            300.0,
            600.0,
            e0.timer.observed_granularity_us,
            e2.peak_fp32_gflops,
            e1.effective_bandwidth_gbps,
        );
        let golden = compute_expected_golden_words();
        let e4 = evaluate_epoch4(&golden, 2_800.0, e0.timer.observed_granularity_us);

        let profile = classify_hardware_profile(&e0, &e1, &e2, &e3, &e4);
        assert!(profile.requires_async_rfp_fine_pass);
        assert!(profile.tier.as_u8() <= 7);

        let refined = apply_async_rfp_fine_pass(profile, 420.0, 15_500.0, 1_000.0);
        assert!(!refined.requires_async_rfp_fine_pass);
        assert_eq!(refined.tier, ComputeTier::DiscreteHigh);
        assert!((refined.measurement_rel_error - 0.025).abs() < 1e-6);
    }
}