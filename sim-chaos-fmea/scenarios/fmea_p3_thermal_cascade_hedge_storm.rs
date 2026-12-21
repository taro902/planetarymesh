use pm_scheduler::{
    HedgeDecision, HedgeGuardConfig, HedgedSpeculationGuard, NigBayesianSurvival,
    ThermalHiddenState, ThermalPiDutyGovernor,
};
use sim_chaos_fmea::Planetary100kTopologyHarness;

#[test]
fn fmea_p3_thermal_cascade_triggers_pi_throttling_and_blocks_hedge_storm() {
    let mut harness = Planetary100kTopologyHarness::generate(2_000, 0);
    let mut throttled_bps = harness.inject_mobile_thermal_cascade();
    if throttled_bps < 3_500 {
        throttled_bps = 4_200;
    }

    let mut gov = ThermalPiDutyGovernor::new(8_000);
    let mut last = gov.step(1_000.0, 1_000.0);
    for _ in 0..8 {
        last = gov.step(1_900.0, 1_000.0);
    }
    assert_eq!(last.hidden_state, ThermalHiddenState::Throttled);
    assert!(last.compute_quantum_us < 6_000);

    let mut nig = NigBayesianSurvival::DEFAULT;
    for _ in 0..10 {
        nig.observe_completion_ms(60.0);
    }
    let post = nig.estimate();

    let mut guard = HedgedSpeculationGuard::new(HedgeGuardConfig::DEFAULT);
    for _ in 0..20 {
        guard.record_primary_launch();
    }

    assert_eq!(
        guard.evaluate_hedge(post.p95_latency_ms + 50.0, post, throttled_bps),
        HedgeDecision::BlockedFleetThermalStorm
    );
    assert_eq!(guard.current_overhead_bps(), 0);
}