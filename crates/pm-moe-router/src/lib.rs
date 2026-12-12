#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod hedged_failover;
pub mod sinkhorn_ot;
pub mod vivaldi_locality;
pub mod wire_dispatch;

pub const NUM_EXPERTS: usize = 64;
pub const TOP_K: usize = 2;
pub const FFN_FLOP_REDUCTION_FACTOR: u32 = (NUM_EXPERTS / TOP_K) as u32;
pub const EXPERT_VRAM_BPS_SINGLE: u32 = 156;
pub const EXPERT_VRAM_BPS_DUAL: u32 = 312;

pub const Q824_SHIFT: u32 = 24;
pub const Q824_ONE: i64 = 1i64 << Q824_SHIFT;
pub const EXP2_REMEZ_DEG5_Q824: [i64; 6] = [
    16_777_214,
    11_629_207,
    4_028_876,
    937_280,
    150_036,
    31_817,
];
pub const LOG2_S_REMEZ_DEG5_Q824: [i64; 6] = [
    -8,
    48_410_333,
    -49_276,
    16_707_284,
    -2_826_984,
    15_072_321,
];
pub const LOG2_E_Q824: i64 = 24_204_406;
pub const LN_2_Q824: i64 = 11_629_080;

pub const REP_TRUST_THRESHOLD_Q824: i64 = 11_744_052;
pub const FIBER_SPEED_KM_PER_MS: u64 = 200;
pub const MAX_HEDGE_RATIO_DEN: u64 = 10;

pub const WIRE_KIND_SPEC_MOE_MPC: u8 = 14;
pub const WIRE_SUBKIND_SPARSE_MOE: u8 = 0x02;
pub const MAX_WIRE_PAYLOAD_BYTES: usize = 1120;
pub const MOE_WIRE_SUBHEADER_BYTES: usize = 24;
pub const MOE_WIRE_MAX_DATA_BYTES: usize = MAX_WIRE_PAYLOAD_BYTES - MOE_WIRE_SUBHEADER_BYTES;

pub const SAB_CL11_OFFSET_BYTES: usize = 1408;
pub const SAB_CL11_I32_BASE: usize = 352;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MoeError {
    EmptyBatch,
    InvalidLogitShape,
    InvalidTemperature,
    InvalidExpertId,
    NoHealthyReplica,
    InsufficientCapacity,
    HedgeBudgetExhausted,
    UnknownDispatchSlot,
    NonceMismatch,
    PeerAlreadySlashed,
    InvalidWireSubKind,
    InvalidWireMsgType,
    WirePayloadTooShort,
    WirePayloadTooLarge,
    InvalidWeightSum,
    RttSpoofRejected,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct SparseMoeTelemetry {
    pub batches_routed: u32,
    pub tokens_dispatched: u32,
    pub dropped_slots: u32,
    pub hedged_requests_fired: u32,
    pub failover_recoveries: u32,
    pub byzantine_slashes: u32,
    pub late_duplicates_ignored: u32,
    pub last_max_expert_load: u32,
    pub last_avg_vivaldi_rtt_us: u32,
}

impl SparseMoeTelemetry {
    pub const fn new() -> Self {
        Self {
            batches_routed: 0,
            tokens_dispatched: 0,
            dropped_slots: 0,
            hedged_requests_fired: 0,
            failover_recoveries: 0,
            byzantine_slashes: 0,
            late_duplicates_ignored: 0,
            last_max_expert_load: 0,
            last_avg_vivaldi_rtt_us: 0,
        }
    }

    pub const fn to_sab_cl11_words(&self) -> [i32; 9] {
        [
            self.batches_routed as i32,
            self.tokens_dispatched as i32,
            self.dropped_slots as i32,
            self.hedged_requests_fired as i32,
            self.failover_recoveries as i32,
            self.byzantine_slashes as i32,
            self.late_duplicates_ignored as i32,
            self.last_max_expert_load as i32,
            self.last_avg_vivaldi_rtt_us as i32,
        ]
    }
}