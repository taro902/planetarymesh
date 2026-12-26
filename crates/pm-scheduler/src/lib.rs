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

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisaggQueueError {
    InvalidCapacity,
    InvalidCreditCost,
    DuplicatePeer,
    UnknownPeer,
    PeerQuarantined,
    DuplicateTaskId,
    TaskNotFound,
    PrefillQueueFull,
    DecodeQueueFull,
    InsufficientGlobalCredits,
    InsufficientPeerCredits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisaggPhase {
    Prefill,
    Decode,
    DrainedDeadLetter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisaggTask {
    pub task_id: u64,
    pub phase: DisaggPhase,
    pub assigned_peer: u32,
    pub credit_cost: u32,
    pub reroute_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeerCreditState {
    pub peer_id: u32,
    pub max_credits: u32,
    pub inflight_credits: u32,
    pub quarantined: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisaggQuarantineReport {
    pub peer_id: u32,
    pub already_quarantined: bool,
    pub rerouted_tasks: usize,
    pub drained_tasks: usize,
    pub credits_reclaimed: u32,
}

#[derive(Debug, Clone)]
pub struct CreditBoundedDisaggQueue {
    total_credits: u32,
    available_credits: u32,
    inflight_credits: u32,
    max_prefill_len: usize,
    max_decode_len: usize,
    peers: BTreeMap<u32, PeerCreditState>,
    prefill_queue: Vec<DisaggTask>,
    decode_queue: Vec<DisaggTask>,
    dead_letter_drain: Vec<DisaggTask>,
}

impl CreditBoundedDisaggQueue {
    pub fn new(
        total_credits: u32,
        max_prefill_len: usize,
        max_decode_len: usize,
    ) -> Result<Self, DisaggQueueError> {
        if total_credits == 0 || max_prefill_len == 0 || max_decode_len == 0 {
            return Err(DisaggQueueError::InvalidCapacity);
        }
        Ok(Self {
            total_credits,
            available_credits: total_credits,
            inflight_credits: 0,
            max_prefill_len,
            max_decode_len,
            peers: BTreeMap::new(),
            prefill_queue: Vec::new(),
            decode_queue: Vec::new(),
            dead_letter_drain: Vec::new(),
        })
    }

    pub fn total_credits(&self) -> u32 {
        self.total_credits
    }

    pub fn available_credits(&self) -> u32 {
        self.available_credits
    }

    pub fn inflight_credits(&self) -> u32 {
        self.inflight_credits
    }

    pub fn prefill_len(&self) -> usize {
        self.prefill_queue.len()
    }

    pub fn decode_len(&self) -> usize {
        self.decode_queue.len()
    }

    pub fn dead_letter_len(&self) -> usize {
        self.dead_letter_drain.len()
    }

    pub fn dead_letter_tasks(&self) -> &[DisaggTask] {
        &self.dead_letter_drain
    }

    pub fn drain_dead_letter(&mut self) -> Vec<DisaggTask> {
        core::mem::take(&mut self.dead_letter_drain)
    }

    pub fn is_peer_quarantined(&self, peer_id: u32) -> Option<bool> {
        self.peers.get(&peer_id).map(|p| p.quarantined)
    }

    pub fn peer_inflight_credits(&self, peer_id: u32) -> Option<u32> {
        self.peers.get(&peer_id).map(|p| p.inflight_credits)
    }

    pub fn task_assigned_peer(&self, task_id: u64) -> Option<u32> {
        self.prefill_queue
            .iter()
            .chain(self.decode_queue.iter())
            .find(|t| t.task_id == task_id)
            .map(|t| t.assigned_peer)
    }

    pub fn register_peer(&mut self, peer_id: u32, max_credits: u32) -> Result<(), DisaggQueueError> {
        if max_credits == 0 {
            return Err(DisaggQueueError::InvalidCapacity);
        }
        if self.peers.contains_key(&peer_id) {
            return Err(DisaggQueueError::DuplicatePeer);
        }
        self.peers.insert(
            peer_id,
            PeerCreditState {
                peer_id,
                max_credits,
                inflight_credits: 0,
                quarantined: false,
            },
        );
        Ok(())
    }

    fn has_task_id(&self, task_id: u64) -> bool {
        self.prefill_queue.iter().any(|t| t.task_id == task_id)
            || self.decode_queue.iter().any(|t| t.task_id == task_id)
    }

    pub fn enqueue_prefill(
        &mut self,
        task_id: u64,
        peer_id: u32,
        credit_cost: u32,
    ) -> Result<(), DisaggQueueError> {
        if credit_cost == 0 {
            return Err(DisaggQueueError::InvalidCreditCost);
        }
        if self.has_task_id(task_id) {
            return Err(DisaggQueueError::DuplicateTaskId);
        }
        if self.prefill_queue.len() >= self.max_prefill_len {
            return Err(DisaggQueueError::PrefillQueueFull);
        }
        if self.available_credits < credit_cost {
            return Err(DisaggQueueError::InsufficientGlobalCredits);
        }
        let peer = self
            .peers
            .get_mut(&peer_id)
            .ok_or(DisaggQueueError::UnknownPeer)?;
        if peer.quarantined {
            return Err(DisaggQueueError::PeerQuarantined);
        }
        let next_peer_inflight = peer
            .inflight_credits
            .checked_add(credit_cost)
            .ok_or(DisaggQueueError::InsufficientPeerCredits)?;
        if next_peer_inflight > peer.max_credits {
            return Err(DisaggQueueError::InsufficientPeerCredits);
        }
        peer.inflight_credits = next_peer_inflight;
        self.available_credits -= credit_cost;
        self.inflight_credits += credit_cost;
        self.prefill_queue.push(DisaggTask {
            task_id,
            phase: DisaggPhase::Prefill,
            assigned_peer: peer_id,
            credit_cost,
            reroute_count: 0,
        });
        Ok(())
    }

    pub fn handoff_prefill_to_decode(
        &mut self,
        task_id: u64,
        decode_peer_id: u32,
    ) -> Result<(), DisaggQueueError> {
        if self.decode_queue.len() >= self.max_decode_len {
            return Err(DisaggQueueError::DecodeQueueFull);
        }
        let pos = self
            .prefill_queue
            .iter()
            .position(|t| t.task_id == task_id)
            .ok_or(DisaggQueueError::TaskNotFound)?;
        let cost = self.prefill_queue[pos].credit_cost;
        let old_peer_id = self.prefill_queue[pos].assigned_peer;
        let target = self
            .peers
            .get(&decode_peer_id)
            .ok_or(DisaggQueueError::UnknownPeer)?;
        if target.quarantined {
            return Err(DisaggQueueError::PeerQuarantined);
        }
        if decode_peer_id != old_peer_id {
            let next_target_inflight = target
                .inflight_credits
                .checked_add(cost)
                .ok_or(DisaggQueueError::InsufficientPeerCredits)?;
            if next_target_inflight > target.max_credits {
                return Err(DisaggQueueError::InsufficientPeerCredits);
            }
            if let Some(old_peer) = self.peers.get_mut(&old_peer_id) {
                old_peer.inflight_credits -= cost;
            }
            if let Some(new_peer) = self.peers.get_mut(&decode_peer_id) {
                new_peer.inflight_credits = next_target_inflight;
            }
        }
        let mut task = self.prefill_queue.remove(pos);
        task.phase = DisaggPhase::Decode;
        task.assigned_peer = decode_peer_id;
        self.decode_queue.push(task);
        Ok(())
    }

    pub fn complete_decode(&mut self, task_id: u64) -> Result<DisaggTask, DisaggQueueError> {
        let pos = self
            .decode_queue
            .iter()
            .position(|t| t.task_id == task_id)
            .ok_or(DisaggQueueError::TaskNotFound)?;
        let task = self.decode_queue.remove(pos);
        if let Some(peer) = self.peers.get_mut(&task.assigned_peer) {
            peer.inflight_credits = peer.inflight_credits.saturating_sub(task.credit_cost);
        }
        self.inflight_credits -= task.credit_cost;
        self.available_credits += task.credit_cost;
        Ok(task)
    }

    fn select_healthy_peer(&self, credit_cost: u32) -> Option<u32> {
        let mut best: Option<(u32, u32)> = None;
        for peer in self.peers.values() {
            if !peer.quarantined {
                let candidate_inflight = peer.inflight_credits.checked_add(credit_cost);
                if let Some(next_inf) = candidate_inflight
                    && next_inf <= peer.max_credits
                {
                    let key = (peer.inflight_credits, peer.peer_id);
                    match best {
                        None => best = Some(key),
                        Some(cur) if key < cur => best = Some(key),
                        Some(_) => {}
                    }
                }
            }
        }
        best.map(|(_, id)| id)
    }

    fn relocate_queue_for_quarantine(
        &mut self,
        is_prefill: bool,
        quarantined_peer_id: u32,
    ) -> (usize, usize, u32) {
        let queue_len = if is_prefill {
            self.prefill_queue.len()
        } else {
            self.decode_queue.len()
        };
        let mut kept = Vec::with_capacity(queue_len);
        let existing = if is_prefill {
            core::mem::take(&mut self.prefill_queue)
        } else {
            core::mem::take(&mut self.decode_queue)
        };
        let mut rerouted = 0usize;
        let mut drained = 0usize;
        let mut reclaimed = 0u32;

        for mut task in existing {
            if task.assigned_peer == quarantined_peer_id {
                if let Some(old_peer) = self.peers.get_mut(&quarantined_peer_id) {
                    old_peer.inflight_credits =
                        old_peer.inflight_credits.saturating_sub(task.credit_cost);
                }
                self.inflight_credits -= task.credit_cost;
                self.available_credits += task.credit_cost;
                reclaimed += task.credit_cost;

                if let Some(next_peer_id) = self.select_healthy_peer(task.credit_cost)
                    && self.available_credits >= task.credit_cost
                    && let Some(next_peer) = self.peers.get_mut(&next_peer_id)
                {
                    next_peer.inflight_credits += task.credit_cost;
                    self.available_credits -= task.credit_cost;
                    self.inflight_credits += task.credit_cost;
                    task.assigned_peer = next_peer_id;
                    task.reroute_count = task.reroute_count.saturating_add(1);
                    kept.push(task);
                    rerouted += 1;
                } else {
                    task.phase = DisaggPhase::DrainedDeadLetter;
                    self.dead_letter_drain.push(task);
                    drained += 1;
                }
            } else {
                kept.push(task);
            }
        }

        if is_prefill {
            self.prefill_queue = kept;
        } else {
            self.decode_queue = kept;
        }
        (rerouted, drained, reclaimed)
    }

    pub fn quarantine_peer(
        &mut self,
        peer_id: u32,
    ) -> Result<DisaggQuarantineReport, DisaggQueueError> {
        let peer = self
            .peers
            .get_mut(&peer_id)
            .ok_or(DisaggQueueError::UnknownPeer)?;
        if peer.quarantined {
            return Ok(DisaggQuarantineReport {
                peer_id,
                already_quarantined: true,
                rerouted_tasks: 0,
                drained_tasks: 0,
                credits_reclaimed: 0,
            });
        }
        peer.quarantined = true;
        let (r1, d1, c1) = self.relocate_queue_for_quarantine(true, peer_id);
        let (r2, d2, c2) = self.relocate_queue_for_quarantine(false, peer_id);
        Ok(DisaggQuarantineReport {
            peer_id,
            already_quarantined: false,
            rerouted_tasks: r1 + r2,
            drained_tasks: d1 + d2,
            credits_reclaimed: c1 + c2,
        })
    }

    pub fn check_invariants(&self) -> bool {
        if self.available_credits.checked_add(self.inflight_credits) != Some(self.total_credits) {
            return false;
        }
        if self.prefill_queue.len() > self.max_prefill_len
            || self.decode_queue.len() > self.max_decode_len
        {
            return false;
        }
        let mut peer_sum = 0u32;
        for peer in self.peers.values() {
            if peer.quarantined && peer.inflight_credits != 0 {
                return false;
            }
            if peer.inflight_credits > peer.max_credits {
                return false;
            }
            let Some(next_sum) = peer_sum.checked_add(peer.inflight_credits) else {
                return false;
            };
            peer_sum = next_sum;
        }
        if peer_sum != self.inflight_credits {
            return false;
        }
        let mut task_sum = 0u32;
        for task in self.prefill_queue.iter().chain(self.decode_queue.iter()) {
            let Some(peer) = self.peers.get(&task.assigned_peer) else {
                return false;
            };
            if peer.quarantined {
                return false;
            }
            let Some(next_sum) = task_sum.checked_add(task.credit_cost) else {
                return false;
            };
            task_sum = next_sum;
        }
        task_sum == self.inflight_credits
    }
}

#[cfg(test)]
mod disagg_queue_tests {
    use super::*;

    #[test]
    fn disagg_normal_prefill_decode_handoff_and_complete() -> Result<(), DisaggQueueError> {
        let mut q = CreditBoundedDisaggQueue::new(100, 8, 8)?;
        q.register_peer(1, 50)?;
        q.register_peer(2, 50)?;
        q.enqueue_prefill(10, 1, 20)?;
        assert_eq!(q.available_credits(), 80);
        assert_eq!(q.inflight_credits(), 20);
        assert!(q.check_invariants());

        q.handoff_prefill_to_decode(10, 2)?;
        assert_eq!(q.prefill_len(), 0);
        assert_eq!(q.decode_len(), 1);
        assert_eq!(q.peer_inflight_credits(1), Some(0));
        assert_eq!(q.peer_inflight_credits(2), Some(20));
        assert!(q.check_invariants());

        let done = q.complete_decode(10)?;
        assert_eq!(done.phase, DisaggPhase::Decode);
        assert_eq!(q.available_credits(), 100);
        assert_eq!(q.inflight_credits(), 0);
        assert!(q.check_invariants());
        Ok(())
    }

    #[test]
    fn disagg_credit_bound_and_queue_limit_rejection() -> Result<(), DisaggQueueError> {
        let mut q = CreditBoundedDisaggQueue::new(30, 2, 2)?;
        q.register_peer(1, 20)?;
        assert_eq!(
            q.enqueue_prefill(1, 1, 25),
            Err(DisaggQueueError::InsufficientPeerCredits)
        );
        assert_eq!(
            q.enqueue_prefill(1, 1, 35),
            Err(DisaggQueueError::InsufficientGlobalCredits)
        );
        q.enqueue_prefill(1, 1, 10)?;
        q.enqueue_prefill(2, 1, 10)?;
        assert_eq!(
            q.enqueue_prefill(3, 1, 1),
            Err(DisaggQueueError::PrefillQueueFull)
        );
        assert!(q.check_invariants());
        Ok(())
    }

    #[test]
    fn disagg_mid_batch_quarantine_reroutes_to_healthy_peer() -> Result<(), DisaggQueueError> {
        let mut q = CreditBoundedDisaggQueue::new(100, 8, 8)?;
        q.register_peer(1, 60)?;
        q.register_peer(2, 60)?;
        q.enqueue_prefill(1, 1, 20)?;
        q.enqueue_prefill(2, 1, 15)?;
        q.handoff_prefill_to_decode(2, 1)?;
        q.enqueue_prefill(3, 2, 10)?;

        let report = q.quarantine_peer(1)?;
        assert!(!report.already_quarantined);
        assert_eq!(report.rerouted_tasks, 2);
        assert_eq!(report.drained_tasks, 0);
        assert_eq!(report.credits_reclaimed, 35);
        assert_eq!(q.peer_inflight_credits(1), Some(0));
        assert_eq!(q.peer_inflight_credits(2), Some(45));
        assert_eq!(q.task_assigned_peer(1), Some(2));
        assert_eq!(q.task_assigned_peer(2), Some(2));
        assert_eq!(q.available_credits(), 55);
        assert_eq!(q.inflight_credits(), 45);
        assert!(q.check_invariants());
        assert_eq!(
            q.enqueue_prefill(4, 1, 5),
            Err(DisaggQueueError::PeerQuarantined)
        );
        Ok(())
    }

    #[test]
    fn disagg_all_peers_quarantined_graceful_drain() -> Result<(), DisaggQueueError> {
        let mut q = CreditBoundedDisaggQueue::new(60, 4, 4)?;
        q.register_peer(1, 40)?;
        q.register_peer(2, 40)?;
        q.enqueue_prefill(101, 1, 15)?;
        q.enqueue_prefill(102, 2, 25)?;
        q.handoff_prefill_to_decode(102, 2)?;

        let r1 = q.quarantine_peer(1)?;
        assert_eq!(r1.rerouted_tasks, 1);
        assert_eq!(r1.drained_tasks, 0);
        assert!(q.check_invariants());

        let r2 = q.quarantine_peer(2)?;
        assert_eq!(r2.rerouted_tasks, 0);
        assert_eq!(r2.drained_tasks, 2);
        assert_eq!(r2.credits_reclaimed, 40);
        assert_eq!(q.prefill_len(), 0);
        assert_eq!(q.decode_len(), 0);
        assert_eq!(q.dead_letter_len(), 2);
        assert_eq!(q.available_credits(), 60);
        assert_eq!(q.inflight_credits(), 0);
        assert!(q.check_invariants());

        let drained = q.drain_dead_letter();
        assert_eq!(drained.len(), 2);
        assert_eq!(q.dead_letter_len(), 0);
        Ok(())
    }

    #[test]
    fn disagg_duplicate_quarantine_idempotent() -> Result<(), DisaggQueueError> {
        let mut q = CreditBoundedDisaggQueue::new(50, 4, 4)?;
        q.register_peer(7, 30)?;
        q.enqueue_prefill(9, 7, 10)?;
        let first = q.quarantine_peer(7)?;
        assert!(!first.already_quarantined);
        assert_eq!(first.drained_tasks, 1);
        assert_eq!(first.credits_reclaimed, 10);

        let second = q.quarantine_peer(7)?;
        assert!(second.already_quarantined);
        assert_eq!(second.rerouted_tasks, 0);
        assert_eq!(second.drained_tasks, 0);
        assert_eq!(second.credits_reclaimed, 0);
        assert!(q.check_invariants());
        Ok(())
    }

    #[test]
    fn disagg_credit_conservation_across_mixed_ops() -> Result<(), DisaggQueueError> {
        let mut q = CreditBoundedDisaggQueue::new(64, 8, 8)?;
        q.register_peer(1, 32)?;
        q.register_peer(2, 40)?;
        q.register_peer(3, 12)?;
        q.enqueue_prefill(1, 1, 16)?;
        q.enqueue_prefill(2, 1, 12)?;
        q.enqueue_prefill(3, 2, 20)?;
        q.handoff_prefill_to_decode(1, 2)?;
        assert_eq!(q.available_credits() + q.inflight_credits(), q.total_credits());
        assert!(q.check_invariants());

        let rep = q.quarantine_peer(2)?;
        assert_eq!(rep.credits_reclaimed, 36);
        assert_eq!(rep.rerouted_tasks, 1);
        assert_eq!(rep.drained_tasks, 1);
        assert_eq!(q.available_credits() + q.inflight_credits(), q.total_credits());
        assert!(q.check_invariants());
        assert_eq!(q.dead_letter_len(), 1);
        Ok(())
    }
}
