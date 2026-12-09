use crate::lrc_8_4_2_opfs::{
    LRC_LOCALITY, LRC_N, OPFS_LEAF_BYTES, gf256_inv, gf256_mul, lrc_encode_8_4_2,
    lrc_local_repair_single, lrc_reconstruct_all_data,
};

#[kani::proof]
fn proof_opfs_leaf_dual_alignment_preserved() {
    assert_eq!(OPFS_LEAF_BYTES, 70 * 4096);
    assert_eq!(OPFS_LEAF_BYTES, 256 * 1120);
}

#[kani::proof]
fn proof_gf256_inverse_identity_nonzero() {
    let x: u8 = kani::any();
    if !(x != 0) { return; }
    assert_eq!(gf256_mul(x, gf256_inv(x)), 1);
}

#[kani::proof]
#[kani::unwind(10)]
fn proof_lrc_local_repair_reads_exactly_2_chunks_for_any_local_slot() {
    let b0: u8 = kani::any();
    let b1: u8 = kani::any();
    let b2: u8 = kani::any();
    let b3: u8 = kani::any();
    let missing: usize = kani::any();
    if !(missing < 6) { return; }
    let d0 = [b0];
    let d1 = [b1];
    let d2 = [b2];
    let d3 = [b3];
    if let Some(encoded) = lrc_encode_8_4_2(&[&d0, &d1, &d2, &d3]) {
        let mut avail: [Option<&[u8]>; LRC_N] = [None; LRC_N];
        let mut i = 0usize;
        while i < LRC_N {
            if i != missing {
                avail[i] = Some(encoded[i].as_slice());
            }
            i += 1;
        }
        if let Some((rep, reads)) = lrc_local_repair_single(missing, &avail) {
            assert_eq!(reads, LRC_LOCALITY);
            assert_eq!(rep[0], encoded[missing][0]);
        } else {
            assert!(core::hint::black_box(false));
        }
    } else {
        assert!(core::hint::black_box(false));
    }
}

#[kani::proof]
#[kani::unwind(16)]
fn proof_lrc_recovers_full_destroyed_local_group_0() {
    let b0: u8 = kani::any();
    let b1: u8 = kani::any();
    let b2: u8 = kani::any();
    let b3: u8 = kani::any();
    let d0 = [b0];
    let d1 = [b1];
    let d2 = [b2];
    let d3 = [b3];
    if let Some(encoded) = lrc_encode_8_4_2(&[&d0, &d1, &d2, &d3]) {
        let avail: [Option<&[u8]>; LRC_N] = [
            None,
            None,
            Some(encoded[2].as_slice()),
            Some(encoded[3].as_slice()),
            None,
            Some(encoded[5].as_slice()),
            Some(encoded[6].as_slice()),
            Some(encoded[7].as_slice()),
        ];
        if let Some(rec) = lrc_reconstruct_all_data(&avail) {
            assert_eq!(rec[0][0], b0);
            assert_eq!(rec[1][0], b1);
            assert_eq!(rec[2][0], b2);
            assert_eq!(rec[3][0], b3);
        } else {
            assert!(core::hint::black_box(false));
        }
    } else {
        assert!(core::hint::black_box(false));
    }
}