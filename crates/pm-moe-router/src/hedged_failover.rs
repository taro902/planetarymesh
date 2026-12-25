use alloc::vec::Vec;

use crate::vivaldi_locality::ReplicaCascade;
use crate::{MoeError, SparseMoeTelemetry, MAX_HEDGE_RATIO_DEN};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SlotStatus {
    Idle,
    PrimaryInFlight,
    HedgedDualInFlight,
    BackupFailover,
    Completed,
    Failed,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ResponseOutcome {
    CommittedPrimary,
    CommittedHedge,
    CommittedBackup,
    DuplicateIgnored,
    ByzantineSlashedFailover { slashed_peer: u32, next_peer: Option<u32> },
    ByzantineSlashedFailed { slashed_peer: u32 },
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DispatchCommand {
    pub slot_handle: usize,
    pub token_idx: u16,
    pub expert_id: u8,
    pub target_peer: u32,
    pub dispatch_nonce: u64,
    pub is_hedge: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HedgeBudgetController {
    pub total_dispatches: u64,
    pub hedged_dispatches: u64,
    pub burst_allowance: u64,
}

impl HedgeBudgetController {
    pub const fn new(burst_allowance: u64) -> Self {
        Self {
            total_dispatches: 0,
            hedged_dispatches: 0,
            burst_allowance,
        }
    }

    pub const fn record_primary(&mut self) {
        self.total_dispatches = self.total_dispatches.saturating_add(1);
    }

    pub const fn can_fire_hedge(&self) -> bool {
        let next_h = self.hedged_dispatches.saturating_add(1);
        let lhs = next_h.saturating_mul(MAX_HEDGE_RATIO_DEN);
        let rhs = self.total_dispatches.saturating_add(self.burst_allowance);
        lhs <= rhs
    }

    pub fn try_consume_hedge(&mut self) -> Result<(), MoeError> {
        if !self.can_fire_hedge() {
            return Err(MoeError::HedgeBudgetExhausted);
        }
        self.hedged_dispatches = self.hedged_dispatches.saturating_add(1);
        self.total_dispatches = self.total_dispatches.saturating_add(1);
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HedgedSlot {
    pub token_idx: u16,
    pub expert_id: u8,
    pub cascade: ReplicaCascade,
    pub dispatch_nonce: u64,
    pub status: SlotStatus,
    pub t_dispatch_us: u64,
    pub hedge_deadline_us: u64,
    pub hard_timeout_us: u64,
    pub primary_active: bool,
    pub hedge_active: bool,
    pub backup_active: bool,
    pub committed_digest: [u8; 32],
    pub commit_count: u8,
}

pub const fn compute_hedge_deadline_us(
    t_dispatch_us: u64,
    p95_rtt_us: u64,
    compute_est_us: u64,
) -> u64 {
    t_dispatch_us
        .saturating_add(p95_rtt_us)
        .saturating_add(compute_est_us)
}

#[derive(Clone, Debug)]
pub struct HedgedDispatchTable {
    slots: Vec<HedgedSlot>,
    next_nonce: u64,
    budget: HedgeBudgetController,
    telemetry: SparseMoeTelemetry,
}

impl HedgedDispatchTable {
    pub const fn new(burst_allowance: u64) -> Self {
        Self {
            slots: Vec::new(),
            next_nonce: 1,
            budget: HedgeBudgetController::new(burst_allowance),
            telemetry: SparseMoeTelemetry::new(),
        }
    }

    pub const fn budget(&self) -> HedgeBudgetController {
        self.budget
    }

    pub const fn telemetry(&self) -> SparseMoeTelemetry {
        self.telemetry
    }

    pub fn slot(&self, handle: usize) -> Option<&HedgedSlot> {
        self.slots.get(handle)
    }

    pub fn dispatch_primary(
        &mut self,
        token_idx: u16,
        cascade: ReplicaCascade,
        now_us: u64,
        p95_rtt_us: u64,
        compute_est_us: u64,
        hard_timeout_delta_us: u64,
    ) -> DispatchCommand {
        let nonce = self.next_nonce;
        self.next_nonce = self.next_nonce.wrapping_add(1);
        let hedge_deadline = compute_hedge_deadline_us(now_us, p95_rtt_us, compute_est_us);
        let handle = self.slots.len();
        self.slots.push(HedgedSlot {
            token_idx,
            expert_id: cascade.expert_id,
            cascade,
            dispatch_nonce: nonce,
            status: SlotStatus::PrimaryInFlight,
            t_dispatch_us: now_us,
            hedge_deadline_us: hedge_deadline,
            hard_timeout_us: now_us.saturating_add(hard_timeout_delta_us),
            primary_active: true,
            hedge_active: false,
            backup_active: false,
            committed_digest: [0u8; 32],
            commit_count: 0,
        });
        self.budget.record_primary();
        self.telemetry.tokens_dispatched = self.telemetry.tokens_dispatched.saturating_add(1);
        DispatchCommand {
            slot_handle: handle,
            token_idx,
            expert_id: cascade.expert_id,
            target_peer: cascade.primary_peer,
            dispatch_nonce: nonce,
            is_hedge: false,
        }
    }

    pub fn poll_hedges_and_timeouts(&mut self, now_us: u64) -> Vec<DispatchCommand> {
        let mut cmds = Vec::new();
        for (handle, slot) in self.slots.iter_mut().enumerate() {
            match slot.status {
                SlotStatus::PrimaryInFlight
                    if now_us >= slot.hedge_deadline_us =>
                {
                    if let Some(hedge_peer) = slot.cascade.hedge_peer
                        && self.budget.try_consume_hedge().is_ok()
                    {
                        slot.status = SlotStatus::HedgedDualInFlight;
                        slot.hedge_active = true;
                        self.telemetry.hedged_requests_fired =
                            self.telemetry.hedged_requests_fired.saturating_add(1);
                        cmds.push(DispatchCommand {
                            slot_handle: handle,
                            token_idx: slot.token_idx,
                            expert_id: slot.expert_id,
                            target_peer: hedge_peer,
                            dispatch_nonce: slot.dispatch_nonce,
                            is_hedge: true,
                        });
                    }
                }
                SlotStatus::PrimaryInFlight | SlotStatus::HedgedDualInFlight
                    if now_us >= slot.hard_timeout_us =>
                {
                    if let Some(backup_peer) = slot.cascade.backup_peer {
                        slot.status = SlotStatus::BackupFailover;
                        slot.backup_active = true;
                        self.budget.record_primary();
                        self.telemetry.failover_recoveries =
                            self.telemetry.failover_recoveries.saturating_add(1);
                        cmds.push(DispatchCommand {
                            slot_handle: handle,
                            token_idx: slot.token_idx,
                            expert_id: slot.expert_id,
                            target_peer: backup_peer,
                            dispatch_nonce: slot.dispatch_nonce,
                            is_hedge: false,
                        });
                    } else {
                        slot.status = SlotStatus::Failed;
                    }
                }
                _ => {}
            }
        }
        cmds
    }

    pub fn notify_peer_churn(&mut self, churned_peer: u32) -> Vec<DispatchCommand> {
        let mut cmds = Vec::new();
        for (handle, slot) in self.slots.iter_mut().enumerate() {
            if slot.status == SlotStatus::Completed || slot.status == SlotStatus::Failed {
                continue;
            }
            if slot.primary_active && slot.cascade.primary_peer == churned_peer {
                slot.primary_active = false;
                if !slot.hedge_active
                    && let Some(hp) = slot.cascade.hedge_peer
                {
                    slot.hedge_active = true;
                    slot.status = SlotStatus::HedgedDualInFlight;
                    self.budget.record_primary();
                    self.telemetry.failover_recoveries =
                        self.telemetry.failover_recoveries.saturating_add(1);
                    cmds.push(DispatchCommand {
                        slot_handle: handle,
                        token_idx: slot.token_idx,
                        expert_id: slot.expert_id,
                        target_peer: hp,
                        dispatch_nonce: slot.dispatch_nonce,
                        is_hedge: true,
                    });
                    continue;
                }
            }
            if slot.hedge_active && slot.cascade.hedge_peer == Some(churned_peer) {
                slot.hedge_active = false;
            }
            if slot.backup_active && slot.cascade.backup_peer == Some(churned_peer) {
                slot.backup_active = false;
            }
            if !slot.primary_active && !slot.hedge_active && !slot.backup_active {
                if let Some(bp) = slot.cascade.backup_peer {
                    if bp != churned_peer && slot.status != SlotStatus::BackupFailover {
                        slot.backup_active = true;
                        slot.status = SlotStatus::BackupFailover;
                        self.budget.record_primary();
                        self.telemetry.failover_recoveries =
                            self.telemetry.failover_recoveries.saturating_add(1);
                        cmds.push(DispatchCommand {
                            slot_handle: handle,
                            token_idx: slot.token_idx,
                            expert_id: slot.expert_id,
                            target_peer: bp,
                            dispatch_nonce: slot.dispatch_nonce,
                            is_hedge: false,
                        });
                    } else {
                        slot.status = SlotStatus::Failed;
                    }
                } else {
                    slot.status = SlotStatus::Failed;
                }
            }
        }
        cmds
    }

    pub fn accept_verified_response(
        &mut self,
        slot_handle: usize,
        sender_peer: u32,
        dispatch_nonce: u64,
        verified_ok: bool,
        output_digest: [u8; 32],
    ) -> Result<ResponseOutcome, MoeError> {
        let slot = self
            .slots
            .get_mut(slot_handle)
            .ok_or(MoeError::UnknownDispatchSlot)?;
        if slot.dispatch_nonce != dispatch_nonce {
            return Err(MoeError::NonceMismatch);
        }
        if slot.status == SlotStatus::Completed || slot.status == SlotStatus::Failed {
            self.telemetry.late_duplicates_ignored =
                self.telemetry.late_duplicates_ignored.saturating_add(1);
            return Ok(ResponseOutcome::DuplicateIgnored);
        }
        let is_primary = sender_peer == slot.cascade.primary_peer;
        let is_hedge = Some(sender_peer) == slot.cascade.hedge_peer;
        let is_backup = Some(sender_peer) == slot.cascade.backup_peer;
        if !is_primary && !is_hedge && !is_backup {
            self.telemetry.late_duplicates_ignored =
                self.telemetry.late_duplicates_ignored.saturating_add(1);
            return Ok(ResponseOutcome::DuplicateIgnored);
        }

        if !verified_ok {
            self.telemetry.byzantine_slashes = self.telemetry.byzantine_slashes.saturating_add(1);
            if is_primary {
                slot.primary_active = false;
                if slot.status != SlotStatus::BackupFailover
                    && let Some(hp) = slot.cascade.hedge_peer
                {
                    if !slot.hedge_active {
                        slot.hedge_active = true;
                        slot.status = SlotStatus::HedgedDualInFlight;
                        self.telemetry.failover_recoveries =
                            self.telemetry.failover_recoveries.saturating_add(1);
                        return Ok(ResponseOutcome::ByzantineSlashedFailover {
                            slashed_peer: sender_peer,
                            next_peer: Some(hp),
                        });
                    }
                    return Ok(ResponseOutcome::ByzantineSlashedFailover {
                        slashed_peer: sender_peer,
                        next_peer: None,
                    });
                }
            }
            if is_hedge {
                slot.hedge_active = false;
            }
            if is_backup {
                slot.backup_active = false;
            }
            if !slot.primary_active && !slot.hedge_active && !slot.backup_active {
                if let Some(bp) = slot.cascade.backup_peer
                    && bp != sender_peer
                    && slot.status != SlotStatus::BackupFailover
                {
                    slot.backup_active = true;
                    slot.status = SlotStatus::BackupFailover;
                    self.telemetry.failover_recoveries =
                        self.telemetry.failover_recoveries.saturating_add(1);
                    return Ok(ResponseOutcome::ByzantineSlashedFailover {
                        slashed_peer: sender_peer,
                        next_peer: Some(bp),
                    });
                }
                slot.status = SlotStatus::Failed;
                return Ok(ResponseOutcome::ByzantineSlashedFailed {
                    slashed_peer: sender_peer,
                });
            }
            return Ok(ResponseOutcome::ByzantineSlashedFailover {
                slashed_peer: sender_peer,
                next_peer: None,
            });
        }

        slot.status = SlotStatus::Completed;
        slot.committed_digest = output_digest;
        slot.commit_count = slot.commit_count.saturating_add(1);
        slot.primary_active = false;
        slot.hedge_active = false;
        slot.backup_active = false;

        if is_primary {
            Ok(ResponseOutcome::CommittedPrimary)
        } else if is_hedge {
            Ok(ResponseOutcome::CommittedHedge)
        } else {
            Ok(ResponseOutcome::CommittedBackup)
        }
    }
}