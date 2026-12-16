use std::net::{IpAddr, SocketAddr};

pub const STUN_HEADER_BYTES: usize = 20;
pub const STUN_MAGIC_COOKIE: u32 = 0x2112_A442;
pub const STUN_BINDING_REQUEST: u16 = 0x0001;
pub const STUN_BINDING_SUCCESS_RESPONSE: u16 = 0x0101;
pub const STUN_ATTR_XOR_MAPPED_ADDRESS: u16 = 0x0020;
pub const STUN_ATTR_PM_IP_ATTESTATION: u16 = 0x8050;
pub const MAX_STUN_RESPONSE_BYTES: usize = 96;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StunError {
    PacketTooShort,
    InvalidMagicCookie(u32),
    UnsupportedMessageType(u16),
    LengthMismatch,
    OutputBufferTooSmall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StunBindingRequest {
    pub transaction_id: [u8; 12],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IpAttestationPayload {
    pub mapped_ip_16: [u8; 16],
    pub mapped_port: u16,
    pub family: u8,
    pub server_slot: u8,
    pub attested_at_secs: u64,
    pub attestation_mac: u64,
}

pub struct DualStunIpAttestor {
    server_slot: u8,
    attestation_key: [u8; 16],
    requests_served: u64,
}

impl DualStunIpAttestor {
    #[must_use]
    pub const fn new(server_slot: u8, attestation_key: [u8; 16]) -> Self {
        Self {
            server_slot,
            attestation_key,
            requests_served: 0,
        }
    }

    #[must_use]
    pub const fn requests_served(&self) -> u64 {
        self.requests_served
    }

    #[must_use]
    pub fn parse_binding_request(packet: &[u8]) -> Result<StunBindingRequest, StunError> {
        let Some((hdr, rest)) = packet.split_first_chunk::<STUN_HEADER_BYTES>() else {
            return Err(StunError::PacketTooShort);
        };
        let msg_type = u16::from_be_bytes([hdr[0], hdr[1]]);
        if msg_type != STUN_BINDING_REQUEST {
            return Err(StunError::UnsupportedMessageType(msg_type));
        }
        let msg_len = u16::from_be_bytes([hdr[2], hdr[3]]) as usize;
        if rest.len() < msg_len || (msg_len & 3) != 0 {
            return Err(StunError::LengthMismatch);
        }
        let magic = u32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]);
        if magic != STUN_MAGIC_COOKIE {
            return Err(StunError::InvalidMagicCookie(magic));
        }
        let mut tx_id = [0u8; 12];
        tx_id.copy_from_slice(&hdr[8..20]);
        Ok(StunBindingRequest {
            transaction_id: tx_id,
        })
    }

    #[must_use]
    pub fn build_attested_response(
        &mut self,
        req: &StunBindingRequest,
        peer_addr: SocketAddr,
        now_secs: u64,
        out_buf: &mut [u8],
    ) -> Result<usize, StunError> {
        let (xor_attr_len, family, ip_16) = match peer_addr.ip() {
            IpAddr::V4(v4) => {
                let mut arr = [0u8; 16];
                arr[10] = 0xFF;
                arr[11] = 0xFF;
                arr[12..16].copy_from_slice(&v4.octets());
                (12usize, 1u8, arr)
            }
            IpAddr::V6(v6) => (24usize, 2u8, v6.octets()),
        };

        let attest_attr_len = 40usize;
        let body_len = xor_attr_len + attest_attr_len;
        let total_len = STUN_HEADER_BYTES + body_len;
        if out_buf.len() < total_len {
            return Err(StunError::OutputBufferTooSmall);
        }

        out_buf[0..2].copy_from_slice(&STUN_BINDING_SUCCESS_RESPONSE.to_be_bytes());
        out_buf[2..4].copy_from_slice(&(body_len as u16).to_be_bytes());
        out_buf[4..8].copy_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
        out_buf[8..20].copy_from_slice(&req.transaction_id);

        let mut cursor = STUN_HEADER_BYTES;
        let x_port = peer_addr.port() ^ ((STUN_MAGIC_COOKIE >> 16) as u16);

        match peer_addr.ip() {
            IpAddr::V4(v4) => {
                out_buf[cursor..cursor + 2]
                    .copy_from_slice(&STUN_ATTR_XOR_MAPPED_ADDRESS.to_be_bytes());
                out_buf[cursor + 2..cursor + 4].copy_from_slice(&8u16.to_be_bytes());
                out_buf[cursor + 4] = 0;
                out_buf[cursor + 5] = 0x01;
                out_buf[cursor + 6..cursor + 8].copy_from_slice(&x_port.to_be_bytes());
                let x_ip = u32::from_be_bytes(v4.octets()) ^ STUN_MAGIC_COOKIE;
                out_buf[cursor + 8..cursor + 12].copy_from_slice(&x_ip.to_be_bytes());
                cursor += 12;
            }
            IpAddr::V6(v6) => {
                out_buf[cursor..cursor + 2]
                    .copy_from_slice(&STUN_ATTR_XOR_MAPPED_ADDRESS.to_be_bytes());
                out_buf[cursor + 2..cursor + 4].copy_from_slice(&20u16.to_be_bytes());
                out_buf[cursor + 4] = 0;
                out_buf[cursor + 5] = 0x02;
                out_buf[cursor + 6..cursor + 8].copy_from_slice(&x_port.to_be_bytes());
                let mut mask16 = [0u8; 16];
                mask16[0..4].copy_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
                mask16[4..16].copy_from_slice(&req.transaction_id);
                let octs = v6.octets();
                let mut i = 0;
                while i < 16 {
                    out_buf[cursor + 8 + i] = octs[i] ^ mask16[i];
                    i += 1;
                }
                cursor += 24;
            }
        }

        let mac = self.compute_attestation_mac(&ip_16, peer_addr.port(), family, now_secs);
        out_buf[cursor..cursor + 2].copy_from_slice(&STUN_ATTR_PM_IP_ATTESTATION.to_be_bytes());
        out_buf[cursor + 2..cursor + 4].copy_from_slice(&36u16.to_be_bytes());
        out_buf[cursor + 4..cursor + 20].copy_from_slice(&ip_16);
        out_buf[cursor + 20..cursor + 22].copy_from_slice(&peer_addr.port().to_be_bytes());
        out_buf[cursor + 22] = family;
        out_buf[cursor + 23] = self.server_slot;
        out_buf[cursor + 24..cursor + 32].copy_from_slice(&now_secs.to_be_bytes());
        out_buf[cursor + 32..cursor + 40].copy_from_slice(&mac.to_be_bytes());

        self.requests_served = self.requests_served.saturating_add(1);
        Ok(total_len)
    }

    #[must_use]
    pub fn compute_attestation_mac(
        &self,
        ip_16: &[u8; 16],
        port: u16,
        family: u8,
        attested_at_secs: u64,
    ) -> u64 {
        let mut s0 = u64::from_le_bytes([
            self.attestation_key[0],
            self.attestation_key[1],
            self.attestation_key[2],
            self.attestation_key[3],
            self.attestation_key[4],
            self.attestation_key[5],
            self.attestation_key[6],
            self.attestation_key[7],
        ]);
        let mut s1 = u64::from_le_bytes([
            self.attestation_key[8],
            self.attestation_key[9],
            self.attestation_key[10],
            self.attestation_key[11],
            self.attestation_key[12],
            self.attestation_key[13],
            self.attestation_key[14],
            self.attestation_key[15],
        ]);
        let w0 = u64::from_be_bytes([
            ip_16[0], ip_16[1], ip_16[2], ip_16[3], ip_16[4], ip_16[5], ip_16[6], ip_16[7],
        ]);
        let w1 = u64::from_be_bytes([
            ip_16[8], ip_16[9], ip_16[10], ip_16[11], ip_16[12], ip_16[13], ip_16[14], ip_16[15],
        ]);
        let meta = ((port as u64) << 16) | ((family as u64) << 8) | (self.server_slot as u64);
        s0 = mix_u64(s0 ^ w0 ^ meta);
        s1 = mix_u64(s1 ^ w1 ^ attested_at_secs);
        mix_u64(s0 ^ s1.rotate_left(23))
    }

    #[must_use]
    pub fn verify_attestation(&self, payload: &IpAttestationPayload) -> bool {
        if payload.server_slot != self.server_slot {
            return false;
        }
        let expected = self.compute_attestation_mac(
            &payload.mapped_ip_16,
            payload.mapped_port,
            payload.family,
            payload.attested_at_secs,
        );
        expected == payload.attestation_mac
    }
}

