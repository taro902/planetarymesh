use crate::ggm_punctured_prf::{GgmPuncturedKey, ggm_first_diff_level, ggm_path_bit};
use crate::spdz_nparty_mac::{AuthShare, SabCl13PcgTelemetry, SpdzPartyState};
use crate::wire_pcg::{
    IPV6_MIN_MTU, MAX_WIRE_FRAME, MAX_WIRE_PAYLOAD, PCG_CHUNK_MAX_DATA, PCG_LAST_CHUNK_DATA,
    PCG_MAC_COMMIT_FRAME_LEN, PCG_MAC_OPEN_FRAME_LEN, PCG_SEED_CHUNKS, PCG_WIRE_SUBHEADER_LEN,
    PcgBeaverOpenFrame, PcgMacCommitFrame, PcgMacOpenFrame, WIRE_HEADER_LEN,
    decode_seed_chunk_frame, expected_seed_chunk_len,
};
use crate::{
    Fp61, Fp61Ext2, MAX_PARTIES, MIN_PARTIES, P61, PCG_BLOCK_SIZE, PCG_GGM_DEPTH,
    PCG_PUNCTURED_KEY_BYTES, PCG_TOTAL_SEED_BYTES, PcgMpcError, SAB_CL13_MAGIC, SAB_CL13_VERSION,
    SAB_CL13_WORD_COUNT, SAB_CL13_WORD_OFFSET,
};

#[kani::proof]
fn kani_ggm_depth14_index_and_key_codec_bounds() {
    let raw_idx: u16 = kani::any();
    let raw_other: u16 = kani::any();
    let raw_level: u8 = kani::any();

    if (raw_idx as usize) >= PCG_BLOCK_SIZE {
        assert_eq!(
            ggm_path_bit(raw_idx, 0),
            Err(PcgMpcError::IndexOutOfBounds)
        );
    } else {
        let lvl = (raw_level & 0x0F) as usize;
        if lvl < PCG_GGM_DEPTH {
            let bit_res = ggm_path_bit(raw_idx, lvl);
            assert!(bit_res.is_ok());
            if let Ok(bit) = bit_res {
                assert!(bit <= 1);
            }
        } else {
            assert_eq!(
                ggm_path_bit(raw_idx, lvl),
                Err(PcgMpcError::IndexOutOfBounds)
            );
        }
    }

    let valid_a: u16 = raw_idx & 0x3FFF;
    let valid_b: u16 = raw_other & 0x3FFF;
    let diff = ggm_first_diff_level(valid_a, valid_b);
    assert!(diff.is_ok());
    if let Ok(opt_lvl) = diff {
        if valid_a == valid_b {
            assert!(opt_lvl.is_none());
        } else {
            assert!(opt_lvl.is_some());
            if let Some(d_lvl) = opt_lvl {
                assert!(d_lvl < PCG_GGM_DEPTH);
                let ba = ggm_path_bit(valid_a, d_lvl);
                let bb = ggm_path_bit(valid_b, d_lvl);
                assert!(ba.is_ok());
                assert!(bb.is_ok());
                if let (Ok(v_a), Ok(v_b)) = (ba, bb) {
                    assert_ne!(v_a, v_b);
                }
            }
        }
    }

    let key = GgmPuncturedKey {
        puncture_index: valid_a,
        correction_word: Fp61::from_u64_reduced(kani::any()),
        sibling_seeds: kani::any(),
    };
    let encoded = key.to_bytes();
    assert_eq!(encoded.len(), PCG_PUNCTURED_KEY_BYTES);
    assert_eq!(encoded.len(), 234);
    assert_eq!(GgmPuncturedKey::from_bytes(&encoded), Ok(key));

    let mut bad_idx_bytes = encoded;
    let oob_idx: u16 = raw_idx | 0x4000;
    let oob_le = oob_idx.to_le_bytes();
    bad_idx_bytes[0] = oob_le[0];
    bad_idx_bytes[1] = oob_le[1];
    assert_eq!(
        GgmPuncturedKey::from_bytes(&bad_idx_bytes),
        Err(PcgMpcError::IndexOutOfBounds)
    );

    let mut bad_cw_bytes = encoded;
    let raw_bad: u64 = kani::any();
    let non_canon = if raw_bad < P61 {
        raw_bad + P61
    } else {
        raw_bad
    };
    let nc_le = non_canon.to_le_bytes();
    let mut k = 0usize;
    while k < 8 {
        bad_cw_bytes[2 + k] = nc_le[k];
        k += 1;
    }
    assert_eq!(
        GgmPuncturedKey::from_bytes(&bad_cw_bytes),
        Err(PcgMpcError::NonCanonicalFieldElement)
    );
}

