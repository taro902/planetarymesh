use core::mem::{align_of, offset_of, size_of};
use core::sync::atomic::{AtomicU32, Ordering};

use crate::cache_line_128::{CACHE_LINE_BYTES, is_aligned_page, shares_cache_line_128};

pub const SAB_MAGIC: u32 = 0x504D_5342;
pub const SAB_ABI_VERSION: u32 = 1;

pub const SAB_PAGE_SIZE: usize = 4_096;
pub const SAB_TOTAL_PAGES: usize = 1_249;
pub const SAB_TOTAL_BYTES: usize = 5_115_904;

pub const SAB_CONTROL_OFFSET: usize = 0;
pub const SAB_CONTROL_SIZE: usize = 4_096;

pub const CTRL_CL0_OFFSET: usize = 0;
pub const CTRL_MAGIC_OFFSET: usize = 0;
pub const CTRL_ABI_VERSION_OFFSET: usize = 4;
pub const CTRL_PLANE_STATE_WORD_OFFSET: usize = 8;

pub const CTRL_CL1_OFFSET: usize = 128;
pub const CTRL_SPSC_WRITE_HEAD_OFFSET: usize = 128;
pub const CTRL_SPSC_DROPPED_COUNT_OFFSET: usize = 132;

pub const CTRL_CL2_OFFSET: usize = 256;
pub const CTRL_SPSC_READ_TAIL_OFFSET: usize = 256;

pub const CTRL_CL3_OFFSET: usize = 384;
pub const CTRL_FR_WRITE_HEAD_OFFSET: usize = 384;
pub const CTRL_FR_WRAP_COUNT_OFFSET: usize = 388;
pub const CTRL_FR_ANOMALY_FLAG_OFFSET: usize = 392;

pub const CTRL_CL4_OFFSET: usize = 512;
pub const CTRL_HIST_ACTIVE_SLOT_OFFSET: usize = 512;
pub const CTRL_HIST_READY_SEQ_OFFSET: usize = 516;
pub const CTRL_COMPUTE_QUANTUM_US_OFFSET: usize = 520;

pub const CTRL_RESERVED_OFFSET: usize = 640;
pub const CTRL_RESERVED_SIZE: usize = 3_456;

pub const SAB_SPSC_RING_OFFSET: usize = 4_096;
pub const SAB_SPSC_CAPACITY: usize = 4_096;
pub const SAB_SPSC_MASK: usize = 4_095;
pub const SAB_SPSC_RECORD_SIZE: usize = 32;
pub const SAB_SPSC_RING_SIZE: usize = 131_072;

pub const SAB_FLIGHT_RECORDER_OFFSET: usize = 135_168;
pub const SAB_FLIGHT_RECORDER_SIZE: usize = 1_048_576;
pub const SAB_FLIGHT_RECORDER_MASK: usize = 1_048_575;

pub const SAB_PLANE_COUNT: usize = 3;
pub const SAB_PLANE_MAX_NODES: usize = 65_536;
pub const SAB_PLANE_NODE_RECORD_SIZE: usize = 16;
pub const SAB_PLANE_NODES_OFFSET_IN_PLANE: usize = 0;
pub const SAB_PLANE_NODES_SIZE: usize = 1_048_576;

pub const SAB_PLANE_MAX_ARCS: usize = 16_384;
pub const SAB_PLANE_ARC_RECORD_SIZE: usize = 16;
pub const SAB_PLANE_ARCS_OFFSET_IN_PLANE: usize = 1_048_576;
pub const SAB_PLANE_ARCS_SIZE: usize = 262_144;

pub const SAB_PLANE_SIZE: usize = 1_310_720;
pub const SAB_PLANE0_OFFSET: usize = 1_183_744;
pub const SAB_PLANE1_OFFSET: usize = 2_494_464;
pub const SAB_PLANE2_OFFSET: usize = 3_805_184;
pub const SAB_PLANE_OFFSETS: [usize; SAB_PLANE_COUNT] = [
    SAB_PLANE0_OFFSET,
    SAB_PLANE1_OFFSET,
    SAB_PLANE2_OFFSET,
];

pub const PLANE_INDEX_MASK: u32 = 0b11;
pub const PLANE_READ_SHIFT: u32 = 0;
pub const PLANE_READY_SHIFT: u32 = 2;
pub const PLANE_WRITE_SHIFT: u32 = 4;
pub const PLANE_DIRTY_SHIFT: u32 = 6;
pub const PLANE_DIRTY_BIT: u32 = 1u32 << PLANE_DIRTY_SHIFT;
pub const PLANE_EPOCH_SHIFT: u32 = 7;
pub const PLANE_EPOCH_MASK: u32 = 0x01FF_FFFF;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlaneIndex {
    Plane0 = 0,
    Plane1 = 1,
    Plane2 = 2,
}

