#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod paged_kv_tlsf;
pub mod subgroup_specializer;
pub mod ternary_5trit_codec;
pub mod tmac_lut4_gemv;
pub mod megakernel_specializer;

pub const TRIT_RADIX: u32 = 3;
pub const TRITS_PER_BYTE: usize = 5;
pub const TRIT5_STATES: usize = 243;
pub const LUT4_GROUP_SIZE: usize = 4;
pub const LUT4_ENTRIES: usize = 81;

pub const MODEL_70B_WEIGHTS: u64 = 70_000_000_000;
pub const GIB_BYTES: u64 = 1u64 << 30;
pub const BROWSER_VRAM_BUDGET_BYTES: u64 = 512 * (1u64 << 20);
pub const MODEL_70B_FP16_BYTES: u64 = MODEL_70B_WEIGHTS * 2;
pub const MODEL_70B_TERNARY_BYTES: u64 = MODEL_70B_WEIGHTS / 5;
pub const MODEL_70B_BROWSERS_512MIB: u64 = 27;

pub const KV_BLOCK_TOKENS: usize = 16;
pub const KV_CONTEXT_128K: u64 = 131_072;
pub const KV_LAYERS_70B: u64 = 80;
pub const KV_HEADS_70B: u64 = 8;
pub const KV_HEAD_DIM: u64 = 128;
pub const KV_128K_FP16_BYTES: u64 =
    KV_LAYERS_70B * 2 * KV_HEADS_70B * KV_HEAD_DIM * KV_CONTEXT_128K * 2;
pub const KV_128K_Q2_E8_BYTES: u64 =
    KV_LAYERS_70B * 2 * KV_HEADS_70B * KV_HEAD_DIM * KV_CONTEXT_128K / 4;

pub const SUBGROUP_FALLBACK_BARRIERS: u32 = 7;
pub const SUBGROUP_ENABLED_BARRIERS: u32 = 1;
pub const SUBGROUP_FALLBACK_SHMEM_ELEMS: u32 = 254;
pub const SUBGROUP_ENABLED_SHMEM_ELEMS: u32 = 8;

pub const SAB_CL15_WORD_OFFSET: usize = 480;
pub const SAB_CL15_WORD_COUNT: usize = 32;
pub const SAB_CL15_MAGIC: u32 = 0x504D_544B;
pub const SAB_CL15_VERSION: u32 = 1;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TernaryKvError {
    InvalidTritValue,
    NonCanonicalTritByte,
    InvalidLutIndex,
    InvalidDimension,
    InvalidSequenceId,
    SequenceNotFound,
    SequenceAlreadyExists,
    OutOfPhysicalBlocks,
    BlockOutOfBounds,
    BlockAliasingDetected,
    InvalidTelemetryBuffer,
    InvalidTelemetryHeader,
    VerificationFailed,
}