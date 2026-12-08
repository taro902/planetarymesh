use crate::ccs_instance::{DagInterval, validate_4ary_dag_intervals};
use crate::dedup_merkle::{CompressedCoset3, whir_next_coset_target};
use crate::wire_pcd::{
    IPV6_MIN_MTU, MAX_PCD_CHUNKS, MAX_WIRE_FRAME, MAX_WIRE_PAYLOAD, MSG_PCD_PROOF_CHUNK,
    PCD_CHUNK_MAX_DATA, PCD_WIRE_SUBHEADER_LEN, SabCl14PcdTelemetry, WIRE_HEADER_LEN,
    WIRE_KIND_ZK_PCD, WIRE_SUBKIND_WHIR_PCD, decode_pcd_proof_chunk, pcd_chunk_count_for_len,
};
use crate::{
    Fp61, Fp61Ext2, K_ARY, MAX_PROOF_BYTES_N1024, NU_PCD, PcdError, SAB_CL14_WORD_COUNT,
    SAB_CL14_WORD_OFFSET, WHIR_R0_COSETS, WHIR_R1_COSETS, WHIR_R2_COSETS,
};

#[kani::proof]
fn kani_dedup_merkle_coset_and_3sibling_bounds() {
    let raw_c0: u16 = kani::any();
    let c0 = raw_c0 as usize;
    if c0 < WHIR_R0_COSETS {
        let step1 = whir_next_coset_target(c0, WHIR_R0_COSETS, WHIR_R1_COSETS);
        assert!(step1.is_ok());
        if let Ok((c1, s1)) = step1 {
            assert!(c1 < WHIR_R1_COSETS);
            assert!(s1 < 4);
            let step2 = whir_next_coset_target(c1, WHIR_R1_COSETS, WHIR_R2_COSETS);
            assert!(step2.is_ok());
            if let Ok((c2, s2)) = step2 {
                assert!(c2 < WHIR_R2_COSETS);
                assert!(s2 < 4);
            }
        }
    } else {
        assert_eq!(
            whir_next_coset_target(c0, WHIR_R0_COSETS, WHIR_R1_COSETS),
            Err(PcdError::InvalidCosetIndex)
        );
    }

    let coset = [
        Fp61Ext2::new(
            Fp61::from_u64_reduced(kani::any()),
            Fp61::from_u64_reduced(kani::any()),
        ),
        Fp61Ext2::new(
            Fp61::from_u64_reduced(kani::any()),
            Fp61::from_u64_reduced(kani::any()),
        ),
        Fp61Ext2::new(
            Fp61::from_u64_reduced(kani::any()),
            Fp61::from_u64_reduced(kani::any()),
        ),
        Fp61Ext2::new(
            Fp61::from_u64_reduced(kani::any()),
            Fp61::from_u64_reduced(kani::any()),
        ),
    ];
    let slot = (kani::any::<u8>() & 0x03) as usize;
    let c3_res = CompressedCoset3::from_coset4(&coset, slot);
    assert!(c3_res.is_ok());
    if let Ok(c3) = c3_res {
        let bytes = c3.to_bytes();
        assert_eq!(CompressedCoset3::from_bytes(&bytes), Ok(c3));
        assert_eq!(c3.reconstruct_coset4(slot, coset[slot]), Ok(coset));
    }
    let bad_slot = 4usize + (kani::any::<u8>() as usize);
    assert_eq!(
        CompressedCoset3::from_coset4(&coset, bad_slot),
        Err(PcdError::InvalidSlotIndex)
    );
}