#[kani::proof]
fn kani_nparty_additive_sharing_and_sab_cl13() {
    let raw_n: u8 = kani::any();
    let r_n = (raw_n & 0x0F) as usize;
    let n: usize = if r_n < 14 { 3 + r_n } else { MAX_PARTIES };
    assert!((MIN_PARTIES..=MAX_PARTIES).contains(&n));

    let secret = Fp61::from_u64_reduced(kani::any());
    let alt_secret = Fp61::from_u64_reduced(kani::any());
    let collusion_sum = Fp61::from_u64_reduced(kani::any());
    let mac_secret = Fp61Ext2::new(
        Fp61::from_u64_reduced(kani::any()),
        Fp61::from_u64_reduced(kani::any()),
    );
    let mac_collusion_sum = Fp61Ext2::new(
        Fp61::from_u64_reduced(kani::any()),
        Fp61::from_u64_reduced(kani::any()),
    );

    let honest_share = AuthShare::new(
        secret.sub(collusion_sum),
        mac_secret.sub(mac_collusion_sum),
    );
    let collusion_agg = AuthShare::new(collusion_sum, mac_collusion_sum);
    let reconstructed = collusion_agg.add(honest_share);
    assert_eq!(reconstructed.value, secret);
    assert_eq!(reconstructed.mac, mac_secret);

    let alt_honest_val = alt_secret.sub(collusion_sum);
    assert_eq!(collusion_sum.add(alt_honest_val), alt_secret);

    let mut party_slots = [AuthShare::ZERO; MAX_PARTIES];
    let honest_idx = n - 1;
    party_slots[honest_idx] = honest_share;
    assert_eq!(party_slots[honest_idx], honest_share);

    let state_res = SpdzPartyState::new(honest_idx as u8, n as u8, mac_secret);
    assert!(state_res.is_ok());
    if let Ok(mut st) = state_res {
        st.zeroize_delta(Some(0));
        assert!(st.delta_zeroized);
        assert_eq!(st.raw_delta_for_audit(), Fp61Ext2::ZERO);
        assert_eq!(st.delta_share(), Err(PcgMpcError::SessionAborted));
    }

    let telemetry = SabCl13PcgTelemetry {
        magic: SAB_CL13_MAGIC,
        version: SAB_CL13_VERSION,
        num_parties: n as u32,
        dishonest_threshold: (n as u32) - 1,
        pcg_blocks: 192,
        ggm_depth: 14,
        seed_chunks_rx: 41,
        ole_correlations_ready: 1_572_864,
        triples_consumed: kani::any(),
        mac_checks_passed: kani::any(),
        aborts_triggered: kani::any(),
        culprit_party: kani::any(),
        delta_zeroized: 1,
        prange_isd_bits: 192,
        seed_bytes: PCG_TOTAL_SEED_BYTES as u32,
        expanded_bytes: 37_748_736,
    };
    let mut sab = [0i32; SAB_CL13_WORD_OFFSET + SAB_CL13_WORD_COUNT];
    assert!(telemetry.write_to_sab_cl13(&mut sab).is_ok());
    assert_eq!(SabCl13PcgTelemetry::read_from_sab_cl13(&sab), Ok(telemetry));
}