impl PlaneIndex {
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Plane0),
            1 => Some(Self::Plane1),
            2 => Some(Self::Plane2),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self as u32
    }

    #[must_use]
    pub const fn as_usize(self) -> usize {
        self as usize
    }

    #[must_use]
    pub const fn byte_offset(self) -> usize {
        SAB_PLANE_OFFSETS[self as usize]
    }

    #[must_use]
    pub const fn nodes_byte_offset(self) -> usize {
        self.byte_offset() + SAB_PLANE_NODES_OFFSET_IN_PLANE
    }

    #[must_use]
    pub const fn arcs_byte_offset(self) -> usize {
        self.byte_offset() + SAB_PLANE_ARCS_OFFSET_IN_PLANE
    }

    #[must_use]
    pub const fn node_record_byte_offset(self, node_idx: usize) -> Option<usize> {
        if node_idx >= SAB_PLANE_MAX_NODES {
            return None;
        }
        Some(self.nodes_byte_offset() + node_idx * SAB_PLANE_NODE_RECORD_SIZE)
    }

    #[must_use]
    pub const fn arc_record_byte_offset(self, arc_idx: usize) -> Option<usize> {
        if arc_idx >= SAB_PLANE_MAX_ARCS {
            return None;
        }
        Some(self.arcs_byte_offset() + arc_idx * SAB_PLANE_ARC_RECORD_SIZE)
    }
}

#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlaneStateWord(u32);

impl PlaneStateWord {
    pub const INITIAL: Self = Self(
        (PlaneIndex::Plane0 as u32)
            | ((PlaneIndex::Plane1 as u32) << PLANE_READY_SHIFT)
            | ((PlaneIndex::Plane2 as u32) << PLANE_WRITE_SHIFT),
    );

    #[must_use]
    pub const fn try_new(
        read: PlaneIndex,
        ready: PlaneIndex,
        write: PlaneIndex,
        dirty: bool,
        epoch_seq: u32,
    ) -> Option<Self> {
        let r = read.as_u8();
        let m = ready.as_u8();
        let w = write.as_u8();
        if r == m || r == w || m == w {
            return None;
        }
        if epoch_seq > PLANE_EPOCH_MASK {
            return None;
        }
        let dirty_bits = if dirty { PLANE_DIRTY_BIT } else { 0 };
        let raw = (r as u32)
            | ((m as u32) << PLANE_READY_SHIFT)
            | ((w as u32) << PLANE_WRITE_SHIFT)
            | dirty_bits
            | (epoch_seq << PLANE_EPOCH_SHIFT);
        Some(Self(raw))
    }

    #[must_use]
    pub const fn is_valid_raw(raw: u32) -> bool {
        let r = raw & PLANE_INDEX_MASK;
        let m = (raw >> PLANE_READY_SHIFT) & PLANE_INDEX_MASK;
        let w = (raw >> PLANE_WRITE_SHIFT) & PLANE_INDEX_MASK;
        r < 3 && m < 3 && w < 3 && r != m && r != w && m != w
    }

    #[must_use]
    pub const fn from_raw(raw: u32) -> Option<Self> {
        if !Self::is_valid_raw(raw) {
            return None;
        }
        Some(Self(raw))
    }

    #[must_use]
    pub const fn to_raw(self) -> u32 {
        self.0
    }

    #[must_use]
    pub const fn read_plane(self) -> PlaneIndex {
        match self.0 & PLANE_INDEX_MASK {
            0 => PlaneIndex::Plane0,
            1 => PlaneIndex::Plane1,
            _ => PlaneIndex::Plane2,
        }
    }

    #[must_use]
    pub const fn ready_plane(self) -> PlaneIndex {
        match (self.0 >> PLANE_READY_SHIFT) & PLANE_INDEX_MASK {
            0 => PlaneIndex::Plane0,
            1 => PlaneIndex::Plane1,
            _ => PlaneIndex::Plane2,
        }
    }

    #[must_use]
    pub const fn write_plane(self) -> PlaneIndex {
        match (self.0 >> PLANE_WRITE_SHIFT) & PLANE_INDEX_MASK {
            0 => PlaneIndex::Plane0,
            1 => PlaneIndex::Plane1,
            _ => PlaneIndex::Plane2,
        }
    }

    #[must_use]
    pub const fn is_dirty(self) -> bool {
        (self.0 & PLANE_DIRTY_BIT) != 0
    }

    #[must_use]
    pub const fn epoch_seq(self) -> u32 {
        (self.0 >> PLANE_EPOCH_SHIFT) & PLANE_EPOCH_MASK
    }

    #[must_use]
    pub const fn publish_write(self) -> Self {
        let read = self.read_plane().as_u32();
        let next_ready = self.write_plane().as_u32();
        let next_write = self.ready_plane().as_u32();
        let next_epoch = (self.epoch_seq() + 1) & PLANE_EPOCH_MASK;
        Self(
            read | (next_ready << PLANE_READY_SHIFT)
                | (next_write << PLANE_WRITE_SHIFT)
                | PLANE_DIRTY_BIT
                | (next_epoch << PLANE_EPOCH_SHIFT),
        )
    }

