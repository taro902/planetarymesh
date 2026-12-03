use crate::wire_header_256bit::{
    FLAGS_ALL_MASK, PacketKind, QosClass, RLNC_CIPHERTEXT_BYTES, RLNC_COEFFS_BYTES,
    RLNC_HM_MAC_BYTES, RLNC_SIMD128_CHUNK_BYTES, RLNC_SIMD128_CHUNKS, U24_MAX,
    WIRE_AUTHENTICATED_PREFIX_BYTES, WIRE_HEADER_BYTES, WIRE_IPV6_MIN_MTU_BYTES,
    WIRE_MAX_PACKET_BYTES, WIRE_MAX_PAYLOAD_BYTES, WIRE_VERSION, WireHeader256, WireHeaderError,
};

fn any_valid_header() -> Option<WireHeader256> {
    let kind_raw: u8 = kani::any();
    if !(kind_raw <= PacketKind::MAX_RAW) { return None; }
    let kind = match PacketKind::from_u8(kind_raw) {
        Some(k) => k,
        None => return None,
    };

    let flags: u8 = kani::any();
    if !(flags <= FLAGS_ALL_MASK) { return None; }

    let qos_raw: u8 = kani::any();
    if !(qos_raw <= 3) { return None; }
    let qos = match QosClass::from_u8(qos_raw) {
        Some(q) => q,
        None => return None,
    };

    let epoch: u16 = kani::any();
    let object_id: u64 = kani::any();
    let block_or_gen: u16 = kani::any();

    let symbol_or_base: u32 = kani::any();
    if !(symbol_or_base <= U24_MAX) { return None; }

    let block_or_window_count: u16 = kani::any();

    let payload_len: u16 = kani::any();
    if !((payload_len as usize) <= WIRE_MAX_PAYLOAD_BYTES) { return None; }

    let sender_ts_us: u32 = kani::any();
    if !(sender_ts_us <= U24_MAX) { return None; }

    let hop_mac: u64 = kani::any();

    Some(WireHeader256 {
        version: WIRE_VERSION,
        kind,
        flags,
        qos,
        epoch,
        object_id,
        block_or_gen,
        symbol_or_base,
        block_or_window_count,
        payload_len,
        sender_ts_us,
        hop_mac,
    })
}

#[kani::proof]
fn proof_encode_decode_bijection_all_valid_headers() {
    let Some(header) = any_valid_header() else { return; };
    let encoded = match header.encode_to_array() {
        Ok(arr) => arr,
        Err(_) => {
            kani::assert(false, "valid header must encode");
            return;
        }
    };
    let decoded = match WireHeader256::decode_from_array(&encoded) {
        Ok(h) => h,
        Err(_) => {
            kani::assert(false, "encoded valid header must decode");
            return;
        }
    };
    kani::assert(decoded == header, "decode(encode(h)) == h");

    let prefix = match header.authenticated_prefix() {
        Ok(p) => p,
        Err(_) => {
            kani::assert(false, "valid header must produce authenticated prefix");
            return;
        }
    };
    let idx: usize = kani::any();
    if !(idx < WIRE_AUTHENTICATED_PREFIX_BYTES) { return; }
    kani::assert(encoded[idx] == prefix[idx], "encoded prefix matches authenticated prefix");

    let mut out = [0u8; WIRE_HEADER_BYTES];
    kani::assert(header.encode_into(&mut out).is_ok(), "encode_into exact slice succeeds");
    kani::assert(out == encoded, "encode_into matches encode_to_array");
    kani::assert(
        WireHeader256::decode_from_slice(&out) == Ok(header),
        "decode_from_slice matches header",
    );
}

