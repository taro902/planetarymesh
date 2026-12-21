use pm_numerics::{
    M8_HALF, OZAKI_FMA_TILE_K, OZAKI_MAX_DIGIT, RNS_SPLIT_K_MAX, ozaki_decompose_f32_exact,
    ozaki_dot_tile_exact_i32, rns_dot_split_k, split_k_pass_count,
};
use pm_profiler::{
    ComputeTier, DeterminismGrade, DeterminismRequirement, GpuArchitectureClass,
    HardwareProfileSummary, UberKernelId, WorkloadDescriptor, WorkloadKind,
    select_uber_kernel_plan,
};

#[test]
fn fmea_p1_rns_split_k_and_minami_ozaki_extreme_outlier_switch() {
    let profile = HardwareProfileSummary {
        tier: ComputeTier::DiscreteMid,
        arch_class: GpuArchitectureClass::ImmediateModeDiscrete,
        determinism_grade: DeterminismGrade::BitExactVerified,
        effective_bandwidth_gbps: 240.0,
        peak_fp32_gflops: 8_000.0,
        ridge_point_flops_per_byte: 33.3,
        subgroup_size: 32,
        estimated_compute_units: 32,
        max_smem_bytes: 32_768,
        max_invocations: 256,
        max_regs_per_thread: 96,
        is_tbdr: false,
        has_shader_f16: true,
        baseline_cadence_us: 2_900.0,
        requires_async_rfp_fine_pass: false,
        measurement_rel_error: 0.004,
    };

    let Ok(rns_plan) = select_uber_kernel_plan(
        &profile,
        WorkloadDescriptor {
            kind: WorkloadKind::DenseGemm,
            determinism: DeterminismRequirement::StrictBitExact,
            m: 1_024,
            n: 1_024,
            k: 24_576,
            outlier_dynamic_ratio: 10.0,
        },
    ) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(rns_plan.primary_kernel, UberKernelId::Uber01RnsCrtGemmK1024);
    assert_eq!(rns_plan.split_k_passes, split_k_pass_count(24_576));
    assert_eq!(rns_plan.split_k_passes, 3);

    let a_max = [16_777_215i32; 512];
    let b_max = [-16_777_215i32; 512];
    let Ok(rns_out) = rns_dot_split_k(&a_max, &b_max) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(rns_out.signed_value, 512i64 * 16_777_215i64 * -16_777_215i64);
    assert!((RNS_SPLIT_K_MAX as u128) * (1u128 << 48) < (M8_HALF as u128));

    let Ok(ozaki_plan) = select_uber_kernel_plan(
        &profile,
        WorkloadDescriptor {
            kind: WorkloadKind::DenseGemm,
            determinism: DeterminismRequirement::StrictBitExact,
            m: 1_024,
            n: 1_024,
            k: 4_096,
            outlier_dynamic_ratio: 2_048.0,
        },
    ) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(ozaki_plan.primary_kernel, UberKernelId::Uber03MinamiOzakiExtract);
    assert_eq!(ozaki_plan.epilogue_kernel, Some(UberKernelId::Uber04MinamiOzakiGemmK256));

    let outlier_val = 1.25e18f32;
    let Ok(dec) = ozaki_decompose_f32_exact(outlier_val) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(dec.final_residual, 0.0);

    let digits_a = [OZAKI_MAX_DIGIT; OZAKI_FMA_TILE_K];
    let digits_b = [OZAKI_MAX_DIGIT; OZAKI_FMA_TILE_K];
    assert_eq!(ozaki_dot_tile_exact_i32(&digits_a, &digits_b), Ok(4_129_024));
}