#[kani::proof]
fn kani_wire_pcd_kind10_subkind04_header_bounds() {
    assert_eq!(WIRE_KIND_ZK_PCD, 10);
    assert_eq!(WIRE_SUBKIND_WHIR_PCD, 0x04);
    assert_eq!(WIRE_HEADER_LEN + MAX_WIRE_PAYLOAD, MAX_WIRE_FRAME);
    assert!(MAX_WIRE_FRAME < IPV6_MIN_MTU);

    let raw_len: u16 = kani::any();
    let total_len = raw_len as usize;
    if total_len == 0 || total_len > MAX_PROOF_BYTES_N1024 {
        assert_eq!(
            pcd_chunk_count_for_len(total_len),
            Err(PcdError::InvalidWireFrame)
        );
    } else {
        let cnt_res = pcd_chunk_count_for_len(total_len);
        assert!(cnt_res.is_ok());
        if let Ok(cnt) = cnt_res {
            assert!((1..=MAX_PCD_CHUNKS).contains(&cnt));
            assert!(cnt * PCD_CHUNK_MAX_DATA >= total_len);
            assert!((cnt - 1) * PCD_CHUNK_MAX_DATA < total_len);
        }
    }

    let small_len: usize = 1 + ((kani::any::<u8>() & 0x1F) as usize);
    let mut frame = [0u8; 64];
    frame[0] = WIRE_SUBKIND_WHIR_PCD;
    frame[1] = MSG_PCD_PROOF_CHUNK;
    frame[2] = 0;
    frame[3] = 1;
    let dl = (small_len as u16).to_be_bytes();
    frame[4] = dl[0];
    frame[5] = dl[1];
    frame[6] = dl[0];
    frame[7] = dl[1];
    let sid: u64 = kani::any();
    let sid_b = sid.to_be_bytes();
    let mut i = 0usize;
    while i < 8 {
        frame[8 + i] = sid_b[i];
        i += 1;
    }
    let wire_len = PCD_WIRE_SUBHEADER_LEN + small_len;
    assert!(wire_len <= MAX_WIRE_PAYLOAD);
    let dec = decode_pcd_proof_chunk(&frame[..wire_len]);
    assert!(dec.is_ok());
    if let Ok((hdr, slice)) = dec {
        assert_eq!(hdr.session_id, sid);
        assert_eq!(hdr.chunk_idx, 0);
        assert_eq!(hdr.total_chunks, 1);
        assert_eq!(slice.len(), small_len);
    }

    frame[0] = 0x05;
    assert_eq!(
        decode_pcd_proof_chunk(&frame[..wire_len]),
        Err(PcdError::InvalidWireFrame)
    );
}

#[kani::proof]
fn kani_pcd_4ary_dag_interval_and_sab_cl14() {
    let raw_d: u8 = kani::any();
    let d = (raw_d & 0x0F) as u32;
    let base_start: u64 = (kani::any::<u32>() as u64) << 4;
    let span = 1u64 << (2 * d);

    let i0 = DagInterval::new(d, base_start);
    let i1 = DagInterval::new(d, base_start + span);
    let i2 = DagInterval::new(d, base_start + 2 * span);
    let i3 = DagInterval::new(d, base_start + 3 * span);
    assert!(i0.is_ok() && i1.is_ok() && i2.is_ok() && i3.is_ok());
    if let (Ok(c0), Ok(c1), Ok(c2), Ok(c3)) = (i0, i1, i2, i3) {
        let children = [c0, c1, c2, c3];
        let parent_res = validate_4ary_dag_intervals(&children);
        assert!(parent_res.is_ok());
        if let Ok(parent) = parent_res {
            assert_eq!(parent.dag_depth, d + 1);
            assert_eq!(parent.leaf_span_start, base_start);
            assert_eq!(parent.covered_leaves, 4 * span);
            assert_eq!(parent.leaf_span_end, base_start + 4 * span);

            let telemetry = SabCl14PcdTelemetry::from_verified_fold(
                NU_PCD,
                20,
                parent,
                25_016,
                500,
                3,
                23,
            );
            let mut sab = [0i32; SAB_CL14_WORD_OFFSET + SAB_CL14_WORD_COUNT];
            assert!(telemetry.write_to_sab_cl14(&mut sab).is_ok());
            assert_eq!(SabCl14PcdTelemetry::read_from_sab_cl14(&sab), Ok(telemetry));
        }

        let mut gapped = children;
        gapped[2].leaf_span_start += 1;
        gapped[2].leaf_span_end += 1;
        assert_eq!(
            validate_4ary_dag_intervals(&gapped),
            Err(PcdError::InvalidDagInterval)
        );
    }

    assert_eq!(K_ARY, 4);
}
