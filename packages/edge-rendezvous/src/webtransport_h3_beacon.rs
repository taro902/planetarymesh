use std::net::{IpAddr, SocketAddr};

use pm_abi::{
    PacketKind, QosClass, WIRE_HEADER_BYTES, WIRE_MAX_PACKET_BYTES, WIRE_MAX_PAYLOAD_BYTES,
    WireHeader256,
};
use pm_overlay_p2p::{NatBehaviorClass, NodeId256};

use crate::stateless_pow_escalator::{
    POW_COOKIE_BYTES, PowGateError, StatelessChallenge, StatelessPowEscalator,
};

pub const MAX_BEACON_PEERS: usize = 1_024;
pub const MAX_PEERS_PER_ASN_BEACON: usize = 8;
pub const MAX_BOOTSTRAP_REPLY_PEERS: usize = 16;
pub const BEACON_PEER_TTL_MS: u64 = 120_000;
pub const BOOTSTRAP_PEER_RECORD_BYTES: usize = 56;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeaconError {
    PacketTooLarge(usize),
    InvalidWireHeader,
    UnsupportedKind(PacketKind),
    MalformedBootstrapBody,
    PowRequired(PowGateError),
    OutputBufferTooSmall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeaconPeerRecord {
    pub node_id: NodeId256,
    pub ip_16: [u8; 16],
    pub port: u16,
    pub nat_class: NatBehaviorClass,
    pub asn: u32,
    pub last_seen_ms: u64,
}

impl BeaconPeerRecord {
    const EMPTY: Self = Self {
        node_id: NodeId256::ZERO,
        ip_16: [0; 16],
        port: 0,
        nat_class: NatBehaviorClass::OpenInternet,
        asn: 0,
        last_seen_ms: 0,
    };

    #[must_use]
    pub fn to_wire_bytes(&self) -> [u8; BOOTSTRAP_PEER_RECORD_BYTES] {
        let mut out = [0u8; BOOTSTRAP_PEER_RECORD_BYTES];
        out[0..32].copy_from_slice(&self.node_id.0);
        out[32..48].copy_from_slice(&self.ip_16);
        out[48..50].copy_from_slice(&self.port.to_be_bytes());
        out[50] = self.nat_class as u8;
        out[51] = 0;
        out[52..56].copy_from_slice(&self.asn.to_be_bytes());
        out
    }
}

pub struct WebTransportH3Beacon {
    peers: Vec<BeaconPeerRecord>,
    beacons_processed: u64,
}

impl WebTransportH3Beacon {
    #[must_use]
    pub fn new() -> Self {
        Self {
            peers: Vec::with_capacity(256),
            beacons_processed: 0,
        }
    }

    #[must_use]
    pub fn active_peer_count(&self) -> usize {
        self.peers.len()
    }

    #[must_use]
    pub const fn beacons_processed(&self) -> u64 {
        self.beacons_processed
    }

    pub fn gc_stale_peers(&mut self, now_ms: u64) {
        self.peers
            .retain(|p| now_ms.saturating_sub(p.last_seen_ms) < BEACON_PEER_TTL_MS);
    }

    pub fn register_peer(&mut self, record: BeaconPeerRecord, now_ms: u64) -> bool {
        self.gc_stale_peers(now_ms);
        if let Some(existing) = self.peers.iter_mut().find(|p| p.node_id == record.node_id) {
            *existing = record;
            return true;
        }
        if record.asn != 0 {
            let same_asn = self.peers.iter().filter(|p| p.asn == record.asn).count();
            if same_asn >= MAX_PEERS_PER_ASN_BEACON {
                return false;
            }
        }
        if self.peers.len() >= MAX_BEACON_PEERS {
            return false;
        }
        self.peers.push(record);
        true
    }

    #[must_use]
    pub fn select_asn_disjoint_introducers(
        &self,
        requester_id: NodeId256,
        requester_asn: u32,
        out: &mut [BeaconPeerRecord; MAX_BOOTSTRAP_REPLY_PEERS],
    ) -> usize {
        let mut selected = 0usize;
        let mut used_asns = [0u32; MAX_BOOTSTRAP_REPLY_PEERS];

        for peer in &self.peers {
            if selected >= MAX_BOOTSTRAP_REPLY_PEERS {
                break;
            }
            if peer.node_id == requester_id {
                continue;
            }
            let introducer_nat = matches!(
                peer.nat_class,
                NatBehaviorClass::OpenInternet | NatBehaviorClass::FullCone
            );
            if !introducer_nat {
                continue;
            }
            if peer.asn != 0 && peer.asn == requester_asn {
                continue;
            }
            let mut dup_asn = false;
            let mut k = 0;
            while k < selected {
                if peer.asn != 0 && used_asns[k] == peer.asn {
                    dup_asn = true;
                    break;
                }
                k += 1;
            }
            if dup_asn {
                continue;
            }
            out[selected] = *peer;
            used_asns[selected] = peer.asn;
            selected += 1;
        }
        selected
    }

    #[must_use]
    pub fn handle_beacon_datagram(
        &mut self,
        datagram: &[u8],
        peer_addr: SocketAddr,
        pow_escalator: &StatelessPowEscalator,
        now_ms: u64,
        out_reply: &mut [u8],
    ) -> Result<usize, BeaconError> {
        if datagram.len() > WIRE_MAX_PACKET_BYTES {
            return Err(BeaconError::PacketTooLarge(datagram.len()));
        }
        let Ok(hdr) = WireHeader256::decode_from_slice(datagram) else {
            return Err(BeaconError::InvalidWireHeader);
        };
        if hdr.total_packet_bytes() > datagram.len() {
            return Err(BeaconError::InvalidWireHeader);
        }
        let payload = &datagram[WIRE_HEADER_BYTES..hdr.total_packet_bytes()];

        if hdr.kind == PacketKind::ControlPing {
            return build_pong_reply(hdr, now_ms, out_reply);
        }
        if hdr.kind != PacketKind::HandshakeKex {
            return Err(BeaconError::UnsupportedKind(hdr.kind));
        }

        let min_body = POW_COOKIE_BYTES + 8 + 32 + 5;
        if payload.len() < min_body {
            return Err(BeaconError::MalformedBootstrapBody);
        }
        let challenge = match StatelessChallenge::from_bytes(&payload[0..POW_COOKIE_BYTES]) {
            Ok(c) => c,
            Err(e) => return Err(BeaconError::PowRequired(e)),
        };
        let nonce = u64::from_be_bytes([
            payload[32],
            payload[33],
            payload[34],
            payload[35],
            payload[36],
            payload[37],
            payload[38],
            payload[39],
        ]);
        if let Err(e) = pow_escalator.verify_solution(peer_addr.ip(), &challenge, nonce, now_ms) {
            return Err(BeaconError::PowRequired(e));
        }

        let mut node_id_bytes = [0u8; 32];
        node_id_bytes.copy_from_slice(&payload[40..72]);
        let nat_class = match payload[72] {
            0 => NatBehaviorClass::OpenInternet,
            1 => NatBehaviorClass::FullCone,
            2 => NatBehaviorClass::RestrictedCone,
            3 => NatBehaviorClass::PortRestrictedCone,
            4 => NatBehaviorClass::SymmetricPredictable,
            5 => NatBehaviorClass::SymmetricRandom,
            _ => NatBehaviorClass::FirewalledUdpBlocked,
        };
        let asn = u32::from_be_bytes([payload[73], payload[74], payload[75], payload[76]]);
        let ip_16 = addr_to_ip16(peer_addr.ip());

        let record = BeaconPeerRecord {
            node_id: NodeId256(node_id_bytes),
            ip_16,
            port: peer_addr.port(),
            nat_class,
            asn,
            last_seen_ms: now_ms,
        };
        let _ = self.register_peer(record, now_ms);
        self.beacons_processed = self.beacons_processed.saturating_add(1);

        let mut introducers = [BeaconPeerRecord::EMPTY; MAX_BOOTSTRAP_REPLY_PEERS];
        let count = self.select_asn_disjoint_introducers(record.node_id, asn, &mut introducers);
        let max_by_payload = (WIRE_MAX_PAYLOAD_BYTES - 12) / BOOTSTRAP_PEER_RECORD_BYTES;
        let emit_count = count.min(max_by_payload);
        let reply_payload_len = 12 + emit_count * BOOTSTRAP_PEER_RECORD_BYTES;
        let total_reply_len = WIRE_HEADER_BYTES + reply_payload_len;
        if out_reply.len() < total_reply_len {
            return Err(BeaconError::OutputBufferTooSmall);
        }

        let Ok(resp_hdr) = WireHeader256::try_new(
            PacketKind::HandshakeKex,
            hdr.flags,
            QosClass::Interactive,
            hdr.epoch,
            hdr.object_id,
            hdr.block_or_gen,
            hdr.symbol_or_base,
            emit_count as u16,
            reply_payload_len as u16,
            ((now_ms.wrapping_mul(1_000)) & 0x00FF_FFFF) as u32,
            0,
        ) else {
            return Err(BeaconError::InvalidWireHeader);
        };
        if resp_hdr.encode_into(out_reply).is_err() {
            return Err(BeaconError::OutputBufferTooSmall);
        }

        let mut off = WIRE_HEADER_BYTES;
        out_reply[off..off + 8].copy_from_slice(&(now_ms.saturating_mul(1_000)).to_be_bytes());
        out_reply[off + 8..off + 10].copy_from_slice(&peer_addr.port().to_be_bytes());
        out_reply[off + 10..off + 12].copy_from_slice(&(emit_count as u16).to_be_bytes());
        off += 12;

        let mut i = 0;
        while i < emit_count {
            let rec_bytes = introducers[i].to_wire_bytes();
            out_reply[off..off + BOOTSTRAP_PEER_RECORD_BYTES].copy_from_slice(&rec_bytes);
            off += BOOTSTRAP_PEER_RECORD_BYTES;
            i += 1;
        }
        Ok(total_reply_len)
    }
}

impl Default for WebTransportH3Beacon {
    fn default() -> Self {
        Self::new()
    }
}

#[must_use]
fn addr_to_ip16(ip: IpAddr) -> [u8; 16] {
    match ip {
        IpAddr::V4(v4) => {
            let mut out = [0u8; 16];
            out[10] = 0xFF;
            out[11] = 0xFF;
            out[12..16].copy_from_slice(&v4.octets());
            out
        }
        IpAddr::V6(v6) => v6.octets(),
    }
}

#[must_use]
fn build_pong_reply(
    req_hdr: WireHeader256,
    now_ms: u64,
    out_reply: &mut [u8],
) -> Result<usize, BeaconError> {
    let total = WIRE_HEADER_BYTES + 8;
    if out_reply.len() < total {
        return Err(BeaconError::OutputBufferTooSmall);
    }
    let Ok(resp) = WireHeader256::try_new(
        PacketKind::ControlPing,
        req_hdr.flags,
        QosClass::Critical,
        req_hdr.epoch,
        req_hdr.object_id,
        req_hdr.block_or_gen,
        req_hdr.symbol_or_base,
        1,
        8,
        ((now_ms.wrapping_mul(1_000)) & 0x00FF_FFFF) as u32,
        0,
    ) else {
        return Err(BeaconError::InvalidWireHeader);
    };
    if resp.encode_into(out_reply).is_err() {
        return Err(BeaconError::OutputBufferTooSmall);
    }
    out_reply[WIRE_HEADER_BYTES..WIRE_HEADER_BYTES + 8]
        .copy_from_slice(&(now_ms.saturating_mul(1_000)).to_be_bytes());
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn beacon_bootstraps_pow_verified_peer_and_returns_asn_disjoint_introducers() {
        let mut beacon = WebTransportH3Beacon::new();
        let mut pow = StatelessPowEscalator::new([0x99u8; 32], 500);

        let seed_peer = BeaconPeerRecord {
            node_id: NodeId256([0x11u8; 32]),
            ip_16: [0; 16],
            port: 4433,
            nat_class: NatBehaviorClass::OpenInternet,
            asn: 13335,
            last_seen_ms: 10_000,
        };
        assert!(beacon.register_peer(seed_peer, 10_000));

        let client = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(198, 51, 100, 99)), 49152);
        let (chal, _) = pow.issue_challenge(client.ip(), 10_500);
        let Some(nonce) = StatelessPowEscalator::solve_bounded(&chal, 500_000) else {
            assert_eq!(0, 1);
            return;
        };

        let mut body = [0u8; 77];
        body[0..32].copy_from_slice(&chal.to_bytes());
        body[32..40].copy_from_slice(&nonce.to_be_bytes());
        body[40..72].copy_from_slice(&[0x22u8; 32]);
        body[72] = NatBehaviorClass::PortRestrictedCone as u8;
        body[73..77].copy_from_slice(&15169u32.to_be_bytes());

        let Ok(hdr) = WireHeader256::try_new(
            PacketKind::HandshakeKex,
            0,
            QosClass::Interactive,
            1,
            1,
            0,
            0,
            1,
            body.len() as u16,
            0,
            0,
        ) else {
            assert_eq!(0, 1);
            return;
        };
        let Ok(hdr_bytes) = hdr.encode_to_array() else {
            assert_eq!(0, 1);
            return;
        };
        let mut dgram = [0u8; 109];
        dgram[0..32].copy_from_slice(&hdr_bytes);
        dgram[32..109].copy_from_slice(&body);

        let mut reply = [0u8; WIRE_MAX_PACKET_BYTES];
        let Ok(reply_len) =
            beacon.handle_beacon_datagram(&dgram, client, &pow, 11_000, &mut reply)
        else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(reply_len, WIRE_HEADER_BYTES + 12 + BOOTSTRAP_PEER_RECORD_BYTES);
        assert_eq!(beacon.active_peer_count(), 2);
    }
}