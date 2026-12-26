use pm_scheduler::{CreditBoundedDisaggQueue, DisaggPhase, DisaggQueueError};

#[test]
fn fmea_54_disagg_queue_drain_under_peer_quarantine() -> Result<(), &'static str> {
    let total_credits = 128u32;
    let mut queue =
        CreditBoundedDisaggQueue::new(total_credits, 8, 8).map_err(|_| "queue init failed")?;
    queue.register_peer(1, 64).map_err(|_| "peer 1 failed")?;
    queue.register_peer(2, 64).map_err(|_| "peer 2 failed")?;
    queue.register_peer(3, 64).map_err(|_| "peer 3 failed")?;

    queue.enqueue_prefill(10, 1, 24).map_err(|_| "task 10 failed")?;
    queue.enqueue_prefill(11, 1, 20).map_err(|_| "task 11 failed")?;
    queue.enqueue_prefill(12, 2, 16).map_err(|_| "task 12 failed")?;
    queue
        .handoff_prefill_to_decode(11, 1)
        .map_err(|_| "handoff 11 failed")?;
    if !queue.check_invariants()
        || queue.available_credits() + queue.inflight_credits() != total_credits
    {
        return Err("credit invariant broken before quarantine");
    }

    let r1 = queue.quarantine_peer(1).map_err(|_| "quarantine peer 1 failed")?;
    if r1.rerouted_tasks != 2
        || r1.drained_tasks != 0
        || r1.credits_reclaimed != 44
        || queue.peer_inflight_credits(1) != Some(0)
        || !queue.check_invariants()
    {
        return Err("mid-batch peer quarantine reroute failed");
    }
    if queue.enqueue_prefill(99, 1, 4) != Err(DisaggQueueError::PeerQuarantined) {
        return Err("quarantined peer accepted new task");
    }

    let r1_dup = queue
        .quarantine_peer(1)
        .map_err(|_| "duplicate quarantine failed")?;
    if !r1_dup.already_quarantined || r1_dup.credits_reclaimed != 0 {
        return Err("duplicate quarantine not idempotent");
    }

    let _ = queue.quarantine_peer(2).map_err(|_| "quarantine peer 2 failed")?;
    if !queue.check_invariants() {
        return Err("invariant broken after peer 2 quarantine");
    }
    let r3 = queue.quarantine_peer(3).map_err(|_| "quarantine peer 3 failed")?;
    if r3.rerouted_tasks != 0
        || queue.prefill_len() != 0
        || queue.decode_len() != 0
        || queue.dead_letter_len() != 3
        || queue.available_credits() != total_credits
        || queue.inflight_credits() != 0
        || !queue.check_invariants()
    {
        return Err("all-peers-quarantined drain did not conserve credits");
    }

    for task in queue.dead_letter_tasks() {
        if task.phase != DisaggPhase::DrainedDeadLetter {
            return Err("dead-letter task phase mismatch");
        }
    }
    Ok(())
}