#[kani::proof]
fn kani_wire_pcg_1120b_codecs_and_41_chunk_bounds() {
    assert_eq!(PCG_SEED_CHUNKS, 41);
    assert_eq!(
        (PCG_SEED_CHUNKS - 1) * PCG_CHUNK_MAX_DATA + PCG_LAST_CHUNK_DATA,
        PCG_TOTAL_SEED_BYTES
    );
    assert!(PCG_WIRE_SUBHEADER_LEN + PCG_CHUNK_MAX_DATA <= MAX_WIRE_PAYLOAD);
    assert_eq!(WIRE_HEADER_LEN + MAX_WIRE_PAYLOAD, MAX_WIRE_FRAME);
    assert!(MAX_WIRE_FRAME < IPV6_MIN_MTU);

    let raw_chunk: u8 = kani::any();
    if (raw_chunk as usize) < PCG_SEED_CHUNKS {
        let len_res = expected_seed_chunk_len(raw_chunk);
        assert!(len_res.is_ok());
        if let Ok(dlen) = len_res {
            assert!(dlen > 0 && dlen <= PCG_CHUNK_MAX_DATA);
            assert!(PCG_WIRE_SUBHEADER_LEN + dlen <= MAX_WIRE_PAYLOAD);
        }
    } else {
        assert_eq!(
            expected_seed_chunk_len(raw_chunk),
            Err(PcgMpcError::IndexOutOfBounds)
        );
    }

    let party: u8 = kani::any::<u8>() & 0x0F;
    let mut buf = [0u8; 64];

    let bf = PcgBeaverOpenFrame {
        session_id: kani::any(),
        gate_id: kani::any(),
        sender_party: party,
        d_share: Fp61::from_u64_reduced(kani::any()),
        e_share: Fp61::from_u64_reduced(kani::any()),
    };
    let enc_b = bf.encode(&mut buf);
    assert!(enc_b.is_ok());
    if let Ok(nb) = enc_b {
        assert!(nb <= MAX_WIRE_PAYLOAD);
        assert_eq!(PcgBeaverOpenFrame::decode(&buf[..nb]), Ok(bf));
        assert_eq!(
            PcgBeaverOpenFrame::decode(&buf[..nb - 1]),
            Err(PcgMpcError::InvalidWireFrame)
        );
    }

    let cf = PcgMacCommitFrame {
        session_id: kani::any(),
        epoch: kani::any(),
        sender_party: party,
        commitment: kani::any(),
    };
    let enc_c = cf.encode(&mut buf);
    assert!(enc_c.is_ok());
    if let Ok(nc) = enc_c {
        assert_eq!(nc, PCG_MAC_COMMIT_FRAME_LEN);
        assert!(nc <= MAX_WIRE_PAYLOAD);
        assert_eq!(PcgMacCommitFrame::decode(&buf[..nc]), Ok(cf));
    }

    let of = PcgMacOpenFrame {
        session_id: kani::any(),
        epoch: kani::any(),
        sender_party: party,
        sigma: Fp61Ext2::new(
            Fp61::from_u64_reduced(kani::any()),
            Fp61::from_u64_reduced(kani::any()),
        ),
        salt: kani::any(),
    };
    let enc_o = of.encode(&mut buf);
    assert!(enc_o.is_ok());
    if let Ok(no) = enc_o {
        assert_eq!(no, PCG_MAC_OPEN_FRAME_LEN);
        assert!(no <= MAX_WIRE_PAYLOAD);
        assert_eq!(PcgMacOpenFrame::decode(&buf[..no]), Ok(of));

        let raw_bad: u64 = kani::any();
        let non_canon = if raw_bad < P61 {
            raw_bad + P61
        } else {
            raw_bad
        };
        let nb = non_canon.to_le_bytes();
        let mut k = 0usize;
        while k < 8 {
            buf[16 + k] = nb[k];
            k += 1;
        }
        assert_eq!(
            PcgMacOpenFrame::decode(&buf[..no]),
            Err(PcgMpcError::NonCanonicalFieldElement)
        );
    }

    let bad_chunk_buf: [u8; 16] = kani::any();
    assert!(decode_seed_chunk_frame(&bad_chunk_buf).is_err());
}
