use pm_numerics::split_k_pass_count;

use crate::epoch4_golden_determinism_gate::DeterminismGrade;
use crate::polyhedral_autotuner::{AutotunedTileSchedule, autotune_gemm_schedule};
use crate::tier_classifier::{ComputeTier, HardwareProfileSummary};

pub const OUTLIER_OZAKI_SWITCH_RATIO: f32 = 64.0;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UberKernelId {
    Uber01RnsCrtGemmK1024 = 1,
    Uber02GarnerMrcReconstruct = 2,
    Uber03MinamiOzakiExtract = 3,
    Uber04MinamiOzakiGemmK256 = 4,
    Uber05Fp16Bf16FusedGemm = 5,
    Uber06Int4Int8DequantGemm = 6,
    Uber07BlockedEllpackSpmm = 7,
    Uber08ThreeBinReduce = 8,
    Uber09Q824RemezNonlinear = 9,
    Uber10TopKEf21Compress = 10,
    Uber11AdamW8BitStep = 11,
    Uber12WavefrontBvhRay = 12,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkloadKind {
    DenseGemm = 0,
    QuantizedGemm = 1,
    SparseEllpack = 2,
    Reduction = 3,
    NonlinearActivation = 4,
    GradientCompress = 5,
    OptimizerStep = 6,
    RayCompaction = 7,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeterminismRequirement {
    StrictBitExact = 0,
    BoundedHigham = 1,
    BestEffort = 2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkloadDescriptor {
    pub kind: WorkloadKind,
    pub determinism: DeterminismRequirement,
    pub m: u32,
    pub n: u32,
    pub k: u32,
    pub outlier_dynamic_ratio: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectionError {
    ZeroDimension,
    StrictDeterminismRejectedOnQuarantinedDevice,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KernelDispatchPlan {
    pub primary_kernel: UberKernelId,
    pub epilogue_kernel: Option<UberKernelId>,
    pub split_k_passes: usize,
    pub tile_schedule: Option<AutotunedTileSchedule>,
    pub dispatch_grid: [u32; 3],
    pub execute_on_cpu_wasm_fallback: bool,
}

#[must_use]
pub fn select_uber_kernel_plan(
    profile: &HardwareProfileSummary,
    workload: WorkloadDescriptor,
) -> Result<KernelDispatchPlan, SelectionError> {
    if workload.m == 0 {
        return Err(SelectionError::ZeroDimension);
    }
    if workload.determinism == DeterminismRequirement::StrictBitExact
        && profile.determinism_grade == DeterminismGrade::QuarantinedNonDeterministic
    {
        return Err(SelectionError::StrictDeterminismRejectedOnQuarantinedDevice);
    }

    let cpu_fallback = profile.tier == ComputeTier::WasmCpuFallback;

    match workload.kind {
        WorkloadKind::DenseGemm => {
            if workload.n == 0 || workload.k == 0 {
                return Err(SelectionError::ZeroDimension);
            }
            if workload.determinism == DeterminismRequirement::StrictBitExact {
                let use_ozaki = workload.outlier_dynamic_ratio > OUTLIER_OZAKI_SWITCH_RATIO
                    || profile.determinism_grade == DeterminismGrade::BoundedHighamOnly;
                if use_ozaki {
                    let sched = autotune_gemm_schedule(profile, workload.m, workload.n, workload.k, 12);
                    let gx = workload.n.div_ceil(16);
                    let gy = workload.m.div_ceil(16);
                    Ok(KernelDispatchPlan {
                        primary_kernel: UberKernelId::Uber03MinamiOzakiExtract,
                        epilogue_kernel: Some(UberKernelId::Uber04MinamiOzakiGemmK256),
                        split_k_passes: 1,
                        tile_schedule: Some(sched),
                        dispatch_grid: [gx, gy, 1],
                        execute_on_cpu_wasm_fallback: cpu_fallback,
                    })
                } else {
                    let passes = split_k_pass_count(workload.k as usize);
                    let sched = autotune_gemm_schedule(profile, workload.m, workload.n, workload.k, 14);
                    let gx = workload.n.div_ceil(32);
                    let gy = workload.m.div_ceil(32);
                    Ok(KernelDispatchPlan {
                        primary_kernel: UberKernelId::Uber01RnsCrtGemmK1024,
                        epilogue_kernel: Some(UberKernelId::Uber02GarnerMrcReconstruct),
                        split_k_passes: passes,
                        tile_schedule: Some(sched),
                        dispatch_grid: [gx, gy, 8],
                        execute_on_cpu_wasm_fallback: cpu_fallback,
                    })
                }
            } else {
                let sched = autotune_gemm_schedule(profile, workload.m, workload.n, workload.k, 8);
                let gx = workload.n.div_ceil(32);
                let gy = workload.m.div_ceil(32);
                Ok(KernelDispatchPlan {
                    primary_kernel: UberKernelId::Uber05Fp16Bf16FusedGemm,
                    epilogue_kernel: None,
                    split_k_passes: 1,
                    tile_schedule: Some(sched),
                    dispatch_grid: [gx, gy, 1],
                    execute_on_cpu_wasm_fallback: cpu_fallback,
                })
            }
        }
        WorkloadKind::QuantizedGemm => {
            if workload.n == 0 || workload.k == 0 {
                return Err(SelectionError::ZeroDimension);
            }
            Ok(KernelDispatchPlan {
                primary_kernel: UberKernelId::Uber06Int4Int8DequantGemm,
                epilogue_kernel: None,
                split_k_passes: 1,
                tile_schedule: None,
                dispatch_grid: [workload.n.div_ceil(16), workload.m.div_ceil(16), 1],
                execute_on_cpu_wasm_fallback: cpu_fallback,
            })
        }
        WorkloadKind::SparseEllpack => {
            if workload.n == 0 || workload.k == 0 {
                return Err(SelectionError::ZeroDimension);
            }
            Ok(KernelDispatchPlan {
                primary_kernel: UberKernelId::Uber07BlockedEllpackSpmm,
                epilogue_kernel: None,
                split_k_passes: 1,
                tile_schedule: None,
                dispatch_grid: [workload.n.div_ceil(16), workload.m.div_ceil(16), 1],
                execute_on_cpu_wasm_fallback: cpu_fallback,
            })
        }
        WorkloadKind::Reduction => Ok(KernelDispatchPlan {
            primary_kernel: UberKernelId::Uber08ThreeBinReduce,
            epilogue_kernel: None,
            split_k_passes: 1,
            tile_schedule: None,
            dispatch_grid: [workload.m.div_ceil(256), 1, 1],
            execute_on_cpu_wasm_fallback: cpu_fallback,
        }),
        WorkloadKind::NonlinearActivation => Ok(KernelDispatchPlan {
            primary_kernel: UberKernelId::Uber09Q824RemezNonlinear,
            epilogue_kernel: None,
            split_k_passes: 1,
            tile_schedule: None,
            dispatch_grid: [workload.m, 1, 1],
            execute_on_cpu_wasm_fallback: cpu_fallback,
        }),
        WorkloadKind::GradientCompress => Ok(KernelDispatchPlan {
            primary_kernel: UberKernelId::Uber10TopKEf21Compress,
            epilogue_kernel: None,
            split_k_passes: 1,
            tile_schedule: None,
            dispatch_grid: [workload.m.div_ceil(256), 1, 1],
            execute_on_cpu_wasm_fallback: cpu_fallback,
        }),
        WorkloadKind::OptimizerStep => Ok(KernelDispatchPlan {
            primary_kernel: UberKernelId::Uber11AdamW8BitStep,
            epilogue_kernel: None,
            split_k_passes: 1,
            tile_schedule: None,
            dispatch_grid: [workload.m.div_ceil(256), 1, 1],
            execute_on_cpu_wasm_fallback: cpu_fallback,
        }),
        WorkloadKind::RayCompaction => Ok(KernelDispatchPlan {
            primary_kernel: UberKernelId::Uber12WavefrontBvhRay,
            epilogue_kernel: None,
            split_k_passes: 1,
            tile_schedule: None,
            dispatch_grid: [workload.m.div_ceil(128), 1, 1],
            execute_on_cpu_wasm_fallback: cpu_fallback,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::epoch3_bank_tbdr_detector::GpuArchitectureClass;

    fn sample_profile(grade: DeterminismGrade) -> HardwareProfileSummary {
        HardwareProfileSummary {
            tier: ComputeTier::DiscreteMid,
            arch_class: GpuArchitectureClass::ImmediateModeDiscrete,
            determinism_grade: grade,
            effective_bandwidth_gbps: 280.0,
            peak_fp32_gflops: 9_000.0,
            ridge_point_flops_per_byte: 32.1,
            subgroup_size: 32,
            estimated_compute_units: 36,
            max_smem_bytes: 32_768,
            max_invocations: 256,
            max_regs_per_thread: 96,
            is_tbdr: false,
            has_shader_f16: true,
            baseline_cadence_us: 2_900.0,
            requires_async_rfp_fine_pass: false,
            measurement_rel_error: 0.004,
        }
    }

    #[test]
    fn rns_split_k_and_ozaki_outlier_selection() {
        let prof = sample_profile(DeterminismGrade::BitExactVerified);
        let Ok(rns_plan) = select_uber_kernel_plan(
            &prof,
            WorkloadDescriptor {
                kind: WorkloadKind::DenseGemm,
                determinism: DeterminismRequirement::StrictBitExact,
                m: 1_024,
                n: 1_024,
                k: 16_384,
                outlier_dynamic_ratio: 12.0,
            },
        ) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(rns_plan.primary_kernel, UberKernelId::Uber01RnsCrtGemmK1024);
        assert_eq!(rns_plan.epilogue_kernel, Some(UberKernelId::Uber02GarnerMrcReconstruct));
        assert_eq!(rns_plan.split_k_passes, 2);

        let Ok(ozaki_plan) = select_uber_kernel_plan(
            &prof,
            WorkloadDescriptor {
                kind: WorkloadKind::DenseGemm,
                determinism: DeterminismRequirement::StrictBitExact,
                m: 1_024,
                n: 1_024,
                k: 4_096,
                outlier_dynamic_ratio: 1_024.0,
            },
        ) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(ozaki_plan.primary_kernel, UberKernelId::Uber03MinamiOzakiExtract);
        assert_eq!(ozaki_plan.epilogue_kernel, Some(UberKernelId::Uber04MinamiOzakiGemmK256));

        let bad_prof = sample_profile(DeterminismGrade::QuarantinedNonDeterministic);
        assert_eq!(
            select_uber_kernel_plan(
                &bad_prof,
                WorkloadDescriptor {
                    kind: WorkloadKind::DenseGemm,
                    determinism: DeterminismRequirement::StrictBitExact,
                    m: 256,
                    n: 256,
                    k: 256,
                    outlier_dynamic_ratio: 2.0,
                },
            ),
            Err(SelectionError::StrictDeterminismRejectedOnQuarantinedDevice)
        );
    }
}