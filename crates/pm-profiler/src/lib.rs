#![no_std]

pub mod epoch0_adapter_limits;
pub mod epoch1_adaptive_iter_bandwidth;
pub mod epoch2_roofline_cu_subgroup;
pub mod epoch3_bank_tbdr_detector;
pub mod epoch4_golden_determinism_gate;
pub mod polyhedral_autotuner;
pub mod tier_classifier;
pub mod uber_kernel_selector;

pub use epoch0_adapter_limits::{
    ASYNC_RFP_FINE_TOTAL_US, ASYNC_RFP_FINE_WINDOWS, ASYNC_RFP_WINDOW_US, AdapterLimitsInput,
    EPOCH0_BUDGET_US, Epoch0Error, Epoch0Report, MIN_PORTABLE_SMEM_BYTES,
    MIN_PORTABLE_STORAGE_BUFFER_BYTES, MIN_PORTABLE_WG_INVOCATIONS, OOM_PROBE_SLAB_BYTES,
    TIMER_MIN_GRANULARITY_US, TIMER_RFP_GRANULARITY_US, TimerPrecisionProfile, evaluate_epoch0,
    measure_timer_granularity_us, midpoint_elapsed_us, relative_timer_error,
};
pub use epoch1_adaptive_iter_bandwidth::{
    BANDWIDTH_PROBE_BYTES, CACHE_PROBE_WORKING_SETS_BYTES, CacheHierarchyEstimate,
    EPOCH1_BANDWIDTH_WINDOW_US, EPOCH1_BUDGET_US, EPOCH1_CACHE_STEP_COUNT,
    EPOCH1_CACHE_STEP_WINDOW_US, Epoch1Report, adapt_iteration_count,
    compute_effective_bandwidth_gbps, detect_cache_knees, evaluate_epoch1,
};
pub use epoch2_roofline_cu_subgroup::{
    EPOCH2_BUDGET_US, EPOCH2_FMA_WINDOW_US, EPOCH2_SUBGROUP_STEP_US, EPOCH2_SUBGROUP_STEPS,
    Epoch2Report, FMA_FLOPS_PER_ITER_PER_THREAD, SUBGROUP_CANDIDATE_STRIDES,
    compute_peak_gflops, compute_ridge_point, detect_subgroup_width, estimate_compute_units,
    evaluate_epoch2,
};
pub use epoch3_bank_tbdr_detector::{
    BANK_PROBE_STRIDES, EPOCH3_BANK_STEP_US, EPOCH3_BANK_STEPS, EPOCH3_BUDGET_US,
    EPOCH3_TBDR_PROBE_US, EPOCH3_TBDR_PROBES, Epoch3Report, GpuArchitectureClass,
    TBDR_SCATTER_RATIO_THRESHOLD, evaluate_epoch3,
};
pub use epoch4_golden_determinism_gate::{
    DeterminismGrade, EPOCH4_BUDGET_US, EPOCH4_GOLDEN_WINDOW_US, EPOCH4_TBASE_WINDOW_US,
    Epoch4Report, GOLDEN_OUTPUT_WORDS, GOLDEN_VECTOR_COUNT, GoldenVerificationResult,
    compute_expected_golden_words, evaluate_epoch4, generate_golden_inputs, verify_golden_words,
};
pub use polyhedral_autotuner::{
    AutotunedTileSchedule, PORTABLE_MAX_INVOCATIONS, PORTABLE_MAX_SMEM_BYTES, XorSwizzleParams,
    autotune_gemm_schedule, compute_xor_swizzle, verify_swizzle_32_banks,
};
pub use tier_classifier::{
    ComputeTier, HardwareProfileSummary, TOTAL_BOOT_BUDGET_US, apply_async_rfp_fine_pass,
    classify_hardware_profile,
};
pub use uber_kernel_selector::{
    DeterminismRequirement, KernelDispatchPlan, OUTLIER_OZAKI_SWITCH_RATIO, SelectionError,
    UberKernelId, WorkloadDescriptor, WorkloadKind, select_uber_kernel_plan,
};

const _: () = {
    assert!(
        EPOCH0_BUDGET_US
            + EPOCH1_BUDGET_US
            + EPOCH2_BUDGET_US
            + EPOCH3_BUDGET_US
            + EPOCH4_BUDGET_US
            == TOTAL_BOOT_BUDGET_US
    );
    assert!(TOTAL_BOOT_BUDGET_US == 20_000);
    assert!(EPOCH1_BANDWIDTH_WINDOW_US + EPOCH1_CACHE_STEP_COUNT * EPOCH1_CACHE_STEP_WINDOW_US == EPOCH1_BUDGET_US);
    assert!(EPOCH2_FMA_WINDOW_US + EPOCH2_SUBGROUP_STEPS * EPOCH2_SUBGROUP_STEP_US == EPOCH2_BUDGET_US);
    assert!(EPOCH3_BANK_STEPS * EPOCH3_BANK_STEP_US + EPOCH3_TBDR_PROBES * EPOCH3_TBDR_PROBE_US == EPOCH3_BUDGET_US);
    assert!(EPOCH4_GOLDEN_WINDOW_US + EPOCH4_TBASE_WINDOW_US == EPOCH4_BUDGET_US);
    assert!(ASYNC_RFP_FINE_WINDOWS * (ASYNC_RFP_WINDOW_US as u32) == ASYNC_RFP_FINE_TOTAL_US);
    assert!(ASYNC_RFP_FINE_TOTAL_US == 80_000);
};