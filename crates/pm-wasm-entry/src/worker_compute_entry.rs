use core::sync::atomic::Ordering;

use pm_abi::control_page_from_ptr;
use pm_profiler::{
    ComputeTier, DeterminismGrade, DeterminismRequirement, GOLDEN_OUTPUT_WORDS,
    GpuArchitectureClass, HardwareProfileSummary, WorkloadDescriptor, WorkloadKind,
    select_uber_kernel_plan, verify_golden_words,
};
use pm_scheduler::{SandboxEvent, SandboxLifecycleFsm, ThermalPiDutyGovernor};
use pm_tlsf_vram::{
    PROGRESSIVE_SLAB_BYTES, Staggered8GroupCow, WatermarkController, WatermarkTier,
};

use crate::{SpinLock, check_ptr_range};

pub struct ComputeWorkerRuntime {
    pub profile: HardwareProfileSummary,
    pub thermal_governor: ThermalPiDutyGovernor,
    pub watermarks: WatermarkController,
    pub sandbox: SandboxLifecycleFsm,
    pub cow_tracker: Option<Staggered8GroupCow>,
    pub vram_budget_bytes: usize,
}

impl ComputeWorkerRuntime {
    #[must_use]
    pub const fn new_default() -> Self {
        Self {
            profile: HardwareProfileSummary {
                tier: ComputeTier::IntegratedHigh,
                arch_class: GpuArchitectureClass::ImmediateModeDiscrete,
                determinism_grade: DeterminismGrade::BitExactVerified,
                effective_bandwidth_gbps: 80.0,
                peak_fp32_gflops: 2_500.0,
                ridge_point_flops_per_byte: 31.25,
                subgroup_size: 32,
                estimated_compute_units: 16,
                max_smem_bytes: 16_384,
                max_invocations: 256,
                max_regs_per_thread: 64,
                is_tbdr: false,
                has_shader_f16: true,
                baseline_cadence_us: 2_900.0,
                requires_async_rfp_fine_pass: false,
                measurement_rel_error: 0.004,
            },
            thermal_governor: ThermalPiDutyGovernor::new(8_000),
            watermarks: WatermarkController::new(),
            sandbox: SandboxLifecycleFsm::new(),
            cow_tracker: None,
            vram_budget_bytes: 16 * PROGRESSIVE_SLAB_BYTES,
        }
    }

    pub fn configure(&mut self, base_quantum_us: u32, vram_budget_bytes: usize) {
        self.thermal_governor = ThermalPiDutyGovernor::new(base_quantum_us);
        self.vram_budget_bytes = if vram_budget_bytes < PROGRESSIVE_SLAB_BYTES {
            PROGRESSIVE_SLAB_BYTES
        } else {
            vram_budget_bytes
        };
        let aligned_cow = (self.vram_budget_bytes / 2048) * 2048;
        self.cow_tracker = Staggered8GroupCow::try_new(aligned_cow).ok();
        let _ = self.sandbox.handle_event(SandboxEvent::ProfilingCompleted {
            bit_exact_verified: true,
        });
        let _ = self.sandbox.handle_event(SandboxEvent::PrimaryLeaseAcquired);
    }

    #[must_use]
    pub fn step_thermal(&mut self, observed_cadence_us: f32, baseline_tbase_us: f32) -> u32 {
        let out = self
            .thermal_governor
            .step(observed_cadence_us, baseline_tbase_us);
        out.compute_quantum_us
    }

    #[must_use]
    pub fn eval_vram_watermark(&mut self, used_bytes: usize, budget_bytes: usize) -> WatermarkTier {
        let eff_budget = if budget_bytes == 0 {
            self.vram_budget_bytes
        } else {
            budget_bytes
        };
        let action = self.watermarks.update(used_bytes, eff_budget);
        let _ = self
            .sandbox
            .handle_event(SandboxEvent::VramWatermarkChanged(action.tier));
        action.tier
    }

    #[must_use]
    pub fn select_gemm_packed(
        &self,
        m: u32,
        n: u32,
        k: u32,
        outlier_ratio: f32,
        strict_exact: bool,
    ) -> u32 {
        let det = if strict_exact {
            DeterminismRequirement::StrictBitExact
        } else {
            DeterminismRequirement::BoundedHigham
        };
        let desc = WorkloadDescriptor {
            kind: WorkloadKind::DenseGemm,
            determinism: det,
            m,
            n,
            k,
            outlier_dynamic_ratio: outlier_ratio,
        };
        match select_uber_kernel_plan(&self.profile, desc) {
            Ok(plan) => {
                let primary = (plan.primary_kernel as u32) & 0xFF;
                let epilogue = match plan.epilogue_kernel {
                    Some(e) => (e as u32) & 0xFF,
                    None => 0,
                };
                let passes = (plan.split_k_passes as u32).min(0xFFFF);
                primary | (epilogue << 8) | (passes << 16)
            }
            Err(_) => 0,
        }
    }
}

static COMPUTE_RT: SpinLock<ComputeWorkerRuntime> = SpinLock::new(ComputeWorkerRuntime::new_default());

