use pm_pq_onion::hybrid_kem_ratchet::{
    ForwardSecureRatchet, HYBRID_KEM_FRAME_LEN, HybridKemInitFrame, combine_hybrid_kem_secrets,
};
use pm_pq_onion::sphinx_3hop_onion::{
    SPHINX_MAX_BODY_BYTES, SPHINX_MAX_WIRE_BYTES, SphinxHopSecret, SphinxPacket, peel_sphinx_hop,
    wrap_sphinx_3hop,
};
use pm_pq_onion::{MAX_WIRE_PAYLOAD, MLKEM768_CT_BYTES, PqOnionError};

pub fn run_scenario() -> Result<(), &'static str> {
    if HYBRID_KEM_FRAME_LEN != 1112 || HYBRID_KEM_FRAME_LEN > MAX_WIRE_PAYLOAD {
        return Err("hybrid kem frame exceeds 1120b");
    }
    let init = HybridKemInitFrame {
        session_id: 0xAA00_0036,
        epoch: 1,
        sender_node: 4,
        x25519_ephemeral_tag: [9, 8, 7, 6, 5, 4],
        mlkem768_ct: [0x42u8; MLKEM768_CT_BYTES],
    };
    let mut wire = [0u8; MAX_WIRE_PAYLOAD];
    let n = init.encode(&mut wire).map_err(|_| "kem enc")?;
    if HybridKemInitFrame::decode(&wire[..n]).map_err(|_| "kem dec")? != init {
        return Err("kem frame roundtrip mismatch");
    }

    let k_hybrid = combine_hybrid_kem_secrets(&[0x11u8; 32], &[0x22u8; 32], &[0x33u8; 32]);
    let k_downgraded = combine_hybrid_kem_secrets(&[0x00u8; 32], &[0x22u8; 32], &[0x33u8; 32]);
    if k_hybrid == k_downgraded {
        return Err("ml-kem-768 secret ignored (downgrade vulnerability)");
    }

    let mut r_a = ForwardSecureRatchet::from_hybrid_handshake(
        &[0x11u8; 32],
        &[0x22u8; 32],
        &[0x33u8; 32],
    );
    let mk0 = r_a.step_ratchet(&[0x01u8; 32]);
    let mk1 = r_a.step_ratchet(&[0x02u8; 32]);
    if mk0 == mk1 {
        return Err("ratchet failed forward secrecy key rotation");
    }
    r_a.zeroize();

    let payload = vec![0x7Eu8; SPHINX_MAX_BODY_BYTES];
    let hops = [
        SphinxHopSecret {
            next_hop_id: 10,
            flags: 1,
            shared_secret: [0xA1u8; 32],
        },
        SphinxHopSecret {
            next_hop_id: 20,
            flags: 1,
            shared_secret: [0xB2u8; 32],
        },
        SphinxHopSecret {
            next_hop_id: 30,
            flags: 0xFF,
            shared_secret: [0xC3u8; 32],
        },
    ];
    let pkt = wrap_sphinx_3hop(0x5555, 2, [0x99u8; 32], &hops, &payload).map_err(|_| "wrap")?;
    let wlen = pkt.encode_wire(&mut wire).map_err(|_| "sphinx enc")?;
    if wlen != SPHINX_MAX_WIRE_BYTES {
        return Err("sphinx wire len mismatch");
    }
    let mut rx = SphinxPacket::decode_wire(&wire[..wlen]).map_err(|_| "sphinx dec")?;
    let eph0 = rx.ephemeral_id;

    let mut forged = rx.clone();
    forged.routing_slots[0][0] ^= 0x01;
    if peel_sphinx_hop(&mut forged, &hops[0].shared_secret)
        != Err(PqOnionError::MacVerificationFailed)
    {
        return Err("forged onion header not rejected");
    }

    let _ = peel_sphinx_hop(&mut rx, &hops[0].shared_secret).map_err(|_| "hop0")?;
    let eph1 = rx.ephemeral_id;
    let _ = peel_sphinx_hop(&mut rx, &hops[1].shared_secret).map_err(|_| "hop1")?;
    let eph2 = rx.ephemeral_id;
    if eph0 == eph1 || eph1 == eph2 || eph0 == eph2 {
        return Err("onion ephemeral id correlation leak across hops");
    }
    let exit = peel_sphinx_hop(&mut rx, &hops[2].shared_secret).map_err(|_| "hop2")?;
    if !exit.is_exit || rx.body != payload {
        return Err("exit payload recovery failed");
    }
    Ok(())
}

#[test]
fn fmea_p8_mlkem768_downgrade_and_onion_corr() -> Result<(), &'static str> {
    run_scenario()
}