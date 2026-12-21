use pm_moe_router::hedged_failover::{HedgedDispatchTable, ResponseOutcome, SlotStatus};
use pm_moe_router::sinkhorn_ot::{
    check_top2_capacity_feasible, route_batch_top2_sinkhorn, uniform_feasible_caps, SinkhornConfig,
};
use pm_moe_router::vivaldi_locality::{
    ExpertReplicaDirectory, ExpertReplicaNode, VivaldiCoordQ824,
};
use pm_moe_router::{
    MoeError, NUM_EXPERTS, Q824_ONE, Q824_SHIFT, REP_TRUST_THRESHOLD_Q824, TOP_K,
};

pub fn run_scenario() -> Result<(), MoeError> {
    let batch_size = 64usize;
    let caps = uniform_feasible_caps(batch_size, 1, 1);
    if !check_top2_capacity_feasible(batch_size, &caps) {
        return Err(MoeError::InsufficientCapacity);
    }

    let mut logits = vec![0i64; batch_size * NUM_EXPERTS];
    for b in 0..batch_size {
        for e in 0..NUM_EXPERTS {
            let base = ((((b * 73 + e * 41) % 19) as i64) - 9) << (Q824_SHIFT - 3);
            let hot = if e < 2 { 8i64 << Q824_SHIFT } else { 0 };
            logits[b * NUM_EXPERTS + e] = base + hot;
        }
    }

    let rtt_costs = [12i64 << Q824_SHIFT; NUM_EXPERTS];
    let queue_costs = [0i64; NUM_EXPERTS];
    let plan = route_batch_top2_sinkhorn(
        &logits,
        batch_size,
        &rtt_costs,
        &queue_costs,
        &caps,
        &SinkhornConfig::default_balanced(),
    )?;

    if plan.dropped_slots != 0 {
        return Err(MoeError::InsufficientCapacity);
    }
    let mut sum_load = 0u32;
    for e in 0..NUM_EXPERTS {
        if plan.expert_loads[e] > caps[e] {
            return Err(MoeError::InsufficientCapacity);
        }
        sum_load += plan.expert_loads[e];
    }
    if sum_load as usize != batch_size * TOP_K {
        return Err(MoeError::InsufficientCapacity);
    }
    for a in &plan.assignments {
        if a.assigned_count != 2
            || a.expert_0 == a.expert_1
            || a.weight_0_q824 + a.weight_1_q824 != Q824_ONE
        {
            return Err(MoeError::InvalidWeightSum);
        }
    }

    let mut src = VivaldiCoordQ824::new(0, 0, 0, Q824_ONE);
    let far = VivaldiCoordQ824::new(40 << Q824_SHIFT, 30 << Q824_SHIFT, 0, Q824_ONE);
    if src.apply_rtt_sample_guarded(&far, 8 << Q824_SHIFT, 6000) != Err(MoeError::RttSpoofRejected)
    {
        return Err(MoeError::RttSpoofRejected);
    }

    let mut dir = ExpertReplicaDirectory::new();
    dir.upsert_peer(ExpertReplicaNode {
        peer_id: 101,
        asn_id: 1001,
        expert_bitmap: u64::MAX,
        coord: VivaldiCoordQ824::new(4 << Q824_SHIFT, 0, 0, Q824_ONE),
        reputation_q824: REP_TRUST_THRESHOLD_Q824 + 1000,
        queue_depth: 1,
        max_queue_cap: 32,
        slashed: false,
        online: true,
    });
    dir.upsert_peer(ExpertReplicaNode {
        peer_id: 102,
        asn_id: 2002,
        expert_bitmap: u64::MAX,
        coord: VivaldiCoordQ824::new(9 << Q824_SHIFT, 0, 0, Q824_ONE),
        reputation_q824: REP_TRUST_THRESHOLD_Q824 + 1000,
        queue_depth: 1,
        max_queue_cap: 32,
        slashed: false,
        online: true,
    });
    dir.upsert_peer(ExpertReplicaNode {
        peer_id: 103,
        asn_id: 3003,
        expert_bitmap: u64::MAX,
        coord: VivaldiCoordQ824::new(14 << Q824_SHIFT, 0, 0, Q824_ONE),
        reputation_q824: REP_TRUST_THRESHOLD_Q824 + 1000,
        queue_depth: 1,
        max_queue_cap: 32,
        slashed: false,
        online: true,
    });
    dir.upsert_peer(ExpertReplicaNode {
        peer_id: 999,
        asn_id: 9999,
        expert_bitmap: u64::MAX,
        coord: VivaldiCoordQ824::new(1 << Q824_SHIFT, 0, 0, Q824_ONE),
        reputation_q824: REP_TRUST_THRESHOLD_Q824 - 1,
        queue_depth: 0,
        max_queue_cap: 32,
        slashed: false,
        online: true,
    });

    let cascade = dir.select_asn_disjoint_cascade(&src, 0, Q824_ONE)?;
    if cascade.primary_peer != 101
        || cascade.hedge_peer != Some(102)
        || cascade.backup_peer != Some(103)
    {
        return Err(MoeError::NoHealthyReplica);
    }

    let mut table = HedgedDispatchTable::new(10);
    let cmd = table.dispatch_primary(0, cascade, 1000, 10_000, 5_000, 50_000);
    let hedges = table.poll_hedges_and_timeouts(20_000);
    if hedges.len() != 1 || hedges[0].target_peer != 102 {
        return Err(MoeError::HedgeBudgetExhausted);
    }

    let byz = table.accept_verified_response(0, 101, cmd.dispatch_nonce, false, [0xEE; 32])?;
    if byz
        != (ResponseOutcome::ByzantineSlashedFailover {
            slashed_peer: 101,
            next_peer: None,
        })
    {
        return Err(MoeError::PeerAlreadySlashed);
    }
    dir.slash_peer_byzantine(101);

    let win = table.accept_verified_response(0, 102, cmd.dispatch_nonce, true, [0xAA; 32])?;
    if win != ResponseOutcome::CommittedHedge {
        return Err(MoeError::UnknownDispatchSlot);
    }
    let dup = table.accept_verified_response(0, 103, cmd.dispatch_nonce, true, [0xBB; 32])?;
    if dup != ResponseOutcome::DuplicateIgnored {
        return Err(MoeError::NonceMismatch);
    }
    let slot = table.slot(0).ok_or(MoeError::UnknownDispatchSlot)?;
    if slot.status != SlotStatus::Completed || slot.commit_count != 1 {
        return Err(MoeError::UnknownDispatchSlot);
    }
    Ok(())
}

#[test]
fn fmea_p7_moe_hotspot_churn_byzantine() -> Result<(), MoeError> {
    run_scenario()
}