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

use alloc::vec;
use alloc::vec::Vec;

pub const GE_FIXED_K: usize = 64;
pub const GE_MIN_R: usize = 4;
pub const GE_MAX_R: usize = 64;
pub const GE_BPS_SCALE: u64 = 10_000;
const GE_BPS_SCALE_U32: u32 = 10_000;
pub const GE_MIN_P_BG_BPS: u32 = 500;
pub const GE_DEFAULT_EWMA_ALPHA_BPS: u32 = 2_500;

const _: () = {
    assert!(GE_FIXED_K == 64);
    assert!(GE_MIN_R == 4);
    assert!(GE_MAX_R == 64);
    assert!(GE_FIXED_K + GE_MIN_R == 68);
    assert!(GE_FIXED_K + GE_MAX_R == 128);
    assert!(GE_BPS_SCALE == GE_BPS_SCALE_U32 as u64);
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeFecError {
    InvalidShardCount,
    InsufficientShards,
    DuplicateShardIndex,
    InvalidShardIndex,
    MismatchedSymbolLength,
    SingularMatrix,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CauchyFecFrame {
    pub index: u8,
    pub payload: Vec<u8>,
}

#[must_use]
pub const fn isqrt_u128(n: u128) -> u64 {
    let mut rem = n;
    let mut res = 0u128;
    let mut bit = 1u128 << 126;
    while bit > rem {
        bit >>= 2;
    }
    while bit != 0 {
        if rem >= res + bit {
            rem -= res + bit;
            res = (res >> 1) + bit;
        } else {
            res >>= 1;
        }
        bit >>= 2;
    }
    res as u64
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GilbertElliottFecController {
    p_gb_bps: u32,
    p_bg_bps: u32,
    ewma_alpha_bps: u32,
    last_lost: bool,
    has_sample: bool,
}

impl Default for GilbertElliottFecController {
    fn default() -> Self {
        Self::new()
    }
}

impl GilbertElliottFecController {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            p_gb_bps: 0,
            p_bg_bps: 5_000,
            ewma_alpha_bps: GE_DEFAULT_EWMA_ALPHA_BPS,
            last_lost: false,
            has_sample: false,
        }
    }

    #[must_use]
    pub const fn with_params(p_gb_bps: u32, p_bg_bps: u32, ewma_alpha_bps: u32) -> Self {
        let clamped_gb = if p_gb_bps > GE_BPS_SCALE_U32 {
            GE_BPS_SCALE_U32
        } else {
            p_gb_bps
        };
        let clamped_bg = if p_bg_bps < GE_MIN_P_BG_BPS {
            GE_MIN_P_BG_BPS
        } else if p_bg_bps > GE_BPS_SCALE_U32 {
            GE_BPS_SCALE_U32
        } else {
            p_bg_bps
        };
        let clamped_alpha = if ewma_alpha_bps == 0 {
            1
        } else if ewma_alpha_bps > GE_BPS_SCALE_U32 {
            GE_BPS_SCALE_U32
        } else {
            ewma_alpha_bps
        };
        Self {
            p_gb_bps: clamped_gb,
            p_bg_bps: clamped_bg,
            ewma_alpha_bps: clamped_alpha,
            last_lost: false,
            has_sample: false,
        }
    }

    #[must_use]
    pub const fn p_gb_bps(&self) -> u32 {
        self.p_gb_bps
    }

    #[must_use]
    pub const fn p_bg_bps(&self) -> u32 {
        self.p_bg_bps
    }

    #[must_use]
    pub const fn ewma_alpha_bps(&self) -> u32 {
        self.ewma_alpha_bps
    }

    pub fn update_transition(&mut self, prev_lost: bool, cur_lost: bool) {
        let alpha = u64::from(self.ewma_alpha_bps);
        let one_m_alpha = GE_BPS_SCALE - alpha;
        let sample = if prev_lost {
            if cur_lost { 0u64 } else { GE_BPS_SCALE }
        } else if cur_lost {
            GE_BPS_SCALE
        } else {
            0u64
        };
        if prev_lost {
            let next = (one_m_alpha * u64::from(self.p_bg_bps) + alpha * sample) / GE_BPS_SCALE;
            let next_u32 = u32::try_from(next).unwrap_or(GE_BPS_SCALE_U32);
            self.p_bg_bps = next_u32.clamp(GE_MIN_P_BG_BPS, GE_BPS_SCALE_U32);
        } else {
            let next = (one_m_alpha * u64::from(self.p_gb_bps) + alpha * sample) / GE_BPS_SCALE;
            let next_u32 = u32::try_from(next).unwrap_or(GE_BPS_SCALE_U32);
            self.p_gb_bps = next_u32.min(GE_BPS_SCALE_U32);
        }
        self.last_lost = cur_lost;
        self.has_sample = true;
    }

    pub fn observe_packet_loss(&mut self, lost: bool) {
        if self.has_sample {
            self.update_transition(self.last_lost, lost);
        } else {
            self.last_lost = lost;
            self.has_sample = true;
        }
    }

    #[must_use]
    pub const fn stationary_bad_bps(p_gb_bps: u32, p_bg_bps: u32) -> u32 {
        let gb = if p_gb_bps > GE_BPS_SCALE_U32 {
            GE_BPS_SCALE
        } else {
            p_gb_bps as u64
        };
        let bg = if p_bg_bps < GE_MIN_P_BG_BPS {
            GE_MIN_P_BG_BPS as u64
        } else if p_bg_bps > GE_BPS_SCALE_U32 {
            GE_BPS_SCALE
        } else {
            p_bg_bps as u64
        };
        let denom = gb + bg;
        ((gb * GE_BPS_SCALE) / denom) as u32
    }

    #[must_use]
    pub const fn parity_for_rates(p_gb_bps: u32, p_bg_bps: u32) -> usize {
        let gb = if p_gb_bps > GE_BPS_SCALE_U32 {
            GE_BPS_SCALE as u128
        } else {
            p_gb_bps as u128
        };
        let bg = if p_bg_bps < GE_MIN_P_BG_BPS {
            GE_MIN_P_BG_BPS as u128
        } else if p_bg_bps > GE_BPS_SCALE_U32 {
            GE_BPS_SCALE as u128
        } else {
            p_bg_bps as u128
        };
        let denom = gb + bg;
        let pi_b = (gb * (GE_BPS_SCALE as u128)) / denom;
        let one_minus_pi_b = (GE_BPS_SCALE as u128) - pi_b;
        let mean_scaled = pi_b * (GE_FIXED_K as u128);
        let burst_num = (2 * GE_BPS_SCALE as u128) - denom;
        let var_scaled = ((GE_FIXED_K as u128) * pi_b * one_minus_pi_b * burst_num) / denom;
        let std_scaled = isqrt_u128(var_scaled) as u128;
        let total_scaled = mean_scaled + 4 * std_scaled;
        let raw_r_u128 = total_scaled.div_ceil(GE_BPS_SCALE as u128);
        if raw_r_u128 < GE_MIN_R as u128 {
            GE_MIN_R
        } else if raw_r_u128 > GE_MAX_R as u128 {
            GE_MAX_R
        } else {
            raw_r_u128 as usize
        }
    }

    #[must_use]
    pub const fn recommended_parity(&self) -> usize {
        Self::parity_for_rates(self.p_gb_bps, self.p_bg_bps)
    }

    #[must_use]
    pub const fn recommended_n(&self) -> usize {
        GE_FIXED_K + self.recommended_parity()
    }
}

#[inline]
const fn cauchy_coeff(parity_row: u8, col: u8) -> u8 {
    let x = parity_row;
    let y = 128u8.wrapping_add(col);
    gf256_inv(x ^ y)
}

pub fn cauchy_gf256_encode_systematic(
    source_symbols: &[Vec<u8>],
    parity_r: usize,
) -> Result<Vec<CauchyFecFrame>, GeFecError> {
    if source_symbols.len() != GE_FIXED_K || !(GE_MIN_R..=GE_MAX_R).contains(&parity_r) {
        return Err(GeFecError::InvalidShardCount);
    }
    let sym_len = source_symbols[0].len();
    for sym in source_symbols {
        if sym.len() != sym_len {
            return Err(GeFecError::MismatchedSymbolLength);
        }
    }
    let total_n = GE_FIXED_K + parity_r;
    let mut frames = Vec::with_capacity(total_n);
    for (i, sym) in source_symbols.iter().enumerate() {
        let index = u8::try_from(i).map_err(|_| GeFecError::InvalidShardIndex)?;
        frames.push(CauchyFecFrame {
            index,
            payload: sym.clone(),
        });
    }
    for r in 0..parity_r {
        let r_u8 = u8::try_from(r).map_err(|_| GeFecError::InvalidShardIndex)?;
        let mut parity = vec![0u8; sym_len];
        for (c, sym) in source_symbols.iter().enumerate() {
            let c_u8 = u8::try_from(c).map_err(|_| GeFecError::InvalidShardIndex)?;
            let w = cauchy_coeff(r_u8, c_u8);
            gf256_mul_acc_slice(&mut parity, sym, w);
        }
        let frame_index =
            u8::try_from(GE_FIXED_K + r).map_err(|_| GeFecError::InvalidShardIndex)?;
        frames.push(CauchyFecFrame {
            index: frame_index,
            payload: parity,
        });
    }
    Ok(frames)
}

pub fn cauchy_gf256_decode_systematic(
    received: &[CauchyFecFrame],
    total_n: usize,
) -> Result<Vec<Vec<u8>>, GeFecError> {
    if !(GE_FIXED_K + GE_MIN_R..=GE_FIXED_K + GE_MAX_R).contains(&total_n) {
        return Err(GeFecError::InvalidShardCount);
    }
    if received.len() < GE_FIXED_K {
        return Err(GeFecError::InsufficientShards);
    }
    let sym_len = received[0].payload.len();
    let mut seen = [false; 128];
    let mut mat = vec![[0u8; GE_FIXED_K]; GE_FIXED_K];
    let mut rhs = Vec::with_capacity(GE_FIXED_K);

    for frame in received.iter().take(GE_FIXED_K) {
        let idx = usize::from(frame.index);
        if idx >= total_n {
            return Err(GeFecError::InvalidShardIndex);
        }
        if seen[idx] {
            return Err(GeFecError::DuplicateShardIndex);
        }
        if frame.payload.len() != sym_len {
            return Err(GeFecError::MismatchedSymbolLength);
        }
        seen[idx] = true;
        let row = rhs.len();
        if idx < GE_FIXED_K {
            mat[row][idx] = 1;
        } else {
            let prow = u8::try_from(idx - GE_FIXED_K).map_err(|_| GeFecError::InvalidShardIndex)?;
            for col in 0..GE_FIXED_K {
                let col_u8 = u8::try_from(col).map_err(|_| GeFecError::InvalidShardIndex)?;
                mat[row][col] = cauchy_coeff(prow, col_u8);
            }
        }
        rhs.push(frame.payload.clone());
    }

    for pivot in 0..GE_FIXED_K {
        let mut p_row = pivot;
        while p_row < GE_FIXED_K && mat[p_row][pivot] == 0 {
            p_row += 1;
        }
        if p_row == GE_FIXED_K {
            return Err(GeFecError::SingularMatrix);
        }
        if p_row != pivot {
            mat.swap(pivot, p_row);
            rhs.swap(pivot, p_row);
        }
        let inv = gf256_inv(mat[pivot][pivot]);
        for col in 0..GE_FIXED_K {
            mat[pivot][col] = gf256_mul(mat[pivot][col], inv);
        }
        let mut scaled = vec![0u8; sym_len];
        gf256_mul_slice(&mut scaled, &rhs[pivot], inv);
        rhs[pivot] = scaled;

        let pivot_row_coeffs = mat[pivot];
        let pivot_rhs = rhs[pivot].clone();
        for other in 0..GE_FIXED_K {
            if other != pivot {
                let factor = mat[other][pivot];
                if factor != 0 {
                    for col in 0..GE_FIXED_K {
                        mat[other][col] ^= gf256_mul(factor, pivot_row_coeffs[col]);
                    }
                    gf256_mul_acc_slice(&mut rhs[other], &pivot_rhs, factor);
                }
            }
        }
    }

    Ok(rhs)
}

#[cfg(test)]
mod ge_fec_tests {
    use super::*;

    #[test]
    fn ge_clean_channel_yields_r4() {
        let ctrl = GilbertElliottFecController::new();
        assert_eq!(ctrl.recommended_parity(), GE_MIN_R);
        assert_eq!(ctrl.recommended_n(), 68);
        assert_eq!(GilbertElliottFecController::parity_for_rates(0, 500), 4);
        assert_eq!(GilbertElliottFecController::parity_for_rates(0, 10_000), 4);
    }

    #[test]
    fn ge_30pct_burst_loss_yields_high_parity() {
        let r_burst = GilbertElliottFecController::parity_for_rates(300, 700);
        assert!((36..=64).contains(&r_burst));
        assert_eq!(GilbertElliottFecController::stationary_bad_bps(300, 700), 3_000);
        let r_mid = GilbertElliottFecController::parity_for_rates(1_500, 3_500);
        assert!((36..=64).contains(&r_mid));
        let r_iid = GilbertElliottFecController::parity_for_rates(3_000, 7_000);
        assert!((30..=64).contains(&r_iid));
    }

    #[test]
    fn ge_30pct_burst_cauchy_gf256_100pct_recovery() -> Result<(), GeFecError> {
        let ctrl = GilbertElliottFecController::with_params(300, 700, GE_DEFAULT_EWMA_ALPHA_BPS);
        let r = ctrl.recommended_parity();
        assert!((36..=64).contains(&r));
        let total_n = ctrl.recommended_n();
        let mut source = Vec::with_capacity(GE_FIXED_K);
        for i in 0..GE_FIXED_K {
            let mut sym = vec![0u8; 64];
            for (b, slot) in sym.iter_mut().enumerate() {
                *slot = ((i * 37 + b * 13 + 7) & 0xFF) as u8;
            }
            source.push(sym);
        }
        let encoded = cauchy_gf256_encode_systematic(&source, r)?;
        assert_eq!(encoded.len(), total_n);
        let mut rx = Vec::new();
        for (idx, frame) in encoded.iter().enumerate() {
            if !(10..30).contains(&idx) {
                rx.push(frame.clone());
            }
        }
        let recovered = cauchy_gf256_decode_systematic(&rx, total_n)?;
        assert_eq!(recovered, source);
        Ok(())
    }

    #[test]
    fn ge_extreme_clamping_zero_div_safe() {
        let ctrl_zero = GilbertElliottFecController::with_params(0, 0, 0);
        assert_eq!(ctrl_zero.p_bg_bps(), GE_MIN_P_BG_BPS);
        assert_eq!(ctrl_zero.ewma_alpha_bps(), 1);
        assert_eq!(ctrl_zero.recommended_parity(), GE_MIN_R);
        let ctrl_max = GilbertElliottFecController::with_params(u32::MAX, u32::MAX, u32::MAX);
        assert_eq!(ctrl_max.p_gb_bps(), GE_BPS_SCALE as u32);
        assert_eq!(ctrl_max.p_bg_bps(), GE_BPS_SCALE as u32);
        assert_eq!(ctrl_max.ewma_alpha_bps(), GE_BPS_SCALE as u32);
        let r_max = ctrl_max.recommended_parity();
        assert!((GE_MIN_R..=GE_MAX_R).contains(&r_max));
        assert_eq!(GilbertElliottFecController::stationary_bad_bps(0, 0), 0);
        assert_eq!(GilbertElliottFecController::stationary_bad_bps(10_000, 0), 9_523);
    }

    #[test]
    fn isqrt_u128_exact_boundaries_and_max() {
        const {
            assert!(isqrt_u128(0) == 0);
            assert!(isqrt_u128(1) == 1);
            assert!(isqrt_u128(3) == 1);
            assert!(isqrt_u128(4) == 2);
            assert!(isqrt_u128(15) == 3);
            assert!(isqrt_u128(16) == 4);
            assert!(isqrt_u128(u128::MAX) == u64::MAX);
        }
        let max_sq = (u64::MAX as u128) * (u64::MAX as u128);
        assert_eq!(isqrt_u128(max_sq), u64::MAX);
        assert_eq!(isqrt_u128(max_sq - 1), u64::MAX - 1);
        for k in [10u64, 1_000, 1_000_000, 1_000_000_000, 1u64 << 40] {
            let sq = (k as u128) * (k as u128);
            assert_eq!(isqrt_u128(sq), k);
            assert_eq!(isqrt_u128(sq + 1), k);
            assert_eq!(isqrt_u128(sq - 1), k - 1);
        }
    }

    #[test]
    fn ge_ewma_monotonicity_under_loss_and_recovery() {
        let mut ctrl = GilbertElliottFecController::with_params(0, 5_000, 2_000);
        ctrl.observe_packet_loss(false);
        let p0 = ctrl.p_gb_bps();
        ctrl.observe_packet_loss(true);
        let p1 = ctrl.p_gb_bps();
        assert!(p1 > p0);
        ctrl.observe_packet_loss(true);
        let bg_after_burst = ctrl.p_bg_bps();
        assert!(bg_after_burst < 5_000);
        for _ in 0..8 {
            ctrl.observe_packet_loss(false);
        }
        assert!(ctrl.p_gb_bps() <= p1);
        assert!(ctrl.p_bg_bps() >= bg_after_burst);
    }

    #[test]
    fn ge_cauchy_rejects_insufficient_and_duplicate_shards() -> Result<(), GeFecError> {
        let source = vec![vec![0x5Au8; 16]; GE_FIXED_K];
        let encoded = cauchy_gf256_encode_systematic(&source, 4)?;
        assert_eq!(
            cauchy_gf256_decode_systematic(&encoded[..63], 68),
            Err(GeFecError::InsufficientShards)
        );
        let mut dup = encoded[..64].to_vec();
        dup[63] = dup[0].clone();
        assert_eq!(
            cauchy_gf256_decode_systematic(&dup, 68),
            Err(GeFecError::DuplicateShardIndex)
        );
        Ok(())
    }

    #[test]
    fn ge_cauchy_rejects_invalid_counts_and_lengths() {
        let bad_k = vec![vec![0u8; 8]; 10];
        assert_eq!(
            cauchy_gf256_encode_systematic(&bad_k, 4),
            Err(GeFecError::InvalidShardCount)
        );
        let good_k = vec![vec![0u8; 8]; GE_FIXED_K];
        assert_eq!(
            cauchy_gf256_encode_systematic(&good_k, 3),
            Err(GeFecError::InvalidShardCount)
        );
        assert_eq!(
            cauchy_gf256_encode_systematic(&good_k, 65),
            Err(GeFecError::InvalidShardCount)
        );
        let mut mismatch = good_k;
        mismatch[5].push(1);
        assert_eq!(
            cauchy_gf256_encode_systematic(&mismatch, 4),
            Err(GeFecError::MismatchedSymbolLength)
        );
    }

    #[test]
    fn ge_cauchy_parity_only_recovery_with_max_r64() -> Result<(), GeFecError> {
        let mut source = Vec::with_capacity(GE_FIXED_K);
        for i in 0..GE_FIXED_K {
            source.push(vec![(i as u8).wrapping_mul(11).wrapping_add(3); 32]);
        }
        let encoded = cauchy_gf256_encode_systematic(&source, GE_MAX_R)?;
        let parity_only = &encoded[GE_FIXED_K..GE_FIXED_K + GE_MAX_R];
        let recovered = cauchy_gf256_decode_systematic(parity_only, 128)?;
        assert_eq!(recovered, source);
        Ok(())
    }

    #[test]
    fn ge_cauchy_rejects_oob_shard_index() {
        let mut rx = Vec::with_capacity(GE_FIXED_K);
        for i in 0..GE_FIXED_K {
            rx.push(CauchyFecFrame {
                index: if i == 63 { 68 } else { i as u8 },
                payload: vec![0u8; 8],
            });
        }
        assert_eq!(
            cauchy_gf256_decode_systematic(&rx, 68),
            Err(GeFecError::InvalidShardIndex)
        );
    }

    #[test]
    fn ge_cauchy_1bit_frame_tamper_does_not_match_source() -> Result<(), GeFecError> {
        let ctrl = GilbertElliottFecController::with_params(300, 700, GE_DEFAULT_EWMA_ALPHA_BPS);
        let r = ctrl.recommended_parity();
        let total_n = ctrl.recommended_n();
        let mut source = Vec::with_capacity(GE_FIXED_K);
        for i in 0..GE_FIXED_K {
            let mut sym = vec![0u8; 64];
            for (b, slot) in sym.iter_mut().enumerate() {
                *slot = ((i * 29 + b * 17 + 5) & 0xFF) as u8;
            }
            source.push(sym);
        }
        let encoded = cauchy_gf256_encode_systematic(&source, r)?;
        let mut rx = Vec::with_capacity(GE_FIXED_K);
        for (idx, frame) in encoded.iter().enumerate() {
            if !(10..10 + r).contains(&idx) {
                rx.push(frame.clone());
            }
        }
        assert_eq!(rx.len(), GE_FIXED_K);
        assert_eq!(cauchy_gf256_decode_systematic(&rx, total_n)?, source);

        let mut sys_bad = rx.clone();
        sys_bad[0].payload[0] ^= 0x01;
        assert_ne!(cauchy_gf256_decode_systematic(&sys_bad, total_n)?, source);

        let mut parity_bad = rx;
        parity_bad[GE_FIXED_K - 1].payload[15] ^= 0x01;
        assert_ne!(cauchy_gf256_decode_systematic(&parity_bad, total_n)?, source);
        Ok(())
    }
}
