use pm_overlay_p2p::migration_0rtt_bgp_guard::{
    PeerNetworkIdentity, filter_eclipse_resistant_peers, min_physical_fiber_rtt_us,
};

#[test]
fn fmea_p6_bgp_eclipse_and_fiber_speed_of_light_spoofing_blocked() {
    let mut candidates = Vec::new();
    for i in 0u64..40 {
        candidates.push(PeerNetworkIdentity {
            node_id: [i as u8; 32],
            subnet_prefix: if i < 10 { 0xC0A8_0100 } else { 0x1000_0000 + i },
            asn: if i < 20 { 13335 } else { 20000 + (i as u32) },
            claimed_distance_meters: 2_000_000,
            measured_rtt_us: if (20..25).contains(&i) { 5_000 } else { 25_000 },
        });
    }

    let min_rtt_2000km = min_physical_fiber_rtt_us(2_000_000);
    assert!(min_rtt_2000km >= 19_600);

    let table = filter_eclipse_resistant_peers(&candidates, 20);
    assert!(!table.is_empty());

    let asn_13335_count = table.iter().filter(|p| p.asn == 13335).count();
    assert!(asn_13335_count <= 3);

    for (idx_a, a) in table.iter().enumerate() {
        assert!(a.measured_rtt_us >= min_physical_fiber_rtt_us(a.claimed_distance_meters));
        for b in table.iter().skip(idx_a + 1) {
            assert_ne!(a.subnet_prefix, b.subnet_prefix);
        }
    }
}