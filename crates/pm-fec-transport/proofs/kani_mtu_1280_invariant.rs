use pm_abi::{
    PacketKind, QosClass, WIRE_HEADER_BYTES, WIRE_IPV6_MIN_MTU_BYTES, WIRE_MAX_PACKET_BYTES,
    WIRE_MAX_PAYLOAD_BYTES, WireHeader256,
};

use crate::raptorq_rfc6330_gf256::{
    RAPTORQ_MAX_OBJECT_K256_BYTES, RAPTORQ_MAX_OBJECT_K1024_BYTES, RAPTORQ_SYMBOL_BYTES,
    raptorq_plan_object,
};

const IPV6_HEADER_BYTES: usize = 40;
const UDP_HEADER_BYTES: usize = 8;
const MAX_DTLS_SCTP_QUIC_OVERHEAD_BYTES: usize = 80;

#[kani::proof]
fn proof_all_wire_packets_fit_inside_ipv6_min_mtu_1280() {
    let payload_len: u16 = kani::any();
    if !((payload_len as usize) <= WIRE_MAX_PAYLOAD_BYTES) { return; }

    let kind_raw: u8 = kani::any();
    if !(kind_raw <= PacketKind::MAX_RAW) { return; }
    let kind = match PacketKind::from_u8(kind_raw) {
        Some(k) => k,
        None => return,
    };

    let header = match WireHeader256::try_new(
        kind,
        0,
        QosClass::Standard,
        1,
        1,
        0,
        0,
        1,
        payload_len,
        0,
        0,
    ) {
        Ok(h) => h,
        Err(_) => {
            kani::assert(false, "valid packet header");
            return;
        }
    };

    let wire_bytes = header.total_packet_bytes();
    let total_ip_datagram =
        wire_bytes + IPV6_HEADER_BYTES + UDP_HEADER_BYTES + MAX_DTLS_SCTP_QUIC_OVERHEAD_BYTES;

    kani::assert(wire_bytes <= WIRE_MAX_PACKET_BYTES, "wire packet <= 1,152 B");
    kani::assert(
        total_ip_datagram <= WIRE_IPV6_MIN_MTU_BYTES,
        "full IPv6 + UDP + DTLS/SCTP/QUIC datagram <= 1,280 B IPv6 minimum MTU",
    );
    kani::assert(
        WIRE_HEADER_BYTES + RAPTORQ_SYMBOL_BYTES == WIRE_MAX_PACKET_BYTES,
        "RaptorQ symbol + 32 B header equals exact 1,152 B packet ceiling",
    );
}

#[kani::proof]
fn proof_raptorq_sbn16_object_planning_bounds_no_overflow() {
    let k_choice: u8 = kani::any();
    if !(k_choice < 2) { return; }
    let k: u16 = if k_choice == 0 { 256 } else { 1_024 };
    let ceiling = if k == 256 {
        RAPTORQ_MAX_OBJECT_K256_BYTES
    } else {
        RAPTORQ_MAX_OBJECT_K1024_BYTES
    };

    let obj_len: u64 = kani::any();
    if !(obj_len >= 1 && obj_len <= ceiling) { return; }

    let plan = match raptorq_plan_object(obj_len, k) {
        Ok(p) => p,
        Err(_) => {
            kani::assert(false, "valid object within SBN16 ceiling must plan cleanly");
            return;
        }
    };

    kani::assert(plan.symbol_bytes == WIRE_MAX_PAYLOAD_BYTES, "symbol size 1120 B");
    kani::assert(plan.max_object_bytes_for_k == ceiling, "ceiling matches locked bound");
    kani::assert(plan.last_block_symbols >= 1 && plan.last_block_symbols <= k, "last block valid");
}