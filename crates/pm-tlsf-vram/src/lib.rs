#![no_std]

extern crate alloc;

pub mod adam8bit_block_quant;
pub mod four_tier_watermarks;
pub mod jetsam_oom_guard;
pub mod pad64_stride_guard;
pub mod progressive_slab_arena;
pub mod staggered_8group_cow;
pub mod tlsf_allocator;
pub mod triple_buffer_staging_ring;
pub mod rematerialization_dp_planner;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_cow_12_5_ceiling.rs"]
mod kani_cow_12_5_ceiling;

pub use adam8bit_block_quant::{
    ADAM8_BLOCK_BYTES, ADAM8_BLOCK_SIZE, ADAM8_FP32_EQUIV_BYTES, Adam8BlockState, Adam8Error,
    Adam8HyperParams, adam8_step_block, dequantize_m_block, dequantize_v_block, quantize_m_block,
    quantize_v_block,
};
pub use four_tier_watermarks::{
    WATERMARK_CRITICAL_BPS, WATERMARK_CRITICAL_RELEASE_BPS, WATERMARK_ELEVATED_BPS,
    WATERMARK_ELEVATED_RELEASE_BPS, WATERMARK_PRESSURE_BPS, WATERMARK_PRESSURE_RELEASE_BPS,
    WatermarkAction, WatermarkController, WatermarkTier, utilization_bps,
};
pub use jetsam_oom_guard::{
    DEFAULT_MOBILE_TBDR_BUDGET_BYTES, JETSAM_MIN_BUDGET_BYTES, JetsamDecision, JetsamOomGuard,
    JetsamProfile,
};
pub use pad64_stride_guard::{
    PAD64_ELEMENTS, Pad64Error, Pad64Layout, WEBGPU_STORAGE_ALIGN_BYTES, align_up_64,
    align_up_storage_256, compute_pad64_layout, validate_storage_binding_range,
};
pub use progressive_slab_arena::{
    ARENA_MAX_SLABS, PROGRESSIVE_SLAB_BYTES, ProgressiveSlabArena, SlabAllocation, SlabArenaError,
    SlabArenaStats,
};
pub use staggered_8group_cow::{
    COW_GROUP_ALIGN_BYTES, COW_GROUP_COUNT, COW_PEAK_RATIO_DENOM, COW_PEAK_RATIO_NUM, CowError,
    CowGroupState, Staggered8GroupCow,
};
pub use tlsf_allocator::{
    TLSF_FL_COUNT, TLSF_FL_MIN_SHIFT, TLSF_MIN_BLOCK_BYTES, TLSF_SL_BITS, TLSF_SL_COUNT,
    TlsfAllocation, TlsfAllocator, TlsfError, TlsfStats, align_up_256, tlsf_mapping_insert,
    tlsf_mapping_search,
};
pub use triple_buffer_staging_ring::{
    STAGING_SLOT_COUNT, StagingError, StagingSlotHandle, StagingSlotState,
    TripleBufferStagingRing,
};

const _: () = {
    assert!(PROGRESSIVE_SLAB_BYTES == 16 * 1024 * 1024);
    assert!(TLSF_MIN_BLOCK_BYTES == WEBGPU_STORAGE_ALIGN_BYTES);
    assert!(COW_GROUP_COUNT == 8);
    assert!(WATERMARK_ELEVATED_BPS == 7_000);
    assert!(WATERMARK_PRESSURE_BPS == 8_500);
    assert!(WATERMARK_CRITICAL_BPS == 9_200);
    assert!(ADAM8_BLOCK_SIZE == 256);
    assert!(ADAM8_BLOCK_BYTES < ADAM8_FP32_EQUIV_BYTES);
    assert!(STAGING_SLOT_COUNT == 3);
};