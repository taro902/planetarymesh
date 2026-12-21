use pm_abi::{RLNC_CIPHERTEXT_BYTES, RLNC_COEFFS_BYTES, RLNC_HM_MAC_BYTES};
use pm_fec_transport::{
    HM_MAC_KEY_LEN, RecodePacketView, RlncInsertOutcome, RlncMacError, RlncSlidingWindow32,
    compute_hm_mac_128, derive_recoding_weights, recode_rlnc_packets, verify_hm_mac_128,
};
use sim_chaos_fmea::{
    AdversarialNetworkEmulator, FaultInjectionConfig, InjectedPacketOutcome, NetworkPacket,
};

#[test]
fn fmea_p2_rlnc_catches_polluted_relay_and_ignores_replayed_duplicate() {
    let key = [0x61u8; HM_MAC_KEY_LEN];
    let obj = 0xDEAD_BEEF_1234_5678u64;
    let generation = 12u16;

    let mut c0 = [0u8; RLNC_COEFFS_BYTES];
    let mut c1 = [0u8; RLNC_COEFFS_BYTES];
    c0[0] = 1;
    c1[1] = 1;
    let ct0 = [0x12u8; RLNC_CIPHERTEXT_BYTES];
    let ct1 = [0x34u8; RLNC_CIPHERTEXT_BYTES];
    let t0 = compute_hm_mac_128(&key, obj, generation, &c0, &ct0);
    let t1 = compute_hm_mac_128(&key, obj, generation, &c1, &ct1);

    let views = [
        RecodePacketView { coeffs: &c0, hm_mac: &t0, ciphertext: &ct0 },
        RecodePacketView { coeffs: &c1, hm_mac: &t1, ciphertext: &ct1 },
    ];
    let mut weights = [0u8; 2];
    derive_recoding_weights(777, generation, &mut weights);

    let mut rc = [0u8; RLNC_COEFFS_BYTES];
    let mut rt = [0u8; RLNC_HM_MAC_BYTES];
    let mut rct = [0u8; RLNC_CIPHERTEXT_BYTES];
    assert_eq!(recode_rlnc_packets(&views, &weights, &mut rc, &mut rt, &mut rct), Ok(()));
    assert_eq!(verify_hm_mac_128(&key, obj, generation, &rc, &rt, &rct), Ok(()));

    let mut emu = AdversarialNetworkEmulator::new(
        FaultInjectionConfig {
            pollute_relay_payload: true,
            ..FaultInjectionConfig::CLEAN
        },
        99,
    );
    let mut pkt = NetworkPacket {
        src_node: 1,
        dst_node: 2,
        seq_id: 1,
        bytes: rct.to_vec(),
    };
    assert!(matches!(
        emu.transmit(&mut pkt),
        InjectedPacketOutcome::DeliveredPolluted { .. }
    ));
    let mut polluted_ct = [0u8; RLNC_CIPHERTEXT_BYTES];
    polluted_ct.copy_from_slice(&pkt.bytes);
    assert_eq!(
        verify_hm_mac_128(&key, obj, generation, &rc, &rt, &polluted_ct),
        Err(RlncMacError::TagVerificationFailed)
    );

    let mut win = RlncSlidingWindow32::<RLNC_CIPHERTEXT_BYTES>::new(0);
    assert!(matches!(
        win.insert_coded_packet(&c0, &ct0),
        Ok(RlncInsertOutcome::Innovative { rank: 1, .. })
    ));
    assert!(matches!(
        win.insert_coded_packet(&c0, &ct0),
        Ok(RlncInsertOutcome::LinearlyDependent { rank: 1 })
    ));
}