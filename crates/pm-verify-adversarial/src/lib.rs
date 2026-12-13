#![no_std]

pub mod bilinear_freivalds_f61;
pub mod defcon_2pct_circuit_breaker;
pub mod fiat_shamir_transcript;
pub mod fisher_yates_vrf_canary_mixer;
pub mod higham_rademacher_bounded;
pub mod hypergeometric_audit_planner;
pub mod lazy_bisection_fsm;
pub mod macro_tile_bisector;
pub mod micro_op_wasm_trace_vm;
pub mod one_step_merkle_adjudicator;
pub mod orthogonal_activation_mask;
pub mod reputation_cliff_slasher;
pub mod subnet_asn_fiber_rtt_guard;
pub mod sybil_dual_cpu_gpu_gate;
pub mod temporal_cohort_25pct_selector;
pub mod trimmed_mean_multikrum_gate;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_cohort_25pct_bound.rs"]
mod kani_cohort_25pct_bound;

pub use bilinear_freivalds_f61::{
    FREIVALDS_INDEPENDENT_ROUNDS, FREIVALDS_MAX_BATCH_LAYERS, FreivaldsChallengeTuple,
    FreivaldsError, FreivaldsLayerTriple, FreivaldsResult, derive_independent_challenges,
    verify_batched_bilinear_freivalds, verify_single_bilinear_freivalds,
};
pub use defcon_2pct_circuit_breaker::{
    DEFCON_CIRCUIT_TRIP_BPS, DEFCON_ELEVATED_BPS, DEFCON_GUARDED_BPS, DefconAction,
    DefconCircuitBreaker, DefconLevel,
};
pub use fiat_shamir_transcript::{FiatShamirTranscript, TRANSCRIPT_DIGEST_BYTES};
pub use fisher_yates_vrf_canary_mixer::{
    CANARY_MAX_BATCH_SLOTS, CanaryMixError, CanaryMixPlan, SlotRole, mix_canaries_with_vrf,
};
pub use higham_rademacher_bounded::{
    HIGHAM_C_SAFE, HIGHAM_UNIT_ROUNDOFF_BF16, HIGHAM_UNIT_ROUNDOFF_FP16,
    HIGHAM_UNIT_ROUNDOFF_FP32, HighamCheckResult, HighamError, verify_rademacher_higham_residual,
};
pub use hypergeometric_audit_planner::{
    HypergeometricError, HypergeometricPlan, hypergeometric_miss_probability,
    plan_hypergeometric_audits,
};
pub use lazy_bisection_fsm::{
    BISECTION_MAX_ROUNDS, BisectionError, BisectionEvent, BisectionOutcome, BisectionState,
    LazyBisectionFsm,
};
pub use macro_tile_bisector::{
    MacroTileCoord, MacroTileError, MacroTileGrid, locate_divergent_macro_tile,
};
pub use micro_op_wasm_trace_vm::{
    TRACE_MAGIC, TRACE_MAX_INSTRUCTIONS, TRACE_REG_COUNT, TraceInstruction, TraceOpcode,
    TraceVmError, TraceVmState, execute_single_micro_op, hash_vm_state,
};
pub use one_step_merkle_adjudicator::{
    AdjudicationClaim, AdjudicationError, AdjudicationVerdict, adjudicate_one_step,
};
pub use orthogonal_activation_mask::{
    MaskError, apply_signed_hadamard_mask, apply_signed_hadamard_unmask,
};
pub use reputation_cliff_slasher::{
    REPUTATION_ALPHA, REPUTATION_ELIGIBLE_THRESHOLD, REPUTATION_EPOCHS_TO_ELIGIBLE,
    REPUTATION_INITIAL, REPUTATION_MINUTES_PER_EPOCH, REPUTATION_TOTAL_MINUTES_TO_ELIGIBLE,
    PeerReputation, ReputationError, ReputationStatus,
};
pub use subnet_asn_fiber_rtt_guard::{
    EARTH_RADIUS_KM, FIBER_EFFECTIVE_SPEED_KM_PER_MS, FiberRttCheck, GeoGuardError,
    SubnetDiversityLedger, check_fiber_rtt_physical_bound, great_circle_distance_km,
};
pub use sybil_dual_cpu_gpu_gate::{
    DualSybilAttestation, SybilGateConfig, SybilGateError, SybilGateVerdict,
    verify_dual_cpu_gpu_admission,
};
pub use temporal_cohort_25pct_selector::{
    COHORT_BUCKET_COUNT, COHORT_MAX_SHARE_DENOM, COMMITTEE_MAX_SIZE, CohortCandidate,
    CohortSelectionError, CohortSelectionResult, max_seats_per_cohort,
    select_cohort_bounded_committee,
};
pub use trimmed_mean_multikrum_gate::{
    AGG_MAX_DIM, AGG_MAX_WORKERS, AggregationError, MultiKrumResult, aggregate_trimmed_mean,
    select_multikrum_and_average,
};

const _: () = {
    assert!(FREIVALDS_INDEPENDENT_ROUNDS == 2);
    assert!(FREIVALDS_MAX_BATCH_LAYERS == 1_024);
    assert!(DEFCON_CIRCUIT_TRIP_BPS == 200);
    assert!(REPUTATION_EPOCHS_TO_ELIGIBLE == 77);
    assert!(REPUTATION_MINUTES_PER_EPOCH == 5);
    assert!(REPUTATION_TOTAL_MINUTES_TO_ELIGIBLE == 385);
    assert!(COHORT_BUCKET_COUNT == 32);
    assert!(COHORT_MAX_SHARE_DENOM == 4);
    assert!(BISECTION_MAX_ROUNDS == 6);
};