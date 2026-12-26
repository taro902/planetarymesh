use pm_pq_onion::{
    IPV6_MIN_MTU, MAX_WIRE_FRAME, MLKEM768_CT_BYTES, MLKEM768_SS_BYTES, PQ_RATCHET_PAYLOAD_LEN,
    PqEpochRatchetChannel, PqOnionError, WIRE_HEADER_LEN, pq_ratchet_kdf,
    pq_ratchet_next_transcript,
};

fn build_ct(seed: u8) -> [u8; MLKEM768_CT_BYTES] {
    let mut ct = [0u8; MLKEM768_CT_BYTES];
    for (i, byte) in ct.iter_mut().enumerate() {
        *byte = seed.wrapping_add((i.wrapping_mul(37).wrapping_add(13)) as u8);
    }
    ct
}

#[test]
fn fmea_49_pq_ratchet_state_compromise_pcs_recovery() -> Result<(), &'static str> {
    const {
        assert!(PQ_RATCHET_PAYLOAD_LEN == 1120);
        assert!(WIRE_HEADER_LEN + PQ_RATCHET_PAYLOAD_LEN == MAX_WIRE_FRAME);
        assert!(MAX_WIRE_FRAME < IPV6_MIN_MTU);
    }

    let root = [0x49u8; 32];
    let init_tr = [0x94u8; 32];
    let mut tx = PqEpochRatchetChannel::new(root, init_tr, 0);
    let mut rx = PqEpochRatchetChannel::new(root, init_tr, 0);

    let ss0 = [0x10u8; MLKEM768_SS_BYTES];
    let (f0, k0_tx) = tx
        .advance_send(&[0x01u8; 16], &build_ct(1), &ss0)
        .map_err(|_| "epoch 0 send failed")?;
    let k0_rx = rx.advance_recv(&f0, &ss0).map_err(|_| "epoch 0 recv failed")?;
    if k0_tx != k0_rx {
        return Err("epoch 0 key mismatch");
    }

    let (stolen_ck, stolen_tr, stolen_ep) = rx.snapshot_chain_and_transcript();
    let mut attacker = PqEpochRatchetChannel::new(stolen_ck, stolen_tr, stolen_ep);

    let ss1_fresh = [0xE1u8; MLKEM768_SS_BYTES];
    let ss1_guess = [0x02u8; MLKEM768_SS_BYTES];
    let (f1, k1_tx) = tx
        .advance_send(&[0x02u8; 16], &build_ct(2), &ss1_fresh)
        .map_err(|_| "epoch 1 send failed")?;
    let mut wire = [0u8; PQ_RATCHET_PAYLOAD_LEN];
    let encoded_len = f1.encode(&mut wire).map_err(|_| "encode failed")?;
    if encoded_len != PQ_RATCHET_PAYLOAD_LEN {
        return Err("unexpected ratchet payload length");
    }
    let k1_rx = rx
        .advance_recv_bytes(&wire, &ss1_fresh)
        .map_err(|_| "epoch 1 recv failed")?;
    if k1_tx != k1_rx || k1_tx == k0_tx {
        return Err("epoch 1 PCS key derivation failed");
    }

    if attacker.advance_recv(&f1, &ss1_guess) != Err(PqOnionError::MacVerificationFailed) {
        return Err("attacker forged guess accepted");
    }
    let atk_tr = pq_ratchet_next_transcript(&stolen_tr, f1.epoch_id, &f1.nonce, &f1.mlkem768_ct);
    let (_, k1_atk) = pq_ratchet_kdf(&stolen_ck, &ss1_guess, &atk_tr);
    if k1_atk == k1_tx {
        return Err("attacker derived matching epoch 1 key");
    }

    let ss2_fresh = [0xF2u8; MLKEM768_SS_BYTES];
    let (f2, k2_tx) = tx
        .advance_send(&[0x03u8; 16], &build_ct(3), &ss2_fresh)
        .map_err(|_| "epoch 2 send failed")?;
    let k2_rx = rx.advance_recv(&f2, &ss2_fresh).map_err(|_| "epoch 2 recv failed")?;
    if k2_tx != k2_rx || k2_tx == k1_tx {
        return Err("epoch 2 key sync failed");
    }
    if attacker.advance_recv(&f2, &ss2_fresh) != Err(PqOnionError::EpochMonotonicityViolation) {
        return Err("attacker bypassed epoch monotonicity after PCS miss");
    }
    attacker.zeroize();
    if attacker.expected_epoch() != 0 {
        return Err("attacker zeroize did not reset epoch");
    }
    Ok(())
}