    #[must_use]
    pub const fn acquire_read(self) -> (Self, bool) {
        if !self.is_dirty() {
            return (self, false);
        }
        let next_read = self.ready_plane().as_u32();
        let next_ready = self.read_plane().as_u32();
        let write = self.write_plane().as_u32();
        let epoch = self.epoch_seq();
        let next = Self(
            next_read
                | (next_ready << PLANE_READY_SHIFT)
                | (write << PLANE_WRITE_SHIFT)
                | (epoch << PLANE_EPOCH_SHIFT),
        );
        (next, true)
    }

    #[must_use]
    pub fn load_atomic(slot: &AtomicU32, ordering: Ordering) -> Result<Self, SabHeaderError> {
        let raw = slot.load(ordering);
        match Self::from_raw(raw) {
            Some(word) => Ok(word),
            None => Err(SabHeaderError::InvalidPlaneStateWord(raw)),
        }
    }
}

impl Default for PlaneStateWord {
    fn default() -> Self {
        Self::INITIAL
    }
}

#[repr(C, align(128))]
#[derive(Debug)]
pub struct SabHeaderLine {
    pub magic: AtomicU32,
    pub abi_version: AtomicU32,
    pub plane_state_word: AtomicU32,
    _pad: [u8; 116],
}

impl SabHeaderLine {
    #[must_use]
    pub const fn new_zeroed() -> Self {
        Self {
            magic: AtomicU32::new(0),
            abi_version: AtomicU32::new(0),
            plane_state_word: AtomicU32::new(0),
            _pad: [0; 116],
        }
    }

    #[must_use]
    pub const fn new_initialized() -> Self {
        Self {
            magic: AtomicU32::new(SAB_MAGIC),
            abi_version: AtomicU32::new(SAB_ABI_VERSION),
            plane_state_word: AtomicU32::new(PlaneStateWord::INITIAL.to_raw()),
            _pad: [0; 116],
        }
    }
}

impl Default for SabHeaderLine {
    fn default() -> Self {
        Self::new_initialized()
    }
}

#[repr(C, align(128))]
#[derive(Debug)]
pub struct SabSpscProducerLine {
    pub spsc_write_head: AtomicU32,
    pub spsc_dropped_count: AtomicU32,
    _pad: [u8; 120],
}

impl SabSpscProducerLine {
    #[must_use]
    pub const fn new_zeroed() -> Self {
        Self {
            spsc_write_head: AtomicU32::new(0),
            spsc_dropped_count: AtomicU32::new(0),
            _pad: [0; 120],
        }
    }
}

impl Default for SabSpscProducerLine {
    fn default() -> Self {
        Self::new_zeroed()
    }
}

#[repr(C, align(128))]
#[derive(Debug)]
pub struct SabSpscConsumerLine {
    pub spsc_read_tail: AtomicU32,
    _pad: [u8; 124],
}

impl SabSpscConsumerLine {
    #[must_use]
    pub const fn new_zeroed() -> Self {
        Self {
            spsc_read_tail: AtomicU32::new(0),
            _pad: [0; 124],
        }
    }
}

impl Default for SabSpscConsumerLine {
    fn default() -> Self {
        Self::new_zeroed()
    }
}

#[repr(C, align(128))]
#[derive(Debug)]
pub struct SabFlightRecorderLine {
    pub fr_write_head: AtomicU32,
    pub fr_wrap_count: AtomicU32,
    pub fr_anomaly_flag: AtomicU32,
    _pad: [u8; 116],
}

impl SabFlightRecorderLine {
    #[must_use]
    pub const fn new_zeroed() -> Self {
        Self {
            fr_write_head: AtomicU32::new(0),
            fr_wrap_count: AtomicU32::new(0),
            fr_anomaly_flag: AtomicU32::new(0),
            _pad: [0; 116],
        }
    }
}

impl Default for SabFlightRecorderLine {
    fn default() -> Self {
        Self::new_zeroed()
    }
}

#[repr(C, align(128))]
#[derive(Debug)]
pub struct SabHistogramCtrlLine {
    pub hist_active_slot: AtomicU32,
    pub hist_ready_seq: AtomicU32,
    pub compute_quantum_us: AtomicU32,
    _pad: [u8; 116],
}

impl SabHistogramCtrlLine {
    #[must_use]
    pub const fn new_zeroed() -> Self {
        Self {
            hist_active_slot: AtomicU32::new(0),
            hist_ready_seq: AtomicU32::new(0),
            compute_quantum_us: AtomicU32::new(0),
            _pad: [0; 116],
        }
    }
}

impl Default for SabHistogramCtrlLine {
    fn default() -> Self {
        Self::new_zeroed()
    }
}