#[kani::proof]
fn proof_decode_encode_non_malleability_all_256bit_inputs() {
    let raw: [u8; WIRE_HEADER_BYTES] = kani::any();
    let ver = raw[0] >> 4;
    let kind_raw = raw[0] & 0x0F;
    let plen = u16::from_be_bytes([raw[19], raw[20]]);

    match WireHeader256::decode_from_array(&raw) {
        Ok(header) => {
            kani::assert(ver == WIRE_VERSION, "accepted version must be 1");
            kani::assert(kind_raw <= PacketKind::MAX_RAW, "accepted kind must be in 0..=9");
            kani::assert(
                (plen as usize) <= WIRE_MAX_PAYLOAD_BYTES,
                "accepted payload_len must be <= 1120",
            );
            let reencoded = match header.encode_to_array() {
                Ok(arr) => arr,
                Err(_) => {
                    kani::assert(false, "decoded header must re-encode");
                    return;
                }
            };
            kani::assert(reencoded == raw, "encode(decode(b)) == b");
        }
        Err(WireHeaderError::InvalidVersion(v)) => {
            kani::assert(v == ver && ver != WIRE_VERSION, "invalid version matches wire nibble");
        }
        Err(WireHeaderError::InvalidKind(k)) => {
            kani::assert(
                ver == WIRE_VERSION && k == kind_raw && kind_raw > PacketKind::MAX_RAW,
                "invalid kind matches wire nibble",
            );
        }
        Err(WireHeaderError::PayloadLenExceeded(l)) => {
            kani::assert(
                ver == WIRE_VERSION
                    && kind_raw <= PacketKind::MAX_RAW
                    && l == plen
                    && (plen as usize) > WIRE_MAX_PAYLOAD_BYTES,
                "invalid payload length matches wire field",
            );
        }
        Err(_) => {
            kani::assert(false, "unexpected decode error variant");
        }
    }
}

#[kani::proof]
fn proof_mutated_struct_fields_rejected() {
    let Some(mut header) = any_valid_header() else { return; };
    let fault_mode: u8 = kani::any();
    if !(fault_mode < 5) { return; }

    match fault_mode {
        0 => {
            let bad_ver: u8 = kani::any();
            if !(bad_ver != WIRE_VERSION) { return; }
            header.version = bad_ver;
            kani::assert(
                header.encode_to_array() == Err(WireHeaderError::InvalidVersion(bad_ver)),
                "invalid version rejected",
            );
        }
        1 => {
            let bad_flags: u8 = kani::any();
            if !(bad_flags > FLAGS_ALL_MASK) { return; }
            header.flags = bad_flags;
            kani::assert(
                header.encode_to_array() == Err(WireHeaderError::FlagsOutOfRange(bad_flags)),
                "out-of-range flags rejected",
            );
        }
        2 => {
            let bad_sym: u32 = kani::any();
            if !(bad_sym > U24_MAX) { return; }
            header.symbol_or_base = bad_sym;
            kani::assert(
                header.encode_to_array()
                    == Err(WireHeaderError::SymbolOrBaseOutOfRange(bad_sym)),
                "out-of-range symbol_or_base rejected",
            );
        }
        3 => {
            let bad_len: u16 = kani::any();
            if !((bad_len as usize) > WIRE_MAX_PAYLOAD_BYTES) { return; }
            header.payload_len = bad_len;
            kani::assert(
                header.encode_to_array() == Err(WireHeaderError::PayloadLenExceeded(bad_len)),
                "out-of-range payload_len rejected",
            );
        }
        _ => {
            let bad_ts: u32 = kani::any();
            if !(bad_ts > U24_MAX) { return; }
            header.sender_ts_us = bad_ts;
            kani::assert(
                header.encode_to_array() == Err(WireHeaderError::SenderTsOutOfRange(bad_ts)),
                "out-of-range sender_ts_us rejected",
            );
        }
    }
}

#[kani::proof]
fn proof_short_slices_never_panic() {
    let Some(header) = any_valid_header() else { return; };
    let len: usize = kani::any();
    if !(len < WIRE_HEADER_BYTES) { return; }

    let mut backing = [0u8; WIRE_HEADER_BYTES];
    let sub_mut = &mut backing[..len];
    kani::assert(
        header.encode_into(sub_mut)
            == Err(WireHeaderError::BufferTooShort {
                expected: WIRE_HEADER_BYTES,
                actual: len,
            }),
        "short destination slice cleanly errors",
    );

    let sub_ref = &backing[..len];
    kani::assert(
        WireHeader256::decode_from_slice(sub_ref)
            == Err(WireHeaderError::BufferTooShort {
                expected: WIRE_HEADER_BYTES,
                actual: len,
            }),
        "short source slice cleanly errors",
    );
}

