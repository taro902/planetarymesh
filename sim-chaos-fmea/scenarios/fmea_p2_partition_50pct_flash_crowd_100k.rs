use pm_overlay_p2p::{BASE_POW_BITS, MAX_POW_BITS};
use sim_chaos_fmea::{
    AdversarialNetworkEmulator, FaultInjectionConfig, InjectedPacketOutcome, NetworkPacket,
    PLANETARY_SCALE_NODES, Planetary100kTopologyHarness,
};

#[test]
fn fmea_p2_50pct_partition_and_100k_flash_crowd_dampening() {
    let harness = Planetary100kTopologyHarness::generate(PLANETARY_SCALE_NODES, 0);
    let summary = harness.run_flash_crowd_and_partition_summary(500);
    assert_eq!(summary.total_nodes, 100_000);
    assert_eq!(summary.partition_a_nodes, 50_000);
    assert_eq!(summary.partition_b_nodes, 50_000);
    assert!(summary.peak_pow_bits_under_flash_crowd > BASE_POW_BITS);
    assert!(summary.peak_pow_bits_under_flash_crowd <= MAX_POW_BITS);

    let mut emu = AdversarialNetworkEmulator::new(
        FaultInjectionConfig {
            partition_50pct_active: true,
            ..FaultInjectionConfig::CLEAN
        },
        42,
    );

    let mut cross_pkt = NetworkPacket {
        src_node: 2,
        dst_node: 3,
        seq_id: 1,
        bytes: vec![0xAA; 512],
    };
    assert_eq!(emu.transmit(&mut cross_pkt), InjectedPacketOutcome::DroppedPartition);

    let mut intra_pkt = NetworkPacket {
        src_node: 2,
        dst_node: 4,
        seq_id: 2,
        bytes: vec![0xBB; 512],
    };
    assert!(matches!(
        emu.transmit(&mut intra_pkt),
        InjectedPacketOutcome::DeliveredClean { .. }
    ));
}