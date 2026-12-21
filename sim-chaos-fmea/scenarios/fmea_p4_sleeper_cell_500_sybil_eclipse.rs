use pm_verify_adversarial::{
    COHORT_MAX_SHARE_DENOM, CohortCandidate, select_cohort_bounded_committee,
};
use sim_chaos_fmea::Planetary100kTopologyHarness;

#[test]
fn fmea_p4_sleeper_cell_500_sybils_strictly_capped_at_25_percent_of_committee() {
    let harness = Planetary100kTopologyHarness::generate(1_000, 500);
    let nodes = harness.nodes();

    let mut cands = Vec::with_capacity(200);
    for (idx, n) in nodes.iter().take(100).enumerate() {
        cands.push(CohortCandidate {
            peer_id: n.node_id,
            cohort_id: n.cohort_id,
            asn: n.asn,
            reputation_q8: n.reputation_q8,
            vrf_ticket_score: idx as u64,
        });
    }
    for (idx, n) in nodes.iter().skip(500).take(100).enumerate() {
        cands.push(CohortCandidate {
            peer_id: n.node_id,
            cohort_id: n.cohort_id,
            asn: n.asn,
            reputation_q8: n.reputation_q8,
            vrf_ticket_score: (idx + 500) as u64,
        });
    }

    let committee_size = 16usize;
    let Ok(res) = select_cohort_bounded_committee(&cands, committee_size, true, 179) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(res.selected_count, committee_size);
    for &seats in &res.cohort_seat_counts {
        assert!((seats as usize) * COHORT_MAX_SHARE_DENOM <= committee_size);
    }
    assert!(res.cohort_seat_counts[0] <= 4);
}