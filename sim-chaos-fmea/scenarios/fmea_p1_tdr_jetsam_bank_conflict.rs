use pm_profiler::{
    AdapterLimitsInput, BANDWIDTH_PROBE_BYTES, PORTABLE_MAX_SMEM_BYTES,
    TBDR_SCATTER_RATIO_THRESHOLD, autotune_gemm_schedule, classify_hardware_profile,
    compute_expected_golden_words, evaluate_epoch0, evaluate_epoch1, evaluate_epoch2,
    evaluate_epoch3, evaluate_epoch4, verify_swizzle_32_banks,
};
use pm_tlsf_vram::{JetsamDecision, JetsamOomGuard};

#[test]
fn fmea_p1_mobile_tbdr_jetsam_and_xor_swizzle_zero_bank_conflict() {
    let limits = AdapterLimitsInput {
        max_storage_buffer_binding_size: 134_217_728,
        max_buffer_size: 268_435_456,
        max_compute_workgroup_storage_size: 16_384,
        max_compute_invocations_per_workgroup: 256,
        max_compute_workgroup_size_x: 256,
        max_compute_workgroup_size_y: 256,
        max_compute_workgroup_size_z: 64,
        min_storage_buffer_offset_alignment: 256,
        oom_probe_16mib_passed: true,
        has_shader_f16: true,
        has_subgroups: false,
        has_timestamp_query: false,
    };

    let Ok(e0) = evaluate_epoch0(limits, &[0.0, 20.0, 40.0]) else {
        assert_eq!(0, 1);
        return;
    };
    let e1 = evaluate_epoch1(
        8,
        BANDWIDTH_PROBE_BYTES as u64,
        2_500.0,
        e0.timer.observed_granularity_us,
        &[15.0, 18.0, 35.0, 60.0, 160.0],
    );
    let e2 = evaluate_epoch2(
        16_384,
        1_200,
        2_500.0,
        e0.timer.observed_granularity_us,
        e1.effective_bandwidth_gbps,
        &[490.0, 480.0, 475.0, 240.0, 238.0],
    );
    let e3 = evaluate_epoch3(
        &[100.0, 150.0, 240.0, 420.0, 960.0],
        104.0,
        220.0,
        880.0,
        e0.timer.observed_granularity_us,
        e2.peak_fp32_gflops,
        e1.effective_bandwidth_gbps,
    );
    assert!(e3.is_tbdr && e3.tbdr_scatter_ratio > TBDR_SCATTER_RATIO_THRESHOLD);

    let golden = compute_expected_golden_words();
    let e4 = evaluate_epoch4(&golden, 2_900.0, e0.timer.observed_granularity_us);
    let profile = classify_hardware_profile(&e0, &e1, &e2, &e3, &e4);

    let sched = autotune_gemm_schedule(&profile, 1_024, 1_024, 1_024, 14);
    assert!(sched.smem_bytes <= PORTABLE_MAX_SMEM_BYTES);
    assert!(sched.estimated_regs_per_thread <= 48);
    assert!(verify_swizzle_32_banks(sched.swizzle));

    let mut jetsam = JetsamOomGuard::from_hardware_profile(&profile, 1);
    let initial_budget = jetsam.effective_budget_bytes();
    jetsam.record_driver_oom_signal();
    assert!(jetsam.effective_budget_bytes() < initial_budget);

    let (dec, _) = jetsam.evaluate_allocation(jetsam.effective_budget_bytes(), 16 * 1024 * 1024, false);
    assert_eq!(dec, JetsamDecision::RejectPreserveStability);
}