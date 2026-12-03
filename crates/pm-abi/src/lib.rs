#![no_std]

pub mod cache_line_128;
pub mod descriptor_ring;
pub mod histogram_summary_256b;
pub mod node_arc_packed_16b;
pub mod sab_memory_map;
pub mod wire_header_256bit;
pub mod sab_ext_cl5_cl8;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_wire_header_roundtrip.rs"]
mod kani_wire_header_roundtrip;

pub use cache_line_128::{
    CACHE_LINE_BYTES, CachePadded128, PAGE_BYTES, align_up_128, align_up_page, is_aligned_128,
    is_aligned_page, padding_bytes_128, shares_cache_line_128, spans_single_cache_line_128,
};
pub use descriptor_ring::{
    EventSeverity, SPSC_RECORD_BYTES, SPSC_RING_CAPACITY, SPSC_RING_MASK, SpscEventKind,
    SpscEventRecord, SpscRingError, WorkerRole, spsc_advance_seq, spsc_available_to_read,
    spsc_available_to_write, spsc_is_empty, spsc_is_full, spsc_occupancy, spsc_slot_byte_offset,
    spsc_slot_index,
};
pub use histogram_summary_256b::{
    GPU_FRAME_BUDGET_US, HISTOGRAM_LATENCY_BIN_COUNT, HISTOGRAM_SUMMARY_BYTES, HistogramSummary256,
    RESOLUTION_SCALE_ONE_Q12,
};
pub use node_arc_packed_16b::{
    ArcStyleFields, CANONICAL_NAN_F16_BITS, CANONICAL_NAN_F32_BITS, NodeStatusFields,
    PACKED_ARC_BYTES, PACKED_NODE_BYTES, PackedArcRecord, PackedNodeRecord, f16_bits_to_f32,
    f32_to_f16_bits, pack_f16_pair, pack_oct_uv, unpack_f16_pair, unpack_oct_uv,
};
pub use sab_memory_map::{
    CTRL_ABI_VERSION_OFFSET, CTRL_CL0_OFFSET, CTRL_CL1_OFFSET, CTRL_CL2_OFFSET, CTRL_CL3_OFFSET,
    CTRL_CL4_OFFSET, CTRL_COMPUTE_QUANTUM_US_OFFSET, CTRL_FR_ANOMALY_FLAG_OFFSET,
    CTRL_FR_WRAP_COUNT_OFFSET, CTRL_FR_WRITE_HEAD_OFFSET, CTRL_HIST_ACTIVE_SLOT_OFFSET,
    CTRL_HIST_READY_SEQ_OFFSET, CTRL_MAGIC_OFFSET, CTRL_PLANE_STATE_WORD_OFFSET,
    CTRL_RESERVED_OFFSET, CTRL_RESERVED_SIZE, CTRL_SPSC_DROPPED_COUNT_OFFSET,
    CTRL_SPSC_READ_TAIL_OFFSET, CTRL_SPSC_WRITE_HEAD_OFFSET, PLANE_EPOCH_MASK, PlaneIndex,
    PlaneStateWord, SAB_ABI_VERSION, SAB_CONTROL_OFFSET, SAB_CONTROL_SIZE, SAB_FLIGHT_RECORDER_MASK,
    SAB_FLIGHT_RECORDER_OFFSET, SAB_FLIGHT_RECORDER_SIZE, SAB_MAGIC, SAB_PAGE_SIZE,
    SAB_PLANE0_OFFSET, SAB_PLANE1_OFFSET, SAB_PLANE2_OFFSET, SAB_PLANE_ARC_RECORD_SIZE,
    SAB_PLANE_ARCS_OFFSET_IN_PLANE, SAB_PLANE_ARCS_SIZE, SAB_PLANE_COUNT, SAB_PLANE_MAX_ARCS,
    SAB_PLANE_MAX_NODES, SAB_PLANE_NODE_RECORD_SIZE, SAB_PLANE_NODES_OFFSET_IN_PLANE,
    SAB_PLANE_NODES_SIZE, SAB_PLANE_OFFSETS, SAB_PLANE_SIZE, SAB_REGIONS, SAB_SPSC_CAPACITY,
    SAB_SPSC_MASK, SAB_SPSC_RECORD_SIZE, SAB_SPSC_RING_OFFSET, SAB_SPSC_RING_SIZE,
    SAB_TOTAL_BYTES, SAB_TOTAL_PAGES, SabControlPage, SabFlightRecorderLine, SabHeaderError,
    SabHeaderLine, SabHistogramCtrlLine, SabLayoutError, SabRegionDescriptor, SabRegionKind,
    SabSpscConsumerLine, SabSpscProducerLine, control_page_from_ptr, validate_header_words,
    validate_sab_backing,
};
pub use wire_header_256bit::{
    FLAG_ACK_REQUIRED, FLAG_COMPRESSED, FLAG_ECN_MARKED, FLAG_ENCRYPTED, FLAG_FINAL_FRAGMENT,
    FLAG_RELAYED, FLAGS_ALL_MASK, PacketKind, QOS_MASK, QosClass, RLNC_CIPHERTEXT_BYTES,
    RLNC_COEFFS_BYTES, RLNC_HM_MAC_BYTES, RLNC_SIMD128_CHUNK_BYTES, RLNC_SIMD128_CHUNKS, U24_MAX,
    WIRE_AUTHENTICATED_PREFIX_BYTES, WIRE_HEADER_BYTES, WIRE_IPV6_MIN_MTU_BYTES,
    WIRE_MAX_PACKET_BYTES, WIRE_MAX_PAYLOAD_BYTES, WIRE_VERSION, WireHeader256, WireHeaderError,
    RlncBodySlices,
};

const _: () = {
    assert!(core::mem::size_of::<SabControlPage>() == SAB_CONTROL_SIZE);
    assert!(core::mem::align_of::<SabControlPage>() == SAB_PAGE_SIZE);
    assert!(core::mem::size_of::<SpscEventRecord>() == SAB_SPSC_RECORD_SIZE);
    assert!(core::mem::size_of::<PackedNodeRecord>() == SAB_PLANE_NODE_RECORD_SIZE);
    assert!(core::mem::size_of::<PackedArcRecord>() == SAB_PLANE_ARC_RECORD_SIZE);
    assert!(core::mem::size_of::<HistogramSummary256>() == HISTOGRAM_SUMMARY_BYTES);
    assert!(SPSC_RING_CAPACITY == SAB_SPSC_CAPACITY);
    assert!(SPSC_RING_MASK == SAB_SPSC_MASK);
    assert!(CACHE_LINE_BYTES == 128);
    assert!(PAGE_BYTES == SAB_PAGE_SIZE);
    assert!(SAB_TOTAL_BYTES == 5_115_904);
    assert!(SAB_TOTAL_PAGES == 1_249);
    assert!(WIRE_HEADER_BYTES == 32);
    assert!(WIRE_MAX_PACKET_BYTES == 1_152);
};
pub mod sab_ext_cl9_cl12;
pub mod sab_ext_cl13_cl16;
pub mod sab_ext_cl17_cl24;
