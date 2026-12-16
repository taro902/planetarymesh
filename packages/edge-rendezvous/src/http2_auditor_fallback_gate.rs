use std::net::IpAddr;

use pm_abi::{PacketKind, WIRE_MAX_PACKET_BYTES, WireHeader256};

use crate::stateless_pow_escalator::{PowGateError, StatelessChallenge, StatelessPowEscalator};

pub const HTTP2_CLIENT_PREFACE: &[u8; 24] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";
pub const MAX_FALLBACK_BODY_BYTES: usize = 65_536;
pub const MAX_RATE_TABLE_IPS: usize = 256;
pub const MAX_AUDITOR_REQ_PER_MIN: u32 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackGateError {
    MalformedRequest,
    BodyTooLarge(usize),
    RateLimitExceeded,
    InvalidWireFrame,
    ForbiddenPacketKind(PacketKind),
    Pow(PowGateError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackEndpoint {
    HealthCheck,
    PowChallengeIssue,
    AuditorSubmission,
    SignalRelay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FallbackDecision {
    pub status_code: u16,
    pub endpoint: FallbackEndpoint,
    pub accepted_payload_bytes: usize,
    pub is_http2_preface: bool,
}

#[derive(Debug, Clone, Copy)]
struct IpRateEntry {
    ip_hash: u64,
    window_start_ms: u64,
    count: u32,
    active: bool,
}

impl IpRateEntry {
    const EMPTY: Self = Self {
        ip_hash: 0,
        window_start_ms: 0,
        count: 0,
        active: false,
    };
}

pub struct Http2AuditorFallbackGate {
    rate_table: [IpRateEntry; MAX_RATE_TABLE_IPS],
    audits_accepted: u64,
    signals_relayed: u64,
}

impl Http2AuditorFallbackGate {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            rate_table: [IpRateEntry::EMPTY; MAX_RATE_TABLE_IPS],
            audits_accepted: 0,
            signals_relayed: 0,
        }
    }

    #[must_use]
    pub const fn audits_accepted(&self) -> u64 {
        self.audits_accepted
    }

    #[must_use]
    pub const fn signals_relayed(&self) -> u64 {
        self.signals_relayed
    }

    fn check_rate_limit(&mut self, ip: IpAddr, now_ms: u64) -> Result<(), FallbackGateError> {
        let h = hash_ip(ip);
        let slot = (h as usize) % MAX_RATE_TABLE_IPS;
        let entry = &mut self.rate_table[slot];
        if !entry.active || entry.ip_hash != h || now_ms.saturating_sub(entry.window_start_ms) >= 60_000 {
            *entry = IpRateEntry {
                ip_hash: h,
                window_start_ms: now_ms,
                count: 1,
                active: true,
            };
            return Ok(());
        }
        if entry.count >= MAX_AUDITOR_REQ_PER_MIN {
            return Err(FallbackGateError::RateLimitExceeded);
        }
        entry.count += 1;
        Ok(())
    }

    #[must_use]
    pub fn evaluate_request(
        &mut self,
        client_ip: IpAddr,
        raw_head: &[u8],
        body: &[u8],
        challenge_and_nonce: Option<(&StatelessChallenge, u64)>,
        pow_escalator: &StatelessPowEscalator,
        now_ms: u64,
    ) -> Result<FallbackDecision, FallbackGateError> {
        if body.len() > MAX_FALLBACK_BODY_BYTES {
            return Err(FallbackGateError::BodyTooLarge(body.len()));
        }
        self.check_rate_limit(client_ip, now_ms)?;

        if raw_head.len() >= HTTP2_CLIENT_PREFACE.len()
            && &raw_head[..HTTP2_CLIENT_PREFACE.len()] == HTTP2_CLIENT_PREFACE
        {
            return Ok(FallbackDecision {
                status_code: 200,
                endpoint: FallbackEndpoint::HealthCheck,
                accepted_payload_bytes: 0,
                is_http2_preface: true,
            });
        }

        if raw_head.starts_with(b"GET /healthz") {
            return Ok(FallbackDecision {
                status_code: 200,
                endpoint: FallbackEndpoint::HealthCheck,
                accepted_payload_bytes: 0,
                is_http2_preface: false,
            });
        }

        if raw_head.starts_with(b"GET /v1/pow") {
            return Ok(FallbackDecision {
                status_code: 200,
                endpoint: FallbackEndpoint::PowChallengeIssue,
                accepted_payload_bytes: 0,
                is_http2_preface: false,
            });
        }

        let endpoint = if raw_head.starts_with(b"POST /v1/audit") {
            FallbackEndpoint::AuditorSubmission
        } else if raw_head.starts_with(b"POST /v1/signal") {
            FallbackEndpoint::SignalRelay
        } else {
            return Err(FallbackGateError::MalformedRequest);
        };

        let Some((chal, nonce)) = challenge_and_nonce else {
            return Err(FallbackGateError::Pow(PowGateError::MalformedCookie));
        };
        if let Err(e) = pow_escalator.verify_solution(client_ip, chal, nonce, now_ms) {
            return Err(FallbackGateError::Pow(e));
        }

        if body.len() > WIRE_MAX_PACKET_BYTES {
            return Err(FallbackGateError::BodyTooLarge(body.len()));
        }
        let Ok(hdr) = WireHeader256::decode_from_slice(body) else {
            return Err(FallbackGateError::InvalidWireFrame);
        };
        if hdr.total_packet_bytes() != body.len() {
            return Err(FallbackGateError::InvalidWireFrame);
        }

        match endpoint {
            FallbackEndpoint::AuditorSubmission => {
                if hdr.kind != PacketKind::VerifyAudit {
                    return Err(FallbackGateError::ForbiddenPacketKind(hdr.kind));
                }
                self.audits_accepted = self.audits_accepted.saturating_add(1);
            }
            FallbackEndpoint::SignalRelay => {
                if hdr.kind != PacketKind::HandshakeKex && hdr.kind != PacketKind::DhtGossip {
                    return Err(FallbackGateError::ForbiddenPacketKind(hdr.kind));
                }
                self.signals_relayed = self.signals_relayed.saturating_add(1);
            }
            _ => {}
        }

        Ok(FallbackDecision {
            status_code: 202,
            endpoint,
            accepted_payload_bytes: hdr.payload_len as usize,
            is_http2_preface: false,
        })
    }

    #[must_use]
    pub fn build_http2_server_settings_frame() -> [u8; 15] {
        [
            0x00, 0x00, 0x06, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00,
            0x40,
        ]
    }
}

impl Default for Http2AuditorFallbackGate {
    fn default() -> Self {
        Self::new()
    }
}

#[must_use]
fn hash_ip(ip: IpAddr) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    let bytes: [u8; 16] = match ip {
        IpAddr::V4(v4) => {
            let mut a = [0u8; 16];
            a[12..16].copy_from_slice(&v4.octets());
            a
        }
        IpAddr::V6(v6) => v6.octets(),
    };
    let mut i = 0;
    while i < 16 {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
        i += 1;
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use pm_abi::QosClass;
    use std::net::Ipv4Addr;

    #[test]
    fn fallback_gate_accepts_verified_audit_and_rejects_unauthenticated_post() {
        let mut gate = Http2AuditorFallbackGate::new();
        let mut pow = StatelessPowEscalator::new([0x21u8; 32], 1_000);
        let ip = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 55));
        let (chal, _) = pow.issue_challenge(ip, 50_000);
        let Some(nonce) = StatelessPowEscalator::solve_bounded(&chal, 500_000) else {
            assert_eq!(0, 1);
            return;
        };

        let Ok(hdr) = WireHeader256::try_new(
            PacketKind::VerifyAudit,
            0,
            QosClass::Critical,
            1,
            42,
            0,
            0,
            1,
            8,
            1234,
            0xDEAD_BEEF,
        ) else {
            assert_eq!(0, 1);
            return;
        };
        let Ok(hdr_bytes) = hdr.encode_to_array() else {
            assert_eq!(0, 1);
            return;
        };
        let mut frame = [0u8; 40];
        frame[0..32].copy_from_slice(&hdr_bytes);

        let Ok(dec) = gate.evaluate_request(
            ip,
            b"POST /v1/audit HTTP/1.1\r\n\r\n",
            &frame,
            Some((&chal, nonce)),
            &pow,
            51_000,
        ) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(dec.status_code, 202);
        assert_eq!(gate.audits_accepted(), 1);

        assert!(
            gate.evaluate_request(ip, b"POST /v1/audit HTTP/1.1\r\n\r\n", &frame, None, &pow, 51_000)
                .is_err()
        );
    }
}