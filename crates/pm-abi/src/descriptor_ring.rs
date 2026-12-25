use core::mem::{align_of, offset_of, size_of};

use crate::sab_memory_map::{
    SAB_SPSC_CAPACITY, SAB_SPSC_MASK, SAB_SPSC_RECORD_SIZE, SAB_SPSC_RING_OFFSET,
    SAB_SPSC_RING_SIZE,
};

pub const SPSC_RECORD_BYTES: usize = SAB_SPSC_RECORD_SIZE;
pub const SPSC_RING_CAPACITY: usize = SAB_SPSC_CAPACITY;
pub const SPSC_RING_MASK: usize = SAB_SPSC_MASK;

#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpscEventKind {
    Noop = 0,
    ProfilerEpochComplete = 1,
    ComputeTileComplete = 2,
    VramWatermarkTransition = 3,
    NetworkPeerState = 4,
    FecBlockDecoded = 5,
    VerifyAuditResult = 6,
    BisectionStep = 7,
    ThermalDutyAdjust = 8,
    OpfsCheckpointCommit = 9,
    FlightRecorderAnomaly = 10,
    HistogramFrameReady = 11,
    DefconCircuitTrip = 12,
    LeaderLeaseChange = 13,
}

impl SpscEventKind {
    #[must_use]
    pub const fn from_u16(raw: u16) -> Option<Self> {
        match raw {
            0 => Some(Self::Noop),
            1 => Some(Self::ProfilerEpochComplete),
            2 => Some(Self::ComputeTileComplete),
            3 => Some(Self::VramWatermarkTransition),
            4 => Some(Self::NetworkPeerState),
            5 => Some(Self::FecBlockDecoded),
            6 => Some(Self::VerifyAuditResult),
            7 => Some(Self::BisectionStep),
            8 => Some(Self::ThermalDutyAdjust),
            9 => Some(Self::OpfsCheckpointCommit),
            10 => Some(Self::FlightRecorderAnomaly),
            11 => Some(Self::HistogramFrameReady),
            12 => Some(Self::DefconCircuitTrip),
            13 => Some(Self::LeaderLeaseChange),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_u16(self) -> u16 {
        self as u16
    }
}

#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WorkerRole {
    Compute = 0,
    Network = 1,
    CodecCrypto = 2,
    Render = 3,
    MainShim = 4,
}

impl WorkerRole {
    #[must_use]
    pub const fn from_u16(raw: u16) -> Option<Self> {
        match raw {
            0 => Some(Self::Compute),
            1 => Some(Self::Network),
            2 => Some(Self::CodecCrypto),
            3 => Some(Self::Render),
            4 => Some(Self::MainShim),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_u16(self) -> u16 {
        self as u16
    }
}

#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EventSeverity {
    Trace = 0,
    Info = 1,
    Warn = 2,
    Error = 3,
    Critical = 4,
}

impl EventSeverity {
    #[must_use]
    pub const fn from_u16(raw: u16) -> Option<Self> {
        match raw {
            0 => Some(Self::Trace),
            1 => Some(Self::Info),
            2 => Some(Self::Warn),
            3 => Some(Self::Error),
            4 => Some(Self::Critical),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_u16(self) -> u16 {
        self as u16
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpscRingError {
    CorruptedIndices { write_head: u32, read_tail: u32 },
    RingFull,
    RingEmpty,
}

#[repr(C, align(32))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpscEventRecord {
    pub event_kind: u16,
    pub flags: u16,
    pub source_worker: u16,
    pub severity: u16,
    pub timestamp_us: u64,
    pub payload_a: u64,
    pub payload_b: u64,
}

impl SpscEventRecord {
    #[must_use]
    pub const fn zeroed() -> Self {
        Self {
            event_kind: 0,
            flags: 0,
            source_worker: 0,
            severity: 0,
            timestamp_us: 0,
            payload_a: 0,
            payload_b: 0,
        }
    }

    #[must_use]
    pub const fn new(
        kind: SpscEventKind,
        flags: u16,
        source_worker: WorkerRole,
        severity: EventSeverity,
        timestamp_us: u64,
        payload_a: u64,
        payload_b: u64,
    ) -> Self {
        Self {
            event_kind: kind.as_u16(),
            flags,
            source_worker: source_worker.as_u16(),
            severity: severity.as_u16(),
            timestamp_us,
            payload_a,
            payload_b,
        }
    }

    #[must_use]
    pub const fn with_payload_u32_quad(
        kind: SpscEventKind,
        flags: u16,
        source_worker: WorkerRole,
        severity: EventSeverity,
        timestamp_us: u64,
        quad: [u32; 4],
    ) -> Self {
        let payload_a = (quad[0] as u64) | ((quad[1] as u64) << 32);
        let payload_b = (quad[2] as u64) | ((quad[3] as u64) << 32);
        Self::new(
            kind,
            flags,
            source_worker,
            severity,
            timestamp_us,
            payload_a,
            payload_b,
        )
    }

    #[must_use]
    pub const fn payload_u32_quad(self) -> [u32; 4] {
        [
            self.payload_a as u32,
            (self.payload_a >> 32) as u32,
            self.payload_b as u32,
            (self.payload_b >> 32) as u32,
        ]
    }

    #[must_use]
    pub const fn decoded_kind(self) -> Option<SpscEventKind> {
        SpscEventKind::from_u16(self.event_kind)
    }

    #[must_use]
    pub const fn decoded_worker(self) -> Option<WorkerRole> {
        WorkerRole::from_u16(self.source_worker)
    }

    #[must_use]
    pub const fn decoded_severity(self) -> Option<EventSeverity> {
        EventSeverity::from_u16(self.severity)
    }

    #[must_use]
    pub const fn to_le_bytes(self) -> [u8; SPSC_RECORD_BYTES] {
        let ek = self.event_kind.to_le_bytes();
        let fl = self.flags.to_le_bytes();
        let sw = self.source_worker.to_le_bytes();
        let sv = self.severity.to_le_bytes();
        let ts = self.timestamp_us.to_le_bytes();
        let pa = self.payload_a.to_le_bytes();
        let pb = self.payload_b.to_le_bytes();
        [
            ek[0], ek[1], fl[0], fl[1], sw[0], sw[1], sv[0], sv[1], ts[0], ts[1], ts[2], ts[3],
            ts[4], ts[5], ts[6], ts[7], pa[0], pa[1], pa[2], pa[3], pa[4], pa[5], pa[6], pa[7],
            pb[0], pb[1], pb[2], pb[3], pb[4], pb[5], pb[6], pb[7],
        ]
    }

    #[must_use]
    pub const fn from_le_bytes(bytes: &[u8; SPSC_RECORD_BYTES]) -> Self {
        Self {
            event_kind: u16::from_le_bytes([bytes[0], bytes[1]]),
            flags: u16::from_le_bytes([bytes[2], bytes[3]]),
            source_worker: u16::from_le_bytes([bytes[4], bytes[5]]),
            severity: u16::from_le_bytes([bytes[6], bytes[7]]),
            timestamp_us: u64::from_le_bytes([
                bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14],
                bytes[15],
            ]),
            payload_a: u64::from_le_bytes([
                bytes[16], bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22],
                bytes[23],
            ]),
            payload_b: u64::from_le_bytes([
                bytes[24], bytes[25], bytes[26], bytes[27], bytes[28], bytes[29], bytes[30],
                bytes[31],
            ]),
        }
    }
}

#[must_use]
pub const fn spsc_occupancy(write_head: u32, read_tail: u32) -> Result<usize, SpscRingError> {
    let diff = write_head.wrapping_sub(read_tail) as usize;
    if diff > SPSC_RING_CAPACITY {
        return Err(SpscRingError::CorruptedIndices {
            write_head,
            read_tail,
        });
    }
    Ok(diff)
}

#[must_use]
pub const fn spsc_available_to_read(
    write_head: u32,
    read_tail: u32,
) -> Result<usize, SpscRingError> {
    spsc_occupancy(write_head, read_tail)
}

#[must_use]
pub const fn spsc_available_to_write(
    write_head: u32,
    read_tail: u32,
) -> Result<usize, SpscRingError> {
    match spsc_occupancy(write_head, read_tail) {
        Ok(used) => Ok(SPSC_RING_CAPACITY - used),
        Err(err) => Err(err),
    }
}

#[must_use]
pub const fn spsc_is_empty(write_head: u32, read_tail: u32) -> bool {
    write_head == read_tail
}

#[must_use]
pub const fn spsc_is_full(write_head: u32, read_tail: u32) -> bool {
    (write_head.wrapping_sub(read_tail) as usize) >= SPSC_RING_CAPACITY
}

#[must_use]
pub const fn spsc_slot_index(seq: u32) -> usize {
    (seq as usize) & SPSC_RING_MASK
}

#[must_use]
pub const fn spsc_slot_byte_offset(seq: u32) -> usize {
    SAB_SPSC_RING_OFFSET + spsc_slot_index(seq) * SPSC_RECORD_BYTES
}

#[must_use]
pub const fn spsc_advance_seq(seq: u32, delta: u32) -> u32 {
    seq.wrapping_add(delta)
}

const _: () = {
    assert!(SPSC_RING_CAPACITY.is_power_of_two());
    assert!(SPSC_RING_MASK == SPSC_RING_CAPACITY - 1);
    assert!(size_of::<SpscEventRecord>() == SPSC_RECORD_BYTES);
    assert!(align_of::<SpscEventRecord>() == SPSC_RECORD_BYTES);
    assert!(offset_of!(SpscEventRecord, event_kind) == 0);
    assert!(offset_of!(SpscEventRecord, flags) == 2);
    assert!(offset_of!(SpscEventRecord, source_worker) == 4);
    assert!(offset_of!(SpscEventRecord, severity) == 6);
    assert!(offset_of!(SpscEventRecord, timestamp_us) == 8);
    assert!(offset_of!(SpscEventRecord, payload_a) == 16);
    assert!(offset_of!(SpscEventRecord, payload_b) == 24);
    assert!(SPSC_RING_CAPACITY * SPSC_RECORD_BYTES == SAB_SPSC_RING_SIZE);
    assert!(
        spsc_slot_byte_offset((SPSC_RING_CAPACITY - 1) as u32) + SPSC_RECORD_BYTES
            == SAB_SPSC_RING_OFFSET + SAB_SPSC_RING_SIZE
    );
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_roundtrip_and_quad_packing() {
        let rec = SpscEventRecord::with_payload_u32_quad(
            SpscEventKind::VerifyAuditResult,
            0x0007,
            WorkerRole::CodecCrypto,
            EventSeverity::Info,
            1_234_567_890,
            [11, 22, 33, 44],
        );
        let bytes = rec.to_le_bytes();
        let decoded = SpscEventRecord::from_le_bytes(&bytes);
        assert_eq!(decoded, rec);
        assert_eq!(decoded.decoded_kind(), Some(SpscEventKind::VerifyAuditResult));
        assert_eq!(decoded.decoded_worker(), Some(WorkerRole::CodecCrypto));
        assert_eq!(decoded.decoded_severity(), Some(EventSeverity::Info));
        assert_eq!(decoded.payload_u32_quad(), [11, 22, 33, 44]);
    }

    #[test]
    fn wrapping_spsc_indices_across_u32_max() {
        let tail = u32::MAX - 15;
        let head = tail.wrapping_add(32);
        assert_eq!(spsc_occupancy(head, tail), Ok(32));
        assert_eq!(spsc_available_to_read(head, tail), Ok(32));
        assert_eq!(spsc_available_to_write(head, tail), Ok(SPSC_RING_CAPACITY - 32));
        assert!(!spsc_is_empty(head, tail));
        assert!(!spsc_is_full(head, tail));
        assert_ne!(spsc_slot_index(head), spsc_slot_index(tail));

        let full_head = tail.wrapping_add(SPSC_RING_CAPACITY as u32);
        assert!(spsc_is_full(full_head, tail));
        assert_eq!(spsc_available_to_write(full_head, tail), Ok(0));

        let corrupt_head = tail.wrapping_add((SPSC_RING_CAPACITY as u32) + 1);
        assert_eq!(
            spsc_occupancy(corrupt_head, tail),
            Err(SpscRingError::CorruptedIndices {
                write_head: corrupt_head,
                read_tail: tail,
            })
        );
    }

    #[test]
    fn prop_spsc_sequence_rollover_across_u32_max_stress() {
        let mut rng = 0x595C_0000_FFFF_1234u64;
        let mut tail = u32::MAX - 5_000;
        let mut head = tail;
        for _ in 0..1_024 {
            rng = rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = rng;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            let r = z ^ (z >> 31);

            let Ok(used) = spsc_occupancy(head, tail) else {
                assert!(core::hint::black_box(false));
                return;
            };
            let Ok(free) = spsc_available_to_write(head, tail) else {
                assert!(core::hint::black_box(false));
                return;
            };
            assert_eq!(used + free, SPSC_RING_CAPACITY);
            assert_eq!(spsc_is_empty(head, tail), used == 0);
            assert_eq!(spsc_is_full(head, tail), used == SPSC_RING_CAPACITY);

            let off = spsc_slot_byte_offset(head);
            assert!(off >= SAB_SPSC_RING_OFFSET);
            assert!(off + SPSC_RECORD_BYTES <= SAB_SPSC_RING_OFFSET + SAB_SPSC_RING_SIZE);

            if (r & 1) == 0 && free > 0 {
                let push = ((r >> 1) as usize % free.min(64)) + 1;
                head = spsc_advance_seq(head, push as u32);
            } else if used > 0 {
                let pop = ((r >> 1) as usize % used.min(64)) + 1;
                tail = spsc_advance_seq(tail, pop as u32);
            }
            let overfull = tail.wrapping_add((SPSC_RING_CAPACITY as u32) + 1);
            assert_eq!(
                spsc_occupancy(overfull, tail),
                Err(SpscRingError::CorruptedIndices {
                    write_head: overfull,
                    read_tail: tail,
                })
            );
        }
    }

    #[test]
    fn prop_spsc_record_random_le_roundtrip() {
        let mut rng = 0x2233_4455_6677_8899u64;
        for _ in 0..512 {
            rng = rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = rng;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            let v1 = z ^ (z >> 31);
            let v2 = v1.rotate_left(17) ^ 0xA5A5_5A5A_5A5A_A5A5;
            let rec = SpscEventRecord {
                event_kind: (v1 % 20) as u16,
                flags: (v1 >> 16) as u16,
                source_worker: (v1 % 8) as u16,
                severity: (v2 % 8) as u16,
                timestamp_us: v1,
                payload_a: v2,
                payload_b: v1.wrapping_mul(0x5555_5555_5555_5555),
            };
            let decoded = SpscEventRecord::from_le_bytes(&rec.to_le_bytes());
            assert_eq!(decoded, rec);
            assert_eq!(decoded.decoded_kind().is_some(), rec.event_kind <= 13);
            assert_eq!(decoded.decoded_worker().is_some(), rec.source_worker <= 4);
            assert_eq!(decoded.decoded_severity().is_some(), rec.severity <= 4);
        }
    }
}
