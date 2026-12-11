#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod correlated_prg;
pub mod field_fp61_ext2;
pub mod matmul_1rtt;
pub mod rss_shares;
pub mod spdz_mac_check;
pub mod wire_framing;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_mpc_rss_invariants.rs"]
mod kani_proofs;

pub const P61: u64 = (1u64 << 61) - 1;
pub const HALF_P61: u64 = (P61 - 1) / 2;
pub const PARTY_COUNT: usize = 3;
pub const WIRE_KIND_SPEC_MOE_MPC: u8 = 14;
pub const WIRE_SUBKIND_RSS_MPC_RESHARE: u8 = 0x03;
pub const MAX_WIRE_PAYLOAD_BYTES: usize = 1120;
pub const SAB_CL9_OFFSET_BYTES: usize = 1152;
pub const SAB_CL9_I32_BASE: usize = 288;
pub const SPDZ_MAC_SECURITY_BITS: u32 = 122;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PartyId {
    P0 = 0,
    P1 = 1,
    P2 = 2,
}

impl PartyId {
    pub const ALL: [PartyId; 3] = [PartyId::P0, PartyId::P1, PartyId::P2];

    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(PartyId::P0),
            1 => Some(PartyId::P1),
            2 => Some(PartyId::P2),
            _ => None,
        }
    }

    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    pub const fn as_usize(self) -> usize {
        self as usize
    }

    pub const fn next(self) -> Self {
        match self {
            PartyId::P0 => PartyId::P1,
            PartyId::P1 => PartyId::P2,
            PartyId::P2 => PartyId::P0,
        }
    }

    pub const fn prev(self) -> Self {
        match self {
            PartyId::P0 => PartyId::P2,
            PartyId::P1 => PartyId::P0,
            PartyId::P2 => PartyId::P1,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MpcRssError {
    NonCanonicalFieldElement,
    DimensionMismatch,
    OverflowDimension,
    InvalidPartyId,
    SessionMismatch,
    RoundNonceMismatch,
    NonceExhausted,
    SessionAborted,
    ReplicationMismatch { conflicting_pair: (PartyId, PartyId) },
    CommitmentMismatch { party: PartyId },
    SpdzMacForgeryDetected,
    InvalidWireSubKind,
    InvalidWireMsgType,
    WirePayloadTooShort,
    WirePayloadTooLarge,
    WireChunkOutOfRange,
    WireDuplicateChunk,
    WireIncompleteMessage,
    EmptyBatch,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct MpcRssTelemetry {
    pub active_sessions: u32,
    pub reshare_rounds_completed: u32,
    pub matmuls_authenticated: u32,
    pub mac_checks_passed: u32,
    pub mac_forgeries_detected: u32,
    pub replication_mismatches: u32,
    pub bytes_transmitted_lo: u32,
    pub bytes_transmitted_hi: u32,
    pub last_beaver_savings_x: u32,
}

impl MpcRssTelemetry {
    pub const fn new() -> Self {
        Self {
            active_sessions: 0,
            reshare_rounds_completed: 0,
            matmuls_authenticated: 0,
            mac_checks_passed: 0,
            mac_forgeries_detected: 0,
            replication_mismatches: 0,
            bytes_transmitted_lo: 0,
            bytes_transmitted_hi: 0,
            last_beaver_savings_x: 0,
        }
    }

    pub fn record_tx_bytes(&mut self, bytes: u64) {
        let cur = (u64::from(self.bytes_transmitted_hi) << 32) | u64::from(self.bytes_transmitted_lo);
        let next = cur.saturating_add(bytes);
        self.bytes_transmitted_lo = next as u32;
        self.bytes_transmitted_hi = (next >> 32) as u32;
    }

    pub const fn to_sab_cl9_words(&self) -> [i32; 9] {
        [
            self.active_sessions as i32,
            self.reshare_rounds_completed as i32,
            self.matmuls_authenticated as i32,
            self.mac_checks_passed as i32,
            self.mac_forgeries_detected as i32,
            self.replication_mismatches as i32,
            self.bytes_transmitted_lo as i32,
            self.bytes_transmitted_hi as i32,
            self.last_beaver_savings_x as i32,
        ]
    }
}
