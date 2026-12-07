#![no_std]

extern crate alloc;

pub mod field_ext2;
pub mod folding_hypernova;
pub mod fri_whir_pcs;
pub mod logup_nonlinear;
pub mod multilinear_sumcheck;
pub mod transcript_blake3;

#[cfg(kani)]
mod kani_zk_sumcheck_bounds {
    include!("../proofs/kani_zk_sumcheck_bounds.rs");
}

pub const WIRE_KIND_ZK_SUMCHECK: u8 = 10;
pub const MAX_WIRE_PAYLOAD_BYTES: usize = 1120;