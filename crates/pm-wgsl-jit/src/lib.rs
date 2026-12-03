#![no_std]

extern crate alloc;

pub mod egraph_cost_extractor;
pub mod micro_ir_bytecode;
pub mod polyhedral_ilp_scheduler;
pub mod uniformity_bounds_verifier;
pub mod wgsl_specializer;

#[cfg(kani)]
mod kani_wgsl_jit_invariants {
    include!("../proofs/kani_wgsl_jit_invariants.rs");
}

pub const PMIR_MAGIC: u32 = 0x504D_4952;
pub const PMIR_VERSION: u16 = 1;
pub const RNS_SPLIT_K_CEILING: u32 = 8192;
pub mod indirect_megakernel;
