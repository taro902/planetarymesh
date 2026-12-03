#![no_std]

extern crate alloc;

pub mod garner_mrc_converter;
pub mod golomb_rice_rans_4way;
pub mod int4_int8_packer;
pub mod minami_ozaki_slicer;
pub mod q824_remez_transcendental;
pub mod rns_crt_8primes;
pub mod subnormal_ftz_nan;
pub mod three_bin_superaccum;
pub mod topk_ef21_residual;
pub mod adaptive_rns_4_5;
pub mod fwht_e8_ef21_compressor;
pub mod online_flash_attention_q824;
pub mod ozaki_triangular_certified;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_garner_sign_exactness.rs"]
mod kani_garner_sign_exactness;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_minami_ozaki_residual_exact.rs"]
mod kani_minami_ozaki_residual_exact;

pub use garner_mrc_converter::{
    GARNER_HALF_THRESHOLDS, GARNER_INVERSES, GARNER_PREFIX_PRODUCTS,
    GARNER_PREFIX_PRODUCTS_MOD_P61, GarnerError, GarnerOutput, M4, M8, M8_HALF, M8_MOD_P61,
    MERSENNE_P61, PRIME_COUNT, PRIMES_8, compute_mixed_radix_digits, encode_i64_residues,
    is_negative_from_digits, mersenne61_add, mersenne61_mul, mersenne61_reduce_u64, mersenne61_sub,
    reconstruct_signed,
};
pub use golomb_rice_rans_4way::{
    CodecError, RANS_LANES, RANS_LOWER_BOUND, RANS_PROB_BITS, RANS_PROB_SCALE, RICE_MAX_K,
    RansFreqTable, estimate_rice_k, golomb_rice_decode, golomb_rice_encode, rans4_decode,
    rans4_encode,
};
pub use int4_int8_packer::{
    GROUP_SIZE_32, GROUP_SIZE_64, GROUP_SIZE_128, GROUP_SIZE_256, Int4GroupHeader, Int8GroupHeader,
    PackError, pack_int4_asymmetric_u32, pack_int4_symmetric_u32, pack_int8_symmetric_u32,
    unpack_int4_asymmetric_u32, unpack_int4_symmetric_u32, unpack_int8_symmetric_u32,
};
pub use minami_ozaki_slicer::{
    OZAKI_FMA_TILE_K, OZAKI_MAX_DIGIT, OZAKI_MAX_TILE_SUM, OZAKI_MIN_ANCHOR_EXP,
    OZAKI_SLICES_EXACT_F32, OzakiError, OzakiSliceStep, extract_slice_step,
    ozaki_decompose_f32_exact, ozaki_dot_tile_exact_i32, ozaki_extract_slice_vector,
};
pub use q824_remez_transcendental::{
    Q824_ONE, Q824_SHIFT, exp_f32_det, exp2_frac_q824, gelu_f32_det, gelu_q824, ln_f32_det,
    log2_f32_det, mul_q824, sigmoid_f32_det, sigmoid_q824, silu_f32_det, softmax_det, tanh_f32_det,
    tanh_q824,
};
pub use rns_crt_8primes::{
    CenteredResidues8, RNS_CENTERED_MAX_ABS, RNS_FMA_TILE_K, RNS_MAX_MANTISSA_ABS,
    RNS_MAX_TILE_SUM, RNS_SPLIT_K_MAX, RnsError, RnsResidues8, rns_dot_split_k,
    rns_dot_tile_fp32_exact, split_k_pass_count,
};
pub use subnormal_ftz_nan::{
    CANONICAL_NAN_BITS, CANONICAL_ZERO_BITS, ExactDyadicF32, F32_EXP_BIAS, FloatClassError,
    NEG_INF_BITS, POS_INF_BITS, dyadic_i64_to_f32, extract_exact_dyadic, f32_abs_bits,
    f32_pow2_normal, f32_to_q824_sat, f32_total_order_key, ftz_canonical_bits, ftz_canonical_f32,
    is_finite_normal_or_zero, is_subnormal_bits, q824_to_f32, sanitize_slice_in_place,
};
pub use three_bin_superaccum::{
    SUPERACCUM_BIN_RADIX_BITS, SUPERACCUM_PRECISION_BITS, SuperAccum3Bin,
    deterministic_sum_f32,
};
pub use topk_ef21_residual::{
    TopKError, TopKQuantizedSummary, ef_residual_step, ef21_step, quantize_symmetric_i8,
    select_topk_ascending_indices,
};

const _: () = {
    assert!(CANONICAL_NAN_BITS == pm_abi::CANONICAL_NAN_F32_BITS);
    assert!(RNS_FMA_TILE_K == 1_024);
    assert!(RNS_MAX_TILE_SUM == 16_000_000);
    assert!(RNS_MAX_TILE_SUM < (1u64 << 24));
    assert!(RNS_SPLIT_K_MAX == 8_192);
    assert!((RNS_SPLIT_K_MAX as u128) * (1u128 << 48) < (M8_HALF as u128));
    assert!(OZAKI_FMA_TILE_K == 256);
    assert!(OZAKI_MAX_TILE_SUM == 4_129_024);
    assert!(OZAKI_MAX_TILE_SUM < (1u64 << 22));
    assert!(Q824_ONE == (1i32 << 24));
};

#[cfg(kani)]
#[path = "../proofs/kani_rns4_rns5_e8_bounds.rs"]
mod kani_rns4_rns5_e8_bounds;
