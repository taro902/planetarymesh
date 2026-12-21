use pm_scheduler::predictive_premigration::{
    CandidatePeer, DEFAULT_SHUTDOWN_THRESHOLD, DEFAULT_WARN_THRESHOLD, EwmaPressureTracker,
    NodeHealthSample, collect_evacuated_pages, evaluate_predictive_premigration,
};
use pm_scheduler::ring_attention_overlap::{
    DeviceLinkSpec, MAX_WIRE_PAYLOAD, MSG_RING_PREMIGRATION, Q824_ONE, RING_CONTEXT_128K,
    RingKvWireHeader, build_ring_schedule, compute_ring_overlap, decode_ring_kv_wire,
    encode_ring_kv_wire,
};
use pm_scheduler::tree_specdec_q824::{
    ALPHA_072_Q824, COST_005_Q824, Q824_ONE as SPEC_Q, TREE_BRANCHES_M, TREE_DEPTH_GAMMA,
    compute_tree_vs_chain_speedup, exact_marginal_conservation_q824,
};

pub fn run_scenario() -> Result<(), &'static str> {
    if RING_CONTEXT_128K != 131_072 {
        return Err("ring context != 128k");
    }
    let profiles = [
        DeviceLinkSpec::MOBILE_5G,
        DeviceLinkSpec::LAPTOP_FIBER,
        DeviceLinkSpec::DESKTOP_FIBER,
    ];
    let mut i = 0usize;
    while i < profiles.len() {
        let rep = compute_ring_overlap(profiles[i]).map_err(|_| "overlap")?;
        if !rep.full_overlap || rep.overlap_q824 != Q824_ONE {
            return Err("ring overlap < 100%");
        }
        i += 1;
    }

    let sched = build_ring_schedule(5, 32).map_err(|_| "ring sched")?;
    if sched.len() != 32 {
        return Err("ring schedule len != 32");
    }

    let sp = compute_tree_vs_chain_speedup(
        ALPHA_072_Q824,
        COST_005_Q824,
        TREE_BRANCHES_M,
        TREE_DEPTH_GAMMA,
    )
    .map_err(|_| "speedup")?;
    if sp.speedup_tree_x100 != 454 || sp.speedup_tree_q824 <= sp.speedup_chain_q824 {
        return Err("tree speedup target 4.54x failed");
    }

    let target = [
        SPEC_Q / 4,
        SPEC_Q / 8,
        SPEC_Q / 8,
        SPEC_Q / 8,
        SPEC_Q / 8,
        SPEC_Q / 8,
        SPEC_Q / 16,
        SPEC_Q / 16,
    ];
    let q0 = [
        SPEC_Q / 2,
        SPEC_Q / 8,
        SPEC_Q / 16,
        SPEC_Q / 16,
        SPEC_Q / 16,
        SPEC_Q / 16,
        SPEC_Q / 16,
        SPEC_Q / 16,
    ];
    let q1 = [
        SPEC_Q / 16,
        SPEC_Q / 2,
        SPEC_Q / 8,
        SPEC_Q / 16,
        SPEC_Q / 16,
        SPEC_Q / 16,
        SPEC_Q / 16,
        SPEC_Q / 16,
    ];
    let q2 = [
        SPEC_Q / 16,
        SPEC_Q / 16,
        SPEC_Q / 2,
        SPEC_Q / 8,
        SPEC_Q / 16,
        SPEC_Q / 16,
        SPEC_Q / 16,
        SPEC_Q / 16,
    ];
    let marg = exact_marginal_conservation_q824(&target, &[&q0, &q1, &q2]).map_err(|_| "marg")?;
    if marg.as_slice() != target.as_slice() {
        return Err("residual sampling violated distribution conservation");
    }

    let mut tracker =
        EwmaPressureTracker::new(4, DEFAULT_WARN_THRESHOLD, DEFAULT_SHUTDOWN_THRESHOLD)
            .map_err(|_| "tracker")?;
    let samples = [
        (450u32, 300u32, 200u32, 0u64),
        (740, 700, 620, 1_000),
        (820, 780, 720, 2_000),
        (870, 830, 770, 3_000),
        (900, 860, 810, 4_000),
        (920, 890, 840, 5_000),
    ];
    let mut s = 0usize;
    while s < samples.len() {
        let (th, bt, rt, ts) = samples[s];
        let _ = tracker.update(NodeHealthSample {
            thermal_permille: th,
            battery_drain_permille: bt,
            rtt_jitter_permille: rt,
            timestamp_ms: ts,
        });
        s += 1;
    }
    let peers = [
        CandidatePeer {
            node_id: 6,
            ewma_pressure: 220,
            free_kv_blocks: 256,
            uplink_bps: 100_000_000,
            rtt_ms: 15,
        },
        CandidatePeer {
            node_id: 8,
            ewma_pressure: 790,
            free_kv_blocks: 256,
            uplink_bps: 200_000_000,
            rtt_ms: 10,
        },
    ];
    let plan = match evaluate_predictive_premigration(&tracker, 1, 2_000_000, 16, 65_536, &peers)
        .map_err(|_| "premig eval")?
    {
        Some(p) => p,
        None => return Err("premigration did not trigger"),
    };
    if plan.dst_node != 6 || plan.t_migrate_ms >= plan.t_warn_ms {
        return Err("premigration violated t_migrate < t_warn");
    }
    let moved = collect_evacuated_pages(&[0, 1, 2, 3], &plan);
    if moved.len() != 4 {
        return Err("evacuated pages lost");
    }

    let hdr = RingKvWireHeader {
        msg_type: MSG_RING_PREMIGRATION,
        src_node: 4,
        dst_node: 6,
        ring_step: 2,
        seq_id: 1,
        logical_page: 0,
        phys_block: 11,
        chunk_idx: 0,
        total_chunks: 1,
        payload_len: 64,
    };
    let mut wire = [0u8; MAX_WIRE_PAYLOAD];
    let n = encode_ring_kv_wire(&hdr, &[0x5Cu8; 64], &mut wire).map_err(|_| "wire enc")?;
    let (dh, _) = decode_ring_kv_wire(&wire[..n]).map_err(|_| "wire dec")?;
    if dh != hdr {
        return Err("ring wire roundtrip mismatch");
    }
    Ok(())
}

#[test]
fn fmea_p8_ring_attention_mid_prefix_churn() -> Result<(), &'static str> {
    run_scenario()
}