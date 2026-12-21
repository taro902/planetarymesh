use pm_fec_transport::coupled_multipath_olia::{CoupledOliaController, MSS_PAYLOAD_BYTES};
use pm_fec_transport::rlnc_systematic_banded::{
    RLNC_PAYLOAD_BYTES, RLNC_WINDOW, SystematicBandedDecoder, encode_banded_repair_packet,
    encode_systematic_packet,
};
use pm_overlay_p2p::migration_0rtt_bgp_guard::{Migration0RttToken, MigrationReplayGuard};

#[test]
fn fmea_p6_mobile_wifi_5g_0rtt_handoff_resists_replay_bufferbloat_and_loss() {
    let key = [0x77u8; 32];
    let sid = [0x33u8; 32];
    let cell_endpoint = [0x55u8; 32];
    let tok = Migration0RttToken::issue(&key, sid, 9, 1, cell_endpoint);
    let mut guard = MigrationReplayGuard::new(sid, 9);
    assert!(guard.verify_and_consume(&key, &tok));
    assert!(!guard.verify_and_consume(&key, &tok));

    let mut olia = CoupledOliaController::new_dual_path(35_000, 35_000);
    for _ in 0..24 {
        olia.on_ack(0, MSS_PAYLOAD_BYTES, 90_000, 140_000);
        olia.on_ack(1, MSS_PAYLOAD_BYTES, 18_000, 36_000);
    }
    assert_eq!(olia.select_best_path_for_packet(), Some(1));

    let mut src = Vec::with_capacity(RLNC_WINDOW);
    for i in 0..RLNC_WINDOW {
        let mut p = vec![0u8; RLNC_PAYLOAD_BYTES];
        for b in 0..RLNC_PAYLOAD_BYTES {
            p[b] = ((i * 23 + b * 11) & 0xFF) as u8;
        }
        src.push(p);
    }
    let lost = [1usize, 7, 15, 29];
    let Some(mut dec) = SystematicBandedDecoder::new(RLNC_PAYLOAD_BYTES) else {
        assert!(core::hint::black_box(false));
        return;
    };
    for i in 0..RLNC_WINDOW {
        if !lost.contains(&i) {
            let Some(sp) = encode_systematic_packet(i, &src[i]) else {
                assert!(core::hint::black_box(false));
                return;
            };
            assert!(dec.ingest_packet(sp));
        }
    }
    for r in 0..10 {
        let Some(rp) = encode_banded_repair_packet(&src, r) else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert!(dec.ingest_packet(rp));
    }
    assert_eq!(dec.try_decode(), Some(src));
}