#[kani::proof]
fn proof_mtu_and_total_packet_ceiling() {
    let Some(header) = any_valid_header() else { return; };
    let total = header.total_packet_bytes();
    kani::assert(total >= WIRE_HEADER_BYTES, "packet >= 32 bytes");
    kani::assert(total <= WIRE_MAX_PACKET_BYTES, "packet <= 1152 bytes");
    kani::assert(
        total + 128 <= WIRE_IPV6_MIN_MTU_BYTES,
        "leaves >= 128 bytes transport encapsulation headroom inside 1280-byte IPv6 MTU",
    );
}

#[kani::proof]
fn proof_rlnc_type8_body_split_exact_and_simd_aligned() {
    let Some(mut header) = any_valid_header() else { return; };
    header.kind = PacketKind::RlncCoded;
    header.payload_len = WIRE_MAX_PAYLOAD_BYTES as u16;

    let payload: [u8; WIRE_MAX_PAYLOAD_BYTES] = kani::any();
    let slices = match header.validate_rlnc_body(&payload) {
        Ok(s) => s,
        Err(_) => {
            kani::assert(false, "valid Type 8 RLNC packet must split");
            return;
        }
    };

    kani::assert(slices.coeffs.len() == RLNC_COEFFS_BYTES, "32B coefficients");
    kani::assert(slices.hm_mac.len() == RLNC_HM_MAC_BYTES, "16B homomorphic MAC");
    kani::assert(slices.ciphertext.len() == RLNC_CIPHERTEXT_BYTES, "1072B ciphertext");
    kani::assert(
        slices.ciphertext.len() == RLNC_SIMD128_CHUNKS * RLNC_SIMD128_CHUNK_BYTES,
        "1072B ciphertext is exact 67 x 16B SIMD128 chunks",
    );

    let idx: usize = kani::any();
    if !(idx < WIRE_MAX_PAYLOAD_BYTES) { return; }
    if idx < RLNC_COEFFS_BYTES {
        kani::assert(slices.coeffs[idx] == payload[idx], "coeff byte exact");
    } else if idx < RLNC_COEFFS_BYTES + RLNC_HM_MAC_BYTES {
        kani::assert(
            slices.hm_mac[idx - RLNC_COEFFS_BYTES] == payload[idx],
            "hm_mac byte exact",
        );
    } else {
        kani::assert(
            slices.ciphertext[idx - (RLNC_COEFFS_BYTES + RLNC_HM_MAC_BYTES)] == payload[idx],
            "ciphertext byte exact",
        );
    }
}

#[kani::proof]
fn proof_rlnc_rejects_wrong_kind_or_length() {
    let Some(header) = any_valid_header() else { return; };
    let payload = [0u8; WIRE_MAX_PAYLOAD_BYTES];
    if header.kind != PacketKind::RlncCoded {
        kani::assert(
            header.validate_rlnc_body(&payload) == Err(WireHeaderError::NotRlncPacket(header.kind)),
            "non-RLNC packet rejected",
        );
    } else if (header.payload_len as usize) != WIRE_MAX_PAYLOAD_BYTES {
        kani::assert(
            header.validate_rlnc_body(&payload)
                == Err(WireHeaderError::InvalidRlncPayloadLen(header.payload_len)),
            "short RLNC header payload_len rejected",
        );
    } else {
        let short_len: usize = kani::any();
        if !(short_len < WIRE_MAX_PAYLOAD_BYTES) { return; }
        kani::assert(
            header.validate_rlnc_body(&payload[..short_len])
                == Err(WireHeaderError::InvalidRlncPayloadLen(short_len as u16)),
            "truncated RLNC slice rejected",
        );
    }
}