#[unsafe(no_mangle)]
pub extern "C" fn pm_compute_init(base_quantum_us: u32, vram_budget_bytes: usize) -> u32 {
    let mut rt = COMPUTE_RT.lock();
    rt.configure(base_quantum_us, vram_budget_bytes);
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_compute_step_thermal(
    sab_ptr: *mut u8,
    sab_len: usize,
    observed_cadence_us: f32,
    baseline_tbase_us: f32,
) -> u32 {
    let mut rt = COMPUTE_RT.lock();
    let quantum = rt.step_thermal(observed_cadence_us, baseline_tbase_us);
    if !sab_ptr.is_null()
        && let Ok(ctrl) = unsafe { control_page_from_ptr(sab_ptr.cast_const(), sab_len) } {
            ctrl.histogram_ctrl
                .compute_quantum_us
                .store(quantum, Ordering::Release);
        }
    quantum
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_compute_select_gemm_kernel(
    m: u32,
    n: u32,
    k: u32,
    outlier_ratio: f32,
    strict_exact: u32,
) -> u32 {
    let rt = COMPUTE_RT.lock();
    rt.select_gemm_packed(m, n, k, outlier_ratio, strict_exact != 0)
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_compute_eval_vram_watermark(used_bytes: usize, budget_bytes: usize) -> u32 {
    let mut rt = COMPUTE_RT.lock();
    rt.eval_vram_watermark(used_bytes, budget_bytes) as u32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_compute_verify_golden_64vec(
    observed_ptr: *const u32,
    word_count: usize,
) -> u32 {
    if word_count != GOLDEN_OUTPUT_WORDS
        || !check_ptr_range(
            observed_ptr.addr(),
            GOLDEN_OUTPUT_WORDS * core::mem::size_of::<u32>(),
        )
    {
        return 0;
    }
    let mut arr = [0u32; GOLDEN_OUTPUT_WORDS];
    let mut i = 0usize;
    while i < GOLDEN_OUTPUT_WORDS {
        arr[i] = unsafe { observed_ptr.add(i).read_unaligned() };
        i += 1;
    }
    let res = verify_golden_words(&arr);
    let mut rt = COMPUTE_RT.lock();
    rt.profile.determinism_grade = res.grade;
    if res.passed { 1 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pm_profiler::UberKernelId;

    #[test]
    fn compute_entry_selects_splitk_rns_and_ozaki_outliers() {
        let mut rt = ComputeWorkerRuntime::new_default();
        rt.configure(8_000, 128 * 1024 * 1024);

        let rns_packed = rt.select_gemm_packed(1_024, 1_024, 16_384, 8.0, true);
        assert_eq!(rns_packed & 0xFF, UberKernelId::Uber01RnsCrtGemmK1024 as u32);
        assert_eq!(rns_packed >> 16, 2);

        let ozaki_packed = rt.select_gemm_packed(1_024, 1_024, 4_096, 512.0, true);
        assert_eq!(ozaki_packed & 0xFF, UberKernelId::Uber03MinamiOzakiExtract as u32);
    }

    #[test]
    fn compute_entry_reads_unaligned_golden_vector() {
        let _guard = crate::COMPUTE_RT_TEST_GUARD.lock();
        let buf = [0u8; GOLDEN_OUTPUT_WORDS * 4 + 4];
        let ptr = unsafe { buf.as_ptr().add(1).cast::<u32>() };
        let _ = unsafe { pm_compute_verify_golden_64vec(ptr, GOLDEN_OUTPUT_WORDS) };
        assert_eq!(unsafe { pm_compute_verify_golden_64vec(ptr, GOLDEN_OUTPUT_WORDS - 1) }, 0);
        let expected = pm_profiler::compute_expected_golden_words();
        assert_eq!(unsafe { pm_compute_verify_golden_64vec(expected.as_ptr(), GOLDEN_OUTPUT_WORDS) }, 1);
    }

    #[test]
    fn prop_compute_exports_adversarial_c_abi_bounds() {
        let _guard = crate::COMPUTE_RT_TEST_GUARD.lock();
        assert_eq!(pm_compute_init(0, 0), 1);
        assert_eq!(pm_compute_init(u32::MAX, usize::MAX), 1);
        let _ = unsafe { pm_compute_step_thermal(core::ptr::null_mut(), 0, f32::NAN, f32::INFINITY) };
        let _ = unsafe { pm_compute_step_thermal(core::ptr::null_mut(), usize::MAX, -1.0, 0.0) };
        let _ = pm_compute_select_gemm_kernel(0, 0, 0, 0.0, 0);
        let _ = pm_compute_select_gemm_kernel(u32::MAX, u32::MAX, u32::MAX, f32::NAN, u32::MAX);
        let _ = pm_compute_eval_vram_watermark(0, 0);
        let _ = pm_compute_eval_vram_watermark(usize::MAX, usize::MAX);
        assert_eq!(unsafe { pm_compute_verify_golden_64vec(core::ptr::null(), 0) }, 0);
        assert_eq!(unsafe { pm_compute_verify_golden_64vec(core::ptr::null(), GOLDEN_OUTPUT_WORDS) }, 0);
        assert_eq!(unsafe { pm_compute_verify_golden_64vec(core::ptr::null(), usize::MAX) }, 0);
        let mut small = [0u32; 4];
        assert_eq!(unsafe { pm_compute_verify_golden_64vec(small.as_ptr(), usize::MAX) }, 0);
        small[0] = 1;
        assert_eq!(unsafe { pm_compute_verify_golden_64vec(small.as_ptr(), 4) }, 0);
    }
}