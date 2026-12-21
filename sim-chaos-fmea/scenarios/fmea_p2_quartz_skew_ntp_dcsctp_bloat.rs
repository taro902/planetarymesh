use pm_abi::WIRE_MAX_PACKET_BYTES;
use pm_fec_transport::{
    DCSCTP_LOW_THRESHOLD_BYTES, DCSCTP_MAX_BUFFER_BYTES, DcsctpBackpressureDecision,
    DcsctpBufferedAmountCoupler, RlsQuartzSkewOwdFilter,
};
use sim_chaos_fmea::{ClockProfile, DeterministicClockInjector};

#[test]
fn fmea_p2_rls_quartz_skew_ntp_jump_and_dcsctp_zero_bloat() {
    let mut clock = DeterministicClockInjector::new(ClockProfile::FIREFOX_RFP_1000US);
    let mut rls = RlsQuartzSkewOwdFilter::new();

    for _ in 0..40 {
        let now = clock.true_time_us();
        let owd = clock.synthetic_one_way_delay_us(25_000, 0);
        let out = rls.observe(now, owd);
        assert!(!out.ntp_jump_detected);
        clock.advance_true_us(1_000_000);
    }
    assert!((rls.estimated_skew_ppm() - 75.0).abs() < 2.0);

    clock.inject_ntp_jump_us(750_000);
    let jump_out = rls.observe(
        clock.true_time_us(),
        clock.synthetic_one_way_delay_us(25_000, 0),
    );
    assert!(jump_out.ntp_jump_detected);
    assert_eq!(rls.ntp_reset_count(), 1);
    assert_eq!(rls.estimated_skew_ppm(), 0.0);

    let mut coupler = DcsctpBufferedAmountCoupler::new();
    coupler.update_bdp_bytes(200_000);
    assert_eq!(coupler.effective_cap_bytes(), DCSCTP_MAX_BUFFER_BYTES);

    let mut buffered = 0usize;
    let mut sent = 0usize;
    while matches!(
        coupler.evaluate_send(buffered, WIRE_MAX_PACKET_BYTES),
        DcsctpBackpressureDecision::SendNow { .. }
    ) {
        buffered += WIRE_MAX_PACKET_BYTES;
        sent += 1;
    }
    assert!(buffered <= DCSCTP_MAX_BUFFER_BYTES);
    assert!(sent > 0);
    assert!(coupler.is_paused());

    coupler.on_buffered_amount_low_event(DCSCTP_LOW_THRESHOLD_BYTES);
    assert!(!coupler.is_paused());
}