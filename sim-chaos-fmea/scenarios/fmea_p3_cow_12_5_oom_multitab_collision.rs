use pm_profiler::{
    ComputeTier, DeterminismGrade, GpuArchitectureClass, HardwareProfileSummary,
};
use pm_tlsf_vram::{
    COW_GROUP_COUNT, CowError, JetsamOomGuard, PROGRESSIVE_SLAB_BYTES, ProgressiveSlabArena,
    Staggered8GroupCow,
};

#[test]
fn fmea_p3_cow_12_5_ceiling_and_multitab_budget_isolation() {
    let hw = HardwareProfileSummary {
        tier: ComputeTier::IntegratedHigh,
        arch_class: GpuArchitectureClass::ImmediateModeDiscrete,
        determinism_grade: DeterminismGrade::BitExactVerified,
        effective_bandwidth_gbps: 75.0,
        peak_fp32_gflops: 2_000.0,
        ridge_point_flops_per_byte: 26.6,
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
    };

    let mut guard = JetsamOomGuard::from_hardware_profile(&hw, 1);
    let single_tab_budget = guard.effective_budget_bytes();
    guard.update_active_tabs(4);
    assert!(guard.effective_budget_bytes() <= single_tab_budget / 4);

    let shard_total = 64 * 1024 * 1024;
    let Ok(mut cow) = Staggered8GroupCow::try_new(shard_total) else {
        assert_eq!(0, 1);
        return;
    };
    let Ok(mut arena) = ProgressiveSlabArena::try_new(guard.effective_budget_bytes()) else {
        assert_eq!(0, 1);
        return;
    };

    for g in 0..COW_GROUP_COUNT {
        let Ok(shadow_bytes) = cow.begin_group_shadow(g) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(shadow_bytes, 8 * 1024 * 1024);
        assert!(cow.within_12_5_percent_ceiling());
        assert_eq!(
            cow.begin_group_shadow((g + 1) % COW_GROUP_COUNT),
            Err(CowError::ConcurrentGroupActive {
                active_group: g,
                requested_group: (g + 1) % COW_GROUP_COUNT,
            })
        );

        let Ok(alloc) = arena.allocate(shadow_bytes) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(arena.free(alloc), Ok(()));
        assert!(cow.commit_active_group(g).is_ok());
    }
    assert_eq!(cow.epoch_counter(), 1);
    assert!(arena.stats().committed_bytes <= PROGRESSIVE_SLAB_BYTES);
}