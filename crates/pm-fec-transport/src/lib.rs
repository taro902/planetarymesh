#![no_std]

extern crate alloc;

pub mod dcsctp_buffered_amount_coupler;
pub mod ledbat_bbr_hybrid_pacer;
pub mod multipath_esi_striper;
pub mod raptorq_inactivation_decoder;
pub mod raptorq_rfc6330_gf256;
pub mod rlnc_homomorphic_mac_verifier;
pub mod rlnc_relay_recoder;
pub mod rlnc_sliding_window_32;
pub mod rls_quartz_skew_owd_filter;
pub mod coupled_multipath_olia;
pub mod rlnc_systematic_banded;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_mtu_1280_invariant.rs"]
mod kani_mtu_1280_invariant;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_rlnc_1072b_simd_alignment.rs"]
mod kani_rlnc_1072b_simd_alignment;

pub use dcsctp_buffered_amount_coupler::{
    DCSCTP_LOW_THRESHOLD_BYTES, DCSCTP_MAX_BUFFER_BYTES, DcsctpBackpressureDecision,
    DcsctpBufferedAmountCoupler,
};
pub use ledbat_bbr_hybrid_pacer::{
    BBR_DRAIN_GAIN_Q8, BBR_STARTUP_GAIN_Q8, LEDBAT_TARGET_QUEUE_US, LedbatBbrHybridPacer,
    PacerMode, PacingSnapshot,
};
pub use multipath_esi_striper::{
    MULTIPATH_MAX_PATHS, MultipathEsiStriper, PathMetrics, StripedEsiAssignment, StriperError,
};
pub use raptorq_inactivation_decoder::{
    DecodePhaseStats, InactivationDecoderError, RaptorQInactivationDecoder,
};
pub use raptorq_rfc6330_gf256::{
    GF256_POLY, GF256_REDUCE_BYTE, RAPTORQ_MAX_OBJECT_K256_BYTES, RAPTORQ_MAX_OBJECT_K1024_BYTES,
    RAPTORQ_MAX_SBN_BLOCKS, RAPTORQ_SYMBOL_BYTES, RaptorQError, RaptorQObjectLayout,
    gf256_div, gf256_inv, gf256_mul, gf256_mul_acc_slice, gf256_mul_slice,
    raptorq_encode_repair_symbol, raptorq_lt_degree_and_indices, raptorq_plan_object,
    raptorq_prng_rand,
};
pub use rlnc_homomorphic_mac_verifier::{
    HM_MAC_KEY_LEN, HM_MAC_TAG_LEN, RLNC_BODY_BYTES, RLNC_CIPHERTEXT_BYTES, RLNC_COEFFS_BYTES,
    RlncMacError, compute_hm_mac_128, verify_hm_mac_128,
};
pub use rlnc_relay_recoder::{
    RecodeError, RecodePacketView, derive_recoding_weights, recode_rlnc_packets,
};
pub use rlnc_sliding_window_32::{
    RLNC_WINDOW_SIZE, RlncInsertOutcome, RlncSlidingWindow32, RlncWindowError,
};
pub use rls_quartz_skew_owd_filter::{
    NTP_JUMP_RESET_US, QUARTZ_MAX_SKEW_PPM, RLS_FORGETTING_LAMBDA, RLS_WINDOW_COUNT,
    RLS_WINDOW_DURATION_US, OwdFilterOutput, RlsQuartzSkewOwdFilter,
};

const _: () = {
    assert!(RAPTORQ_SYMBOL_BYTES == pm_abi::WIRE_MAX_PAYLOAD_BYTES);
    assert!(RAPTORQ_MAX_OBJECT_K1024_BYTES == 75_161_927_680);
    assert!(RAPTORQ_MAX_OBJECT_K256_BYTES == 18_790_481_920);
    assert!(RLNC_COEFFS_BYTES == pm_abi::RLNC_COEFFS_BYTES);
    assert!(HM_MAC_TAG_LEN == pm_abi::RLNC_HM_MAC_BYTES);
    assert!(RLNC_CIPHERTEXT_BYTES == pm_abi::RLNC_CIPHERTEXT_BYTES);
    assert!(RLNC_BODY_BYTES == pm_abi::WIRE_MAX_PAYLOAD_BYTES);
    assert!(DCSCTP_MAX_BUFFER_BYTES == 65_536);
    assert!(DCSCTP_LOW_THRESHOLD_BYTES == 16_384);
    assert!(RLS_WINDOW_COUNT == 10);
    assert!(RLS_WINDOW_DURATION_US == 6_000_000);
    assert!(NTP_JUMP_RESET_US == 500_000);
};

#[cfg(kani)]
#[path = "../proofs/kani_coupled_olia_bounds.rs"]
mod kani_coupled_olia_bounds;