#[must_use]
fn mix_u64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn dual_stun_builds_valid_rfc5389_xor_mapped_and_attestation() {
        let mut req_bytes = [0u8; 20];
        req_bytes[0..2].copy_from_slice(&STUN_BINDING_REQUEST.to_be_bytes());
        req_bytes[4..8].copy_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
        for i in 0..12 {
            req_bytes[8 + i] = (i + 1) as u8;
        }

        let Ok(req) = DualStunIpAttestor::parse_binding_request(&req_bytes) else {
            assert_eq!(0, 1);
            return;
        };

        let mut attestor = DualStunIpAttestor::new(1, [0x77u8; 16]);
        let peer = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(198, 51, 100, 7)), 54321);
        let mut resp = [0u8; MAX_STUN_RESPONSE_BYTES];
        let Ok(n) = attestor.build_attested_response(&req, peer, 1_700_000_000, &mut resp) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(n, 72);
        assert_eq!(
            u16::from_be_bytes([resp[0], resp[1]]),
            STUN_BINDING_SUCCESS_RESPONSE
        );
        let decoded_port =
            u16::from_be_bytes([resp[26], resp[27]]) ^ ((STUN_MAGIC_COOKIE >> 16) as u16);
        assert_eq!(decoded_port, 54321);
        let decoded_ip = u32::from_be_bytes([resp[28], resp[29], resp[30], resp[31]]) ^ STUN_MAGIC_COOKIE;
        assert_eq!(Ipv4Addr::from(decoded_ip), Ipv4Addr::new(198, 51, 100, 7));
    }
}