#[repr(C, align(4096))]
#[derive(Debug)]
pub struct SabControlPage {
    pub header: SabHeaderLine,
    pub spsc_producer: SabSpscProducerLine,
    pub spsc_consumer: SabSpscConsumerLine,
    pub flight_recorder: SabFlightRecorderLine,
    pub histogram_ctrl: SabHistogramCtrlLine,
    pub reserved: [u8; CTRL_RESERVED_SIZE],
}

impl SabControlPage {
    #[must_use]
    pub const fn new_zeroed() -> Self {
        Self {
            header: SabHeaderLine::new_zeroed(),
            spsc_producer: SabSpscProducerLine::new_zeroed(),
            spsc_consumer: SabSpscConsumerLine::new_zeroed(),
            flight_recorder: SabFlightRecorderLine::new_zeroed(),
            histogram_ctrl: SabHistogramCtrlLine::new_zeroed(),
            reserved: [0; CTRL_RESERVED_SIZE],
        }
    }

    #[must_use]
    pub const fn new_initialized() -> Self {
        Self {
            header: SabHeaderLine::new_initialized(),
            spsc_producer: SabSpscProducerLine::new_zeroed(),
            spsc_consumer: SabSpscConsumerLine::new_zeroed(),
            flight_recorder: SabFlightRecorderLine::new_zeroed(),
            histogram_ctrl: SabHistogramCtrlLine::new_zeroed(),
            reserved: [0; CTRL_RESERVED_SIZE],
        }
    }

    pub fn initialize_in_place(&mut self) {
        self.header._pad.fill(0);
        self.spsc_producer._pad.fill(0);
        self.spsc_consumer._pad.fill(0);
        self.flight_recorder._pad.fill(0);
        self.histogram_ctrl._pad.fill(0);
        self.reserved.fill(0);
        self.spsc_producer.spsc_write_head.store(0, Ordering::Relaxed);
        self.spsc_producer.spsc_dropped_count.store(0, Ordering::Relaxed);
        self.spsc_consumer.spsc_read_tail.store(0, Ordering::Relaxed);
        self.flight_recorder.fr_write_head.store(0, Ordering::Relaxed);
        self.flight_recorder.fr_wrap_count.store(0, Ordering::Relaxed);
        self.flight_recorder.fr_anomaly_flag.store(0, Ordering::Relaxed);
        self.histogram_ctrl.hist_active_slot.store(0, Ordering::Relaxed);
        self.histogram_ctrl.hist_ready_seq.store(0, Ordering::Relaxed);
        self.histogram_ctrl.compute_quantum_us.store(0, Ordering::Relaxed);
        self.header
            .plane_state_word
            .store(PlaneStateWord::INITIAL.to_raw(), Ordering::Relaxed);
        self.header.abi_version.store(SAB_ABI_VERSION, Ordering::Relaxed);
        self.header.magic.store(SAB_MAGIC, Ordering::Release);
    }

    #[must_use]
    pub fn validate_header(&self) -> Result<PlaneStateWord, SabHeaderError> {
        let magic = self.header.magic.load(Ordering::Acquire);
        let abi_version = self.header.abi_version.load(Ordering::Acquire);
        let plane_raw = self.header.plane_state_word.load(Ordering::Acquire);
        validate_header_words(magic, abi_version, plane_raw)
    }
}

