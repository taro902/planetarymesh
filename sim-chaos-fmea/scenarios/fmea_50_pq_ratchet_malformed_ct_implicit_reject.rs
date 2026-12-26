use pm_pq_onion::{
    MLKEM768_CT_BYTES, MLKEM768_SS_BYTES, PQ_RATCHET_PAYLOAD_LEN, PqEpochRatchetChannel,
    PqOnionError, PqRatchetFrame,
};

fn build_ct(seed: u8) -> [u8; MLKEM768_CT_BYTES] {
    let mut ct = [0u8; MLKEM768_CT_BYTES];
    for (i, byte) in ct.iter_mut().enumerate() {
        *byte = seed.wrapping_add((i.wrapping_mul(19).wrapping_add(5)) as u8);
    }
    ct
}

#[test]
fn fmea_50_pq_ratchet_malformed_ct_implicit_reject() -> Result<(), &'static str> {
    let root = [0x50u8; 32];
    let tr0 = [0x05u8; 32];
    let mut tx = PqEpochRatchetChannel::new(root, tr0, 10);
    let mut rx = PqEpochRatchetChannel::new(root, tr0, 10);
    let ss_real = [0xAAu8; MLKEM768_SS_BYTES];
    let ss_implicit_reject = [0x55u8; MLKEM768_SS_BYTES];

    let (frame, k_tx) = tx
        .advance_send(&[0x77u8; 16], &build_ct(0x50), &ss_real)
        .map_err(|_| "send failed")?;
    let mut wire = [0u8; PQ_RATCHET_PAYLOAD_LEN];
    let written = frame.encode(&mut wire).map_err(|_| "encode failed")?;
    if written != PQ_RATCHET_PAYLOAD_LEN {
        return Err("payload size != 1120");
    }

    let mut bad_ct_wire = wire;
    bad_ct_wire[512] ^= 0x01;
    if rx.advance_recv_bytes(&bad_ct_wire, &ss_implicit_reject)
        != Err(PqOnionError::MacVerificationFailed)
    {
        return Err("malformed ct with implicit-reject secret accepted");
    }
    if rx.advance_recv_bytes(&bad_ct_wire, &ss_real) != Err(PqOnionError::MacVerificationFailed) {
        return Err("malformed ct with real secret accepted");
    }
    if rx.expected_epoch() != 10 {
        return Err("receiver epoch mutated on rejected ciphertext");
    }

    let mut bad_tag = frame;
    bad_tag.header_bind_tag[0] ^= 0x80;
    if rx.advance_recv(&bad_tag, &ss_real) != Err(PqOnionError::MacVerificationFailed) {
        return Err("tampered header tag accepted");
    }

    if PqRatchetFrame::decode(&wire[..PQ_RATCHET_PAYLOAD_LEN - 1])
        != Err(PqOnionError::InvalidWireFrame)
    {
        return Err("truncated frame accepted");
    }

    let k_rx = rx
        .advance_recv_bytes(&wire, &ss_real)
        .map_err(|_| "valid frame rejected after malformed ct")?;
    if k_rx != k_tx {
        return Err("valid frame key mismatch");
    }
    if rx.advance_recv_bytes(&wire, &ss_real) != Err(PqOnionError::EpochReplayDetected) {
        return Err("replay accepted");
    }
    Ok(())
}
