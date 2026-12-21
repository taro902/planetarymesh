use pm_opfs_dag::lrc_8_4_2_opfs::{
    LRC_LOCALITY, LRC_N, lrc_encode_8_4_2, lrc_local_repair_single, lrc_reconstruct_all_data,
};
use pm_tlsf_vram::rematerialization_dp_planner::{
    LayerCostProfile, plan_optimal_rematerialization,
};

#[test]
fn fmea_p6_safari_itp_triple_erasure_and_ios_4gib_vram_oom_guard() {
    let mut blocks = [vec![0u8; 128], vec![0u8; 128], vec![0u8; 128], vec![0u8; 128]];
    for k in 0..4 {
        for i in 0..128 {
            blocks[k][i] = ((k * 37 + i * 13 + 7) & 0xFF) as u8;
        }
    }
    let Some(encoded) = lrc_encode_8_4_2(&[&blocks[0], &blocks[1], &blocks[2], &blocks[3]]) else {
        assert!(core::hint::black_box(false));
        return;
    };

    let mut avail_single: [Option<&[u8]>; LRC_N] = [None; LRC_N];
    for i in 0..LRC_N {
        if i != 1 {
            avail_single[i] = Some(encoded[i].as_slice());
        }
    }
    let Some((repaired, reads)) = lrc_local_repair_single(1, &avail_single) else {
        assert!(core::hint::black_box(false));
        return;
    };
    assert_eq!(reads, LRC_LOCALITY);
    assert_eq!(repaired, encoded[1]);

    let avail_triple: [Option<&[u8]>; LRC_N] = [
        None,
        None,
        Some(encoded[2].as_slice()),
        Some(encoded[3].as_slice()),
        None,
        Some(encoded[5].as_slice()),
        Some(encoded[6].as_slice()),
        Some(encoded[7].as_slice()),
    ];
    let Some(rec) = lrc_reconstruct_all_data(&avail_triple) else {
        assert!(core::hint::black_box(false));
        return;
    };
    assert_eq!(rec[0], blocks[0]);
    assert_eq!(rec[1], blocks[1]);
    assert_eq!(rec[2], blocks[2]);
    assert_eq!(rec[3], blocks[3]);

    let mut layers = Vec::new();
    for i in 0..32 {
        layers.push(LayerCostProfile {
            activation_slabs: 2,
            recompute_cost_us: 1000 + (i * 40),
            staging_offload_us: 1400,
        });
    }
    let ios_total_vram = 4 * 1024 * 1024 * 1024u64;
    let weights_bytes = 3200 * 1024 * 1024u64;
    let Some(plan) = plan_optimal_rematerialization(&layers, ios_total_vram, weights_bytes) else {
        assert!(core::hint::black_box(false));
        return;
    };
    assert!(plan.vram_slabs_used <= plan.vram_slab_ceiling);
    assert_eq!(plan.policies.len(), 32);
}