impl Default for SabControlPage {
    fn default() -> Self {
        Self::new_initialized()
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SabRegionKind {
    ControlPage = 0,
    SpscRing = 1,
    FlightRecorder = 2,
    Plane0 = 3,
    Plane1 = 4,
    Plane2 = 5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SabRegionDescriptor {
    pub kind: SabRegionKind,
    pub offset: usize,
    pub size: usize,
}

impl SabRegionDescriptor {
    #[must_use]
    pub const fn end_exclusive(self) -> usize {
        self.offset + self.size
    }

    #[must_use]
    pub const fn contains_range(self, offset: usize, len: usize) -> bool {
        match offset.checked_add(len) {
            Some(end) => offset >= self.offset && end <= self.end_exclusive(),
            None => false,
        }
    }
}

pub const SAB_REGIONS: [SabRegionDescriptor; 6] = [
    SabRegionDescriptor {
        kind: SabRegionKind::ControlPage,
        offset: SAB_CONTROL_OFFSET,
        size: SAB_CONTROL_SIZE,
    },
    SabRegionDescriptor {
        kind: SabRegionKind::SpscRing,
        offset: SAB_SPSC_RING_OFFSET,
        size: SAB_SPSC_RING_SIZE,
    },
    SabRegionDescriptor {
        kind: SabRegionKind::FlightRecorder,
        offset: SAB_FLIGHT_RECORDER_OFFSET,
        size: SAB_FLIGHT_RECORDER_SIZE,
    },
    SabRegionDescriptor {
        kind: SabRegionKind::Plane0,
        offset: SAB_PLANE0_OFFSET,
        size: SAB_PLANE_SIZE,
    },
    SabRegionDescriptor {
        kind: SabRegionKind::Plane1,
        offset: SAB_PLANE1_OFFSET,
        size: SAB_PLANE_SIZE,
    },
    SabRegionDescriptor {
        kind: SabRegionKind::Plane2,
        offset: SAB_PLANE2_OFFSET,
        size: SAB_PLANE_SIZE,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SabLayoutError {
    NullBasePointer,
    MisalignedBase { addr: usize, required_align: usize },
    BufferTooSmall { expected: usize, actual: usize },
    AddressSpaceOverflow { base_addr: usize, len: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SabHeaderError {
    InvalidMagic { expected: u32, actual: u32 },
    UnsupportedAbiVersion { expected: u32, actual: u32 },
    InvalidPlaneStateWord(u32),
}

#[must_use]
pub const fn validate_sab_backing(base_addr: usize, byte_len: usize) -> Result<(), SabLayoutError> {
    if base_addr == 0 {
        return Err(SabLayoutError::NullBasePointer);
    }
    if !is_aligned_page(base_addr) {
        return Err(SabLayoutError::MisalignedBase {
            addr: base_addr,
            required_align: SAB_PAGE_SIZE,
        });
    }
    if byte_len < SAB_TOTAL_BYTES {
        return Err(SabLayoutError::BufferTooSmall {
            expected: SAB_TOTAL_BYTES,
            actual: byte_len,
        });
    }
    if base_addr.checked_add(SAB_TOTAL_BYTES).is_none() {
        return Err(SabLayoutError::AddressSpaceOverflow {
            base_addr,
            len: SAB_TOTAL_BYTES,
        });
    }
    Ok(())
}

#[must_use]
pub const fn validate_header_words(
    magic: u32,
    abi_version: u32,
    plane_state_raw: u32,
) -> Result<PlaneStateWord, SabHeaderError> {
    if magic != SAB_MAGIC {
        return Err(SabHeaderError::InvalidMagic {
            expected: SAB_MAGIC,
            actual: magic,
        });
    }
    if abi_version != SAB_ABI_VERSION {
        return Err(SabHeaderError::UnsupportedAbiVersion {
            expected: SAB_ABI_VERSION,
            actual: abi_version,
        });
    }
    match PlaneStateWord::from_raw(plane_state_raw) {
        Some(word) => Ok(word),
        None => Err(SabHeaderError::InvalidPlaneStateWord(plane_state_raw)),
    }
}

#[must_use]
pub unsafe fn control_page_from_ptr<'a>(
    base: *const u8,
    byte_len: usize,
) -> Result<&'a SabControlPage, SabLayoutError> {
    validate_sab_backing(base.addr(), byte_len)?;
    let ptr = base.cast::<SabControlPage>();
    Ok(unsafe { &*ptr })
}

const _: () = {
    assert!(SAB_TOTAL_PAGES * SAB_PAGE_SIZE == SAB_TOTAL_BYTES);
    assert!(SAB_TOTAL_BYTES == 5_115_904);
    assert!(SAB_CONTROL_SIZE == 4_096);
    assert!(CTRL_RESERVED_OFFSET + CTRL_RESERVED_SIZE == SAB_CONTROL_SIZE);
    assert!(SAB_SPSC_CAPACITY * SAB_SPSC_RECORD_SIZE == SAB_SPSC_RING_SIZE);
    assert!(SAB_SPSC_RING_OFFSET == SAB_CONTROL_OFFSET + SAB_CONTROL_SIZE);
    assert!(SAB_FLIGHT_RECORDER_OFFSET == SAB_SPSC_RING_OFFSET + SAB_SPSC_RING_SIZE);
    assert!(SAB_PLANE_MAX_NODES * SAB_PLANE_NODE_RECORD_SIZE == SAB_PLANE_NODES_SIZE);
    assert!(SAB_PLANE_MAX_ARCS * SAB_PLANE_ARC_RECORD_SIZE == SAB_PLANE_ARCS_SIZE);
    assert!(SAB_PLANE_ARCS_OFFSET_IN_PLANE == SAB_PLANE_NODES_SIZE);
    assert!(SAB_PLANE_NODES_SIZE + SAB_PLANE_ARCS_SIZE == SAB_PLANE_SIZE);
    assert!(SAB_PLANE0_OFFSET == SAB_FLIGHT_RECORDER_OFFSET + SAB_FLIGHT_RECORDER_SIZE);
    assert!(SAB_PLANE1_OFFSET == SAB_PLANE0_OFFSET + SAB_PLANE_SIZE);
    assert!(SAB_PLANE2_OFFSET == SAB_PLANE1_OFFSET + SAB_PLANE_SIZE);
    assert!(SAB_PLANE2_OFFSET + SAB_PLANE_SIZE == SAB_TOTAL_BYTES);

    assert!(size_of::<SabHeaderLine>() == CACHE_LINE_BYTES);
    assert!(align_of::<SabHeaderLine>() == CACHE_LINE_BYTES);
    assert!(size_of::<SabSpscProducerLine>() == CACHE_LINE_BYTES);
    assert!(align_of::<SabSpscProducerLine>() == CACHE_LINE_BYTES);
    assert!(size_of::<SabSpscConsumerLine>() == CACHE_LINE_BYTES);
    assert!(align_of::<SabSpscConsumerLine>() == CACHE_LINE_BYTES);
    assert!(size_of::<SabFlightRecorderLine>() == CACHE_LINE_BYTES);
    assert!(align_of::<SabFlightRecorderLine>() == CACHE_LINE_BYTES);
    assert!(size_of::<SabHistogramCtrlLine>() == CACHE_LINE_BYTES);
    assert!(align_of::<SabHistogramCtrlLine>() == CACHE_LINE_BYTES);
    assert!(size_of::<SabControlPage>() == SAB_CONTROL_SIZE);
    assert!(align_of::<SabControlPage>() == SAB_PAGE_SIZE);

    assert!(offset_of!(SabControlPage, header) + offset_of!(SabHeaderLine, magic) == CTRL_MAGIC_OFFSET);
    assert!(offset_of!(SabControlPage, header) + offset_of!(SabHeaderLine, abi_version) == CTRL_ABI_VERSION_OFFSET);
    assert!(offset_of!(SabControlPage, header) + offset_of!(SabHeaderLine, plane_state_word) == CTRL_PLANE_STATE_WORD_OFFSET);
    assert!(offset_of!(SabControlPage, spsc_producer) + offset_of!(SabSpscProducerLine, spsc_write_head) == CTRL_SPSC_WRITE_HEAD_OFFSET);
    assert!(offset_of!(SabControlPage, spsc_producer) + offset_of!(SabSpscProducerLine, spsc_dropped_count) == CTRL_SPSC_DROPPED_COUNT_OFFSET);
    assert!(offset_of!(SabControlPage, spsc_consumer) + offset_of!(SabSpscConsumerLine, spsc_read_tail) == CTRL_SPSC_READ_TAIL_OFFSET);
    assert!(offset_of!(SabControlPage, flight_recorder) + offset_of!(SabFlightRecorderLine, fr_write_head) == CTRL_FR_WRITE_HEAD_OFFSET);
    assert!(offset_of!(SabControlPage, flight_recorder) + offset_of!(SabFlightRecorderLine, fr_wrap_count) == CTRL_FR_WRAP_COUNT_OFFSET);
    assert!(offset_of!(SabControlPage, flight_recorder) + offset_of!(SabFlightRecorderLine, fr_anomaly_flag) == CTRL_FR_ANOMALY_FLAG_OFFSET);
    assert!(offset_of!(SabControlPage, histogram_ctrl) + offset_of!(SabHistogramCtrlLine, hist_active_slot) == CTRL_HIST_ACTIVE_SLOT_OFFSET);
    assert!(offset_of!(SabControlPage, histogram_ctrl) + offset_of!(SabHistogramCtrlLine, hist_ready_seq) == CTRL_HIST_READY_SEQ_OFFSET);
    assert!(offset_of!(SabControlPage, histogram_ctrl) + offset_of!(SabHistogramCtrlLine, compute_quantum_us) == CTRL_COMPUTE_QUANTUM_US_OFFSET);
    assert!(offset_of!(SabControlPage, reserved) == CTRL_RESERVED_OFFSET);

    assert!(!shares_cache_line_128(CTRL_PLANE_STATE_WORD_OFFSET, CTRL_SPSC_WRITE_HEAD_OFFSET));
    assert!(!shares_cache_line_128(CTRL_SPSC_WRITE_HEAD_OFFSET, CTRL_SPSC_READ_TAIL_OFFSET));
    assert!(!shares_cache_line_128(CTRL_SPSC_READ_TAIL_OFFSET, CTRL_FR_WRITE_HEAD_OFFSET));
    assert!(!shares_cache_line_128(CTRL_FR_WRITE_HEAD_OFFSET, CTRL_HIST_ACTIVE_SLOT_OFFSET));

    assert!(PlaneStateWord::is_valid_raw(PlaneStateWord::INITIAL.to_raw()));

    let mut i = 0;
    let mut cursor = 0;
    while i < SAB_REGIONS.len() {
        let region = SAB_REGIONS[i];
        assert!(region.offset == cursor);
        assert!(region.offset.is_multiple_of(SAB_PAGE_SIZE));
        assert!(region.size.is_multiple_of(SAB_PAGE_SIZE));
        assert!(region.size > 0);
        cursor = region.end_exclusive();
        i += 1;
    }
    assert!(cursor == SAB_TOTAL_BYTES);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plane_state_word_transitions_preserve_permutation() {
        let mut word = PlaneStateWord::INITIAL;
        assert_eq!(word.read_plane(), PlaneIndex::Plane0);
        assert_eq!(word.ready_plane(), PlaneIndex::Plane1);
        assert_eq!(word.write_plane(), PlaneIndex::Plane2);
        assert!(!word.is_dirty());
        assert_eq!(word.epoch_seq(), 0);

        let (unchanged, swapped) = word.acquire_read();
        assert!(!swapped);
        assert_eq!(unchanged, word);

        let prev_read = word.read_plane();
        word = word.publish_write();
        assert_eq!(word.read_plane(), prev_read);
        assert_eq!(word.ready_plane(), PlaneIndex::Plane2);
        assert_eq!(word.write_plane(), PlaneIndex::Plane1);
        assert!(word.is_dirty());
        assert_eq!(word.epoch_seq(), 1);

        let prev_write = word.write_plane();
        let (acquired, did_swap) = word.acquire_read();
        assert!(did_swap);
        assert_eq!(acquired.write_plane(), prev_write);
        assert_eq!(acquired.read_plane(), PlaneIndex::Plane2);
        assert_eq!(acquired.ready_plane(), PlaneIndex::Plane0);
        assert!(!acquired.is_dirty());
        assert_eq!(acquired.epoch_seq(), 1);
    }

    #[test]
    fn plane_state_word_epoch_wrap_and_rejection() {
        let Some(at_max) = PlaneStateWord::try_new(
            PlaneIndex::Plane2,
            PlaneIndex::Plane0,
            PlaneIndex::Plane1,
            false,
            PLANE_EPOCH_MASK,
        ) else {
            assert_eq!(0, 1);
            return;
        };
        let wrapped = at_max.publish_write();
        assert_eq!(wrapped.epoch_seq(), 0);
        assert!(wrapped.is_dirty());
        assert_eq!(wrapped.read_plane(), PlaneIndex::Plane2);
        assert_eq!(wrapped.ready_plane(), PlaneIndex::Plane1);
        assert_eq!(wrapped.write_plane(), PlaneIndex::Plane0);

        assert_eq!(
            PlaneStateWord::try_new(
                PlaneIndex::Plane0,
                PlaneIndex::Plane0,
                PlaneIndex::Plane2,
                false,
                0,
            ),
            None
        );
        assert_eq!(
            PlaneStateWord::try_new(
                PlaneIndex::Plane0,
                PlaneIndex::Plane1,
                PlaneIndex::Plane2,
                false,
                PLANE_EPOCH_MASK + 1,
            ),
            None
        );
        assert_eq!(PlaneStateWord::from_raw(0), None);
        assert_eq!(PlaneStateWord::from_raw(0b11_10_01), None);
    }

    #[test]
    fn control_page_init_and_validation() {
        let mut page = SabControlPage::new_zeroed();
        assert_eq!(
            page.validate_header(),
            Err(SabHeaderError::InvalidMagic {
                expected: SAB_MAGIC,
                actual: 0,
            })
        );
        page.initialize_in_place();
        assert_eq!(page.validate_header(), Ok(PlaneStateWord::INITIAL));
    }

    #[test]
    fn backing_validation_boundaries() {
        assert_eq!(
            validate_sab_backing(0, SAB_TOTAL_BYTES),
            Err(SabLayoutError::NullBasePointer)
        );
        assert_eq!(
            validate_sab_backing(128, SAB_TOTAL_BYTES),
            Err(SabLayoutError::MisalignedBase {
                addr: 128,
                required_align: SAB_PAGE_SIZE,
            })
        );
        assert_eq!(
            validate_sab_backing(4_096, SAB_TOTAL_BYTES - 1),
            Err(SabLayoutError::BufferTooSmall {
                expected: SAB_TOTAL_BYTES,
                actual: SAB_TOTAL_BYTES - 1,
            })
        );
        assert_eq!(validate_sab_backing(4_096, SAB_TOTAL_BYTES), Ok(()));
    }

    #[test]
    fn prop_sab_cl0_to_cl31_exhaustive_disjoint_and_128b_aligned() {
        let mut ranges: [(usize, usize); 32] = [(0, 0); 32];
        for cl in 0..32usize {
            let start = cl * CACHE_LINE_BYTES;
            let end = start + CACHE_LINE_BYTES;
            assert_eq!(start % CACHE_LINE_BYTES, 0);
            assert_eq!(end - start, 128);
            assert!(end <= SAB_CONTROL_SIZE);
            ranges[cl] = (start, end);
        }
        assert_eq!(ranges[0], (0, 128));
        assert_eq!(ranges[4], (512, 640));
        assert_eq!(ranges[5], (crate::sab_ext_cl5_cl8::SAB_CL5_OFFSET, 768));
        assert_eq!(ranges[8], (crate::sab_ext_cl5_cl8::SAB_CL8_OFFSET, 1_152));
        assert_eq!(ranges[9], (crate::sab_ext_cl9_cl12::SAB_CL9_BYTE_OFFSET, 1_280));
        assert_eq!(ranges[12], (crate::sab_ext_cl9_cl12::SAB_CL12_BYTE_OFFSET, 1_664));
        assert_eq!(ranges[13], (crate::sab_ext_cl13_cl16::CL13_BYTE_START, 1_792));
        assert_eq!(ranges[16], (crate::sab_ext_cl13_cl16::CL16_BYTE_START, 2_176));
        assert_eq!(ranges[17], (crate::sab_ext_cl17_cl24::CL17_BYTE_START, 2_304));
        assert_eq!(ranges[24], (crate::sab_ext_cl17_cl24::CL24_BYTE_START, 3_200));
        assert_eq!(ranges[25], (crate::sab_ext_cl17_cl24::CL25_CL31_FREE_START, 3_328));
        assert_eq!(ranges[31], (3_968, 4_096));

        for i in 0..32usize {
            for j in (i + 1)..32usize {
                assert!(ranges[i].1 <= ranges[j].0);
            }
            for region in &SAB_REGIONS[1..] {
                assert!(ranges[i].1 <= region.offset);
            }
        }
        for i in 0..SAB_REGIONS.len() {
            assert_eq!(SAB_REGIONS[i].offset % CACHE_LINE_BYTES, 0);
            assert_eq!(SAB_REGIONS[i].size % CACHE_LINE_BYTES, 0);
            for j in (i + 1)..SAB_REGIONS.len() {
                assert!(SAB_REGIONS[i].end_exclusive() <= SAB_REGIONS[j].offset);
            }
        }
        assert_eq!(SAB_TOTAL_BYTES, 5_115_904);
        assert_eq!(SAB_REGIONS[5].end_exclusive(), 5_115_904);
    }

    #[test]
    fn prop_plane_state_word_1000_cycle_stress_and_invalid_raw() {
        let mut valid_count = 0usize;
        for low in 0u32..64u32 {
            let r = low & 0b11;
            let m = (low >> 2) & 0b11;
            let w = (low >> 4) & 0b11;
            let is_perm = r < 3 && m < 3 && w < 3 && r != m && r != w && m != w;
            assert_eq!(PlaneStateWord::is_valid_raw(low), is_perm);
            assert_eq!(PlaneStateWord::from_raw(low).is_some(), is_perm);
            if is_perm {
                valid_count += 1;
            }
        }
        assert_eq!(valid_count, 6);

        let mut word = PlaneStateWord::INITIAL;
        for step in 0..1_000u32 {
            word = word.publish_write();
            assert!(PlaneStateWord::is_valid_raw(word.to_raw()));
            assert!(word.is_dirty());
            let r = word.read_plane();
            let m = word.ready_plane();
            let w = word.write_plane();
            assert!(r != m && r != w && m != w);
            if step % 3 != 0 {
                let (next, swapped) = word.acquire_read();
                assert!(swapped);
                assert!(!next.is_dirty());
                assert_eq!(next.write_plane(), w);
                word = next;
            }
        }
    }

    #[test]
    fn adv_sab_backing_and_header_rejection_boundaries() {
        assert_eq!(
            validate_sab_backing(0, SAB_TOTAL_BYTES),
            Err(SabLayoutError::NullBasePointer)
        );
        assert_eq!(
            validate_sab_backing(SAB_PAGE_SIZE + 1, SAB_TOTAL_BYTES),
            Err(SabLayoutError::MisalignedBase {
                addr: SAB_PAGE_SIZE + 1,
                required_align: SAB_PAGE_SIZE,
            })
        );
        assert_eq!(
            validate_sab_backing(SAB_PAGE_SIZE, SAB_TOTAL_BYTES - 1),
            Err(SabLayoutError::BufferTooSmall {
                expected: SAB_TOTAL_BYTES,
                actual: SAB_TOTAL_BYTES - 1,
            })
        );
        assert_eq!(
            validate_sab_backing(usize::MAX & !(SAB_PAGE_SIZE - 1), SAB_TOTAL_BYTES),
            Err(SabLayoutError::AddressSpaceOverflow {
                base_addr: usize::MAX & !(SAB_PAGE_SIZE - 1),
                len: SAB_TOTAL_BYTES,
            })
        );
        assert_eq!(
            validate_header_words(SAB_MAGIC ^ 1, SAB_ABI_VERSION, PlaneStateWord::INITIAL.to_raw()),
            Err(SabHeaderError::InvalidMagic {
                expected: SAB_MAGIC,
                actual: SAB_MAGIC ^ 1,
            })
        );
        assert_eq!(
            validate_header_words(SAB_MAGIC, SAB_ABI_VERSION + 1, PlaneStateWord::INITIAL.to_raw()),
            Err(SabHeaderError::UnsupportedAbiVersion {
                expected: SAB_ABI_VERSION,
                actual: SAB_ABI_VERSION + 1,
            })
        );
        assert_eq!(
            validate_header_words(SAB_MAGIC, SAB_ABI_VERSION, 0),
            Err(SabHeaderError::InvalidPlaneStateWord(0))
        );
    }
}
