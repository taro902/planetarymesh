#![no_std]

extern crate alloc;

pub mod chandy_lamport_cut_coordinator;
pub mod fiduccia_mattheyses_refiner;
pub mod hedged_speculation_guard;
pub mod hmm_two_state_throttle_filter;
pub mod multilevel_graph_coarsener;
pub mod nesterov_outer_staleness_damper;
pub mod nig_bayesian_survival;
pub mod pipeline_cut_dp_solver;
pub mod sandbox_lifecycle_fsm;
pub mod streaming_fednova_diloco;
pub mod swarm_kv4bit_inference_router;
pub mod thermal_pi_duty_governor;
pub mod work_stealing_scientific_dag;
pub mod speculative_radix_swarm;
pub mod zero_bubble_pipeline_zb;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_fednova_normalization_weights.rs"]
mod kani_fednova_normalization_weights;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_tit_for_tat_accounting.rs"]
mod kani_tit_for_tat_accounting;

pub use chandy_lamport_cut_coordinator::{
    CHANDY_MAX_WORKERS, ChandyCutError, ChandyCutState, ChandyLamportCutCoordinator,
    GlobalCutSummary,
};
pub use fiduccia_mattheyses_refiner::{
    FM_MAX_VERTICES, FmEdge, FmPartitionResult, FmRefinerError, refine_bipartition_fm,
};
pub use hedged_speculation_guard::{
    HedgeDecision, HedgeGuardConfig, HedgedSpeculationGuard, MAX_HEDGE_OVERHEAD_BPS,
};
pub use hmm_two_state_throttle_filter::{
    HMM_ENTER_THROTTLE_PROB, HMM_EXIT_THROTTLE_PROB, HmmThrottleOutput, HmmTwoStateThrottleFilter,
    ThermalHiddenState,
};
pub use multilevel_graph_coarsener::{
    COARSEN_MAX_NODES, CoarseGraph, CoarsenError, GraphEdge, coarsen_heavy_edge_matching,
};
pub use nesterov_outer_staleness_damper::{
    DILOCO_OUTER_LR, DILOCO_OUTER_MOMENTUM, MAX_ALLOWED_STALENESS, NesterovOuterStalenessDamper,
    StalenessError, staleness_damping_factor,
};
pub use nig_bayesian_survival::{NigBayesianSurvival, NigPosteriorEstimate};
pub use pipeline_cut_dp_solver::{
    PIPELINE_MAX_LAYERS, PIPELINE_MAX_STAGES, PipelineCutError, PipelineCutPlan,
    PipelineLayerSpec, PipelineStageSpec, solve_pipeline_cut_dp,
};
pub use sandbox_lifecycle_fsm::{
    SandboxEvent, SandboxLifecycleFsm, SandboxState, SandboxTransitionOutcome,
};
pub use streaming_fednova_diloco::{
    DILOCO_OUTER_ROUNDS_PER_REP_EPOCH, FEDNOVA_MAX_WORKERS, FEDNOVA_WEIGHT_SCALE, FedNovaError,
    FedNovaExactWeight, FedNovaWorkerReport, OUTER_ROUND_DURATION_SECS, StreamingFedNovaRound,
    compute_fednova_exact_weights, effective_local_steps,
};
pub use swarm_kv4bit_inference_router::{
    KV_ROUTER_MAX_NODES, KvInferenceNode, KvRouteDecision, KvRouteRequest, KvRouterError,
    SwarmKv4BitInferenceRouter,
};
pub use thermal_pi_duty_governor::{
    DUTY_MAX_Q12, DUTY_MIN_Q12, ThermalGovernorOutput, ThermalPiDutyGovernor,
};
pub use work_stealing_scientific_dag::{
    DAG_MAX_TASKS, DAG_MAX_WORKERS, DagError, DagTaskSpec, DagTaskState, WorkStealingScientificDag,
};

const _: () = {
    assert!(DILOCO_OUTER_ROUNDS_PER_REP_EPOCH == 5);
    assert!(OUTER_ROUND_DURATION_SECS == 60);
    assert!(DILOCO_OUTER_ROUNDS_PER_REP_EPOCH * OUTER_ROUND_DURATION_SECS == 300);
    assert!(DUTY_MIN_Q12 < DUTY_MAX_Q12);
    assert!(DUTY_MAX_Q12 == 4_096);
};
pub mod ring_attention_overlap;
pub mod tree_specdec_q824;
pub mod predictive_premigration;
pub mod tit_for_tat_accounting;
