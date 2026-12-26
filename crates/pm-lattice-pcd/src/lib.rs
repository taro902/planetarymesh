#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod ajtai_ring_commit;
pub mod latticefold_16ary;
pub mod wire_lattice_pcd;

use alloc::vec::Vec;

pub const SAB_TOTAL_BYTES: usize = pm_abi::SAB_TOTAL_BYTES;
pub const SAB_CACHE_LINE_BYTES: usize = pm_abi::CACHE_LINE_BYTES;
pub const SAB_CL23_BYTE_OFFSET: usize = 2_944;
pub const SAB_CL23_I32_BASE: usize = 736;
pub const SAB_CL23_I32_WORDS: usize = 32;
pub const SAB_CL23_MAGIC: u32 = 0x504D_4C46;
pub const SAB_CL23_VERSION: u32 = 1;

pub const WIRE_HEADER_BYTES: usize = pm_abi::WIRE_HEADER_BYTES;
pub const WIRE_MAX_PAYLOAD_BYTES: usize = pm_abi::WIRE_MAX_PAYLOAD_BYTES;
pub const WIRE_MAX_FRAME_BYTES: usize = pm_abi::WIRE_MAX_PACKET_BYTES;
pub const IPV6_MIN_MTU_BYTES: usize = pm_abi::WIRE_IPV6_MIN_MTU_BYTES;
pub const WIRE_KIND_CONSENSUS_PROOF: u8 = 10;
pub const WIRE_SUBKIND_LATTICEFOLD_PCD: u8 = 0x05;

pub const RING_Q: u32 = 3_329;
pub const RING_N: usize = 256;
pub const AJTAI_ROWS: usize = 4;
pub const AJTAI_COLS: usize = 8;
pub const DECOMP_BASIS_B: u32 = 16;
pub const DECOMP_DIGITS: usize = 3;
pub const FOLD_ARITY_16: usize = 16;
pub const LEAVES_DEPTH_4: u64 = 65_536;
pub const LEAVES_DEPTH_5: u64 = 1_048_576;
pub const GAIN_VS_4ARY_D4: u64 = 256;
pub const GAIN_VS_4ARY_D5: u64 = 1_024;

pub const BALANCED_BASE16_DIGITS: usize = 4;
pub const BALANCED_BASE16_MIN_DIGIT: i8 = -8;
pub const BALANCED_BASE16_MAX_DIGIT: i8 = 7;
pub const BALANCED_BASE16_NORM_RESET: i32 = 8;
pub const FOLD_CHALLENGE_L1_MAX: u32 = 16;
pub const FOLD_RAW_NORM_SLACK_MAX: i32 = 2_048;
pub const BALANCED_BASE16_HARD_CAP: i32 = 16_383;
pub const LATTICEFOLD_TREE_DEPTH: usize = 5;

const _: () = {
    assert!(SAB_TOTAL_BYTES == 5_115_904);
    assert!(SAB_CACHE_LINE_BYTES == 128);
    assert!(SAB_CL23_BYTE_OFFSET == 23 * SAB_CACHE_LINE_BYTES);
    assert!(SAB_CL23_I32_BASE * 4 == SAB_CL23_BYTE_OFFSET);
    assert!(WIRE_HEADER_BYTES == 32);
    assert!(WIRE_MAX_PAYLOAD_BYTES == 1_120);
    assert!(WIRE_MAX_FRAME_BYTES == 1_152);
    assert!(WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES);
    assert!(DECOMP_BASIS_B * DECOMP_BASIS_B * DECOMP_BASIS_B > RING_Q);
    assert!(BALANCED_BASE16_HARD_CAP == (1i32 << 14) - 1);
    assert!(FOLD_RAW_NORM_SLACK_MAX < BALANCED_BASE16_HARD_CAP);
    assert!(LEAVES_DEPTH_5 == 1_048_576);
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatticePcdError {
    NonCanonicalCoeff,
    NormBoundExceeded,
    InvalidDecomposition,
    InvalidDagInterval,
    InvalidDepth,
    InvalidChildCount,
    FoldCommitmentMismatch,
    FoldProofInvalid,
    PayloadExceedsMtu,
    InvalidWireHeader,
    InvalidTelemetrySlice,
    TelemetryMagicMismatch,
    TelemetryChecksumMismatch,
    ArithmeticOverflow,
}

#[inline]
pub fn balanced_base16_decomp(val: i32) -> Result<[i8; BALANCED_BASE16_DIGITS], LatticePcdError> {
    if !(-BALANCED_BASE16_HARD_CAP..=BALANCED_BASE16_HARD_CAP).contains(&val) {
        return Err(LatticePcdError::NormBoundExceeded);
    }
    let mut v = val;
    let mut digits = [0i8; BALANCED_BASE16_DIGITS];
    for slot in &mut digits {
        let rem = v.rem_euclid(16);
        let d = if rem >= 8 { rem - 16 } else { rem };
        *slot = i8::try_from(d).map_err(|_| LatticePcdError::InvalidDecomposition)?;
        v = (v - d) / 16;
    }
    if v != 0 {
        return Err(LatticePcdError::InvalidDecomposition);
    }
    Ok(digits)
}

#[inline]
pub fn balanced_base16_recompose(
    digits: [i8; BALANCED_BASE16_DIGITS],
) -> Result<i32, LatticePcdError> {
    for &d in &digits {
        if !(BALANCED_BASE16_MIN_DIGIT..=BALANCED_BASE16_MAX_DIGIT).contains(&d) {
            return Err(LatticePcdError::InvalidDecomposition);
        }
    }
    let acc = i32::from(digits[0])
        + i32::from(digits[1]) * 16
        + i32::from(digits[2]) * 256
        + i32::from(digits[3]) * 4_096;
    if !(-BALANCED_BASE16_HARD_CAP..=BALANCED_BASE16_HARD_CAP).contains(&acc) {
        return Err(LatticePcdError::NormBoundExceeded);
    }
    Ok(acc)
}

#[inline]
pub fn check_raw_norm_envelope(val: i64, slack_limit: i32) -> Result<i32, LatticePcdError> {
    if !(0..=BALANCED_BASE16_HARD_CAP).contains(&slack_limit) {
        return Err(LatticePcdError::NormBoundExceeded);
    }
    let hard_cap_u64 = u64::try_from(BALANCED_BASE16_HARD_CAP)
        .map_err(|_| LatticePcdError::NormBoundExceeded)?;
    let slack_u64 = u64::try_from(slack_limit).map_err(|_| LatticePcdError::NormBoundExceeded)?;
    let mag = val.unsigned_abs();
    if mag >= hard_cap_u64 {
        return Err(LatticePcdError::NormBoundExceeded);
    }
    if mag > slack_u64 {
        return Err(LatticePcdError::NormBoundExceeded);
    }
    i32::try_from(val).map_err(|_| LatticePcdError::NormBoundExceeded)
}

#[inline]
pub fn validate_sparse_challenge_l1(
    challenges: &[i8; FOLD_ARITY_16],
    l1_limit: u32,
) -> Result<u32, LatticePcdError> {
    let mut l1 = 0u32;
    for &c in challenges {
        let mag = i32::from(c).unsigned_abs();
        l1 = l1
            .checked_add(mag)
            .ok_or(LatticePcdError::ArithmeticOverflow)?;
    }
    if l1 > l1_limit {
        return Err(LatticePcdError::NormBoundExceeded);
    }
    Ok(l1)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldBatch16LevelResult {
    pub level: u32,
    pub raw_witness: Vec<i32>,
    pub raw_linf_norm: i32,
    pub digits: Vec<[i8; BALANCED_BASE16_DIGITS]>,
    pub reset_linf_norm: i32,
    pub challenge_l1_norm: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldBatch16Aggregator {
    pub max_depth: u32,
    pub current_level: u32,
    pub norm_slack_limit: i32,
    pub hard_cap: i32,
    pub challenge_l1_limit: u32,
    pub total_leaves: u64,
    pub level_raw_norms: [i32; LATTICEFOLD_TREE_DEPTH],
    pub level_reset_norms: [i32; LATTICEFOLD_TREE_DEPTH],
}

impl FoldBatch16Aggregator {
    pub const fn new_depth5() -> Self {
        Self {
            max_depth: LATTICEFOLD_TREE_DEPTH as u32,
            current_level: 0,
            norm_slack_limit: FOLD_RAW_NORM_SLACK_MAX,
            hard_cap: BALANCED_BASE16_HARD_CAP,
            challenge_l1_limit: FOLD_CHALLENGE_L1_MAX,
            total_leaves: LEAVES_DEPTH_5,
            level_raw_norms: [0i32; LATTICEFOLD_TREE_DEPTH],
            level_reset_norms: [0i32; LATTICEFOLD_TREE_DEPTH],
        }
    }

    pub const fn with_slack_limit(norm_slack_limit: i32) -> Result<Self, LatticePcdError> {
        if norm_slack_limit < 0 || norm_slack_limit > BALANCED_BASE16_HARD_CAP {
            return Err(LatticePcdError::NormBoundExceeded);
        }
        Ok(Self {
            norm_slack_limit,
            ..Self::new_depth5()
        })
    }

    pub const fn is_complete(&self) -> bool {
        self.current_level == self.max_depth
    }

    pub fn fold_level(
        &mut self,
        challenges: &[i8; FOLD_ARITY_16],
        children: &[&[i32]; FOLD_ARITY_16],
    ) -> Result<FoldBatch16LevelResult, LatticePcdError> {
        let max_depth_cap = u32::try_from(LATTICEFOLD_TREE_DEPTH)
            .map_err(|_| LatticePcdError::InvalidDepth)?;
        if self.max_depth > max_depth_cap || self.current_level >= self.max_depth {
            return Err(LatticePcdError::InvalidDepth);
        }
        let hard_cap_u32 = u32::try_from(self.hard_cap)
            .map_err(|_| LatticePcdError::NormBoundExceeded)?;
        let challenge_l1_norm = validate_sparse_challenge_l1(challenges, self.challenge_l1_limit)?;
        let dim = children[0].len();
        if dim == 0 {
            return Err(LatticePcdError::InvalidDecomposition);
        }
        for child in children {
            if child.len() != dim {
                return Err(LatticePcdError::InvalidDecomposition);
            }
            for &coord in *child {
                if coord.unsigned_abs() >= hard_cap_u32 {
                    return Err(LatticePcdError::NormBoundExceeded);
                }
            }
        }

        let mut raw_witness = Vec::with_capacity(dim);
        let mut digits = Vec::with_capacity(dim);
        let mut raw_linf_norm = 0i32;
        let mut reset_linf_norm = 0i32;

        for j in 0..dim {
            let mut acc = 0i64;
            for i in 0..FOLD_ARITY_16 {
                let term = i64::from(challenges[i])
                    .checked_mul(i64::from(children[i][j]))
                    .ok_or(LatticePcdError::ArithmeticOverflow)?;
                acc = acc
                    .checked_add(term)
                    .ok_or(LatticePcdError::ArithmeticOverflow)?;
            }
            let raw = check_raw_norm_envelope(acc, self.norm_slack_limit)?;
            let mag = raw.abs();
            if mag > raw_linf_norm {
                raw_linf_norm = mag;
            }
            let d = balanced_base16_decomp(raw)?;
            for &dk in &d {
                let dmag = i32::from(dk).abs();
                if dmag > reset_linf_norm {
                    reset_linf_norm = dmag;
                }
            }
            if reset_linf_norm > BALANCED_BASE16_NORM_RESET {
                return Err(LatticePcdError::NormBoundExceeded);
            }
            raw_witness.push(raw);
            digits.push(d);
        }

        let level = self.current_level;
        let level_idx = usize::try_from(level).map_err(|_| LatticePcdError::InvalidDepth)?;
        let raw_slot = self
            .level_raw_norms
            .get_mut(level_idx)
            .ok_or(LatticePcdError::InvalidDepth)?;
        *raw_slot = raw_linf_norm;
        let reset_slot = self
            .level_reset_norms
            .get_mut(level_idx)
            .ok_or(LatticePcdError::InvalidDepth)?;
        *reset_slot = reset_linf_norm;
        self.current_level += 1;

        Ok(FoldBatch16LevelResult {
            level,
            raw_witness,
            raw_linf_norm,
            digits,
            reset_linf_norm,
            challenge_l1_norm,
        })
    }

    pub fn recompose_level_digits(
        digits: &[[i8; BALANCED_BASE16_DIGITS]],
    ) -> Result<Vec<i32>, LatticePcdError> {
        let mut out = Vec::with_capacity(digits.len());
        for &d in digits {
            out.push(balanced_base16_recompose(d)?);
        }
        Ok(out)
    }

    pub fn next_digit_plane(
        digits: &[[i8; BALANCED_BASE16_DIGITS]],
        plane: usize,
    ) -> Result<Vec<i32>, LatticePcdError> {
        if plane >= BALANCED_BASE16_DIGITS {
            return Err(LatticePcdError::InvalidDecomposition);
        }
        let mut out = Vec::with_capacity(digits.len());
        for d in digits {
            let v = d[plane];
            if !(BALANCED_BASE16_MIN_DIGIT..=BALANCED_BASE16_MAX_DIGIT).contains(&v) {
                return Err(LatticePcdError::InvalidDecomposition);
            }
            out.push(i32::from(v));
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SabCl23Telemetry {
    pub fused_pipeline_stages: u32,
    pub fused_dispatch_count: u32,
    pub launch_reduction_bps: u32,
    pub megakernel_shmem_bytes: u32,
    pub megakernel_wg_size: u32,
    pub coop_tile_m: u32,
    pub coop_tile_n: u32,
    pub coop_tile_k: u32,
    pub xor_swizzle_banks: u32,
    pub ring_q: u32,
    pub ring_n: u32,
    pub ajtai_rows: u32,
    pub ajtai_cols: u32,
    pub fold_arity: u32,
    pub leaves_depth_4: u32,
    pub gain_vs_4ary_d4: u32,
    pub last_wire_frame_bytes: u32,
    pub wire_kind: u32,
    pub wire_subkind: u32,
    pub epoch_id: u32,
}

impl SabCl23Telemetry {
    pub fn fnv1a_words(words: &[i32]) -> u32 {
        let mut hash: u32 = 0x811C_9DC5;
        for &w in words {
            for b in w.to_le_bytes() {
                hash ^= u32::from(b);
                hash = hash.wrapping_mul(0x0100_0193);
            }
        }
        hash
    }

    pub fn encode_to_cl23(&self, cl23: &mut [i32]) -> Result<(), LatticePcdError> {
        if cl23.len() < SAB_CL23_I32_WORDS {
            return Err(LatticePcdError::InvalidTelemetrySlice);
        }
        cl23[0] = SAB_CL23_MAGIC as i32;
        cl23[1] = SAB_CL23_VERSION as i32;
        cl23[2] = self.fused_pipeline_stages as i32;
        cl23[3] = self.fused_dispatch_count as i32;
        cl23[4] = self.launch_reduction_bps as i32;
        cl23[5] = self.megakernel_shmem_bytes as i32;
        cl23[6] = self.megakernel_wg_size as i32;
        cl23[7] = self.coop_tile_m as i32;
        cl23[8] = self.coop_tile_n as i32;
        cl23[9] = self.coop_tile_k as i32;
        cl23[10] = self.xor_swizzle_banks as i32;
        cl23[11] = self.ring_q as i32;
        cl23[12] = self.ring_n as i32;
        cl23[13] = self.ajtai_rows as i32;
        cl23[14] = self.ajtai_cols as i32;
        cl23[15] = self.fold_arity as i32;
        cl23[16] = self.leaves_depth_4 as i32;
        cl23[17] = self.gain_vs_4ary_d4 as i32;
        cl23[18] = self.last_wire_frame_bytes as i32;
        cl23[19] = self.wire_kind as i32;
        cl23[20] = self.wire_subkind as i32;
        cl23[21] = self.epoch_id as i32;
        let checksum = Self::fnv1a_words(&cl23[0..22]);
        cl23[22] = checksum as i32;
        for slot in &mut cl23[23..SAB_CL23_I32_WORDS] {
            *slot = 0;
        }
        Ok(())
    }

    pub fn decode_from_cl23(cl23: &[i32]) -> Result<Self, LatticePcdError> {
        if cl23.len() < SAB_CL23_I32_WORDS {
            return Err(LatticePcdError::InvalidTelemetrySlice);
        }
        if (cl23[0] as u32) != SAB_CL23_MAGIC || (cl23[1] as u32) != SAB_CL23_VERSION {
            return Err(LatticePcdError::TelemetryMagicMismatch);
        }
        if (cl23[22] as u32) != Self::fnv1a_words(&cl23[0..22]) {
            return Err(LatticePcdError::TelemetryChecksumMismatch);
        }
        Ok(Self {
            fused_pipeline_stages: cl23[2] as u32,
            fused_dispatch_count: cl23[3] as u32,
            launch_reduction_bps: cl23[4] as u32,
            megakernel_shmem_bytes: cl23[5] as u32,
            megakernel_wg_size: cl23[6] as u32,
            coop_tile_m: cl23[7] as u32,
            coop_tile_n: cl23[8] as u32,
            coop_tile_k: cl23[9] as u32,
            xor_swizzle_banks: cl23[10] as u32,
            ring_q: cl23[11] as u32,
            ring_n: cl23[12] as u32,
            ajtai_rows: cl23[13] as u32,
            ajtai_cols: cl23[14] as u32,
            fold_arity: cl23[15] as u32,
            leaves_depth_4: cl23[16] as u32,
            gain_vs_4ary_d4: cl23[17] as u32,
            last_wire_frame_bytes: cl23[18] as u32,
            wire_kind: cl23[19] as u32,
            wire_subkind: cl23[20] as u32,
            epoch_id: cl23[21] as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn sab_cl23_alignment_and_roundtrip() -> Result<(), LatticePcdError> {
        const {
            assert!(SAB_CL23_BYTE_OFFSET == 2_944);
            assert!(SAB_CL23_I32_BASE == 736);
            assert!(SAB_CL23_I32_WORDS == 32);
            assert!(SAB_CL23_MAGIC == 0x504D_4C46);
            assert!(WIRE_KIND_CONSENSUS_PROOF == 10);
            assert!(WIRE_SUBKIND_LATTICEFOLD_PCD == 0x05);
            assert!(WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES);
        }
        assert!(SAB_CL23_BYTE_OFFSET.is_multiple_of(SAB_CACHE_LINE_BYTES));

        let sample = SabCl23Telemetry {
            fused_pipeline_stages: 5,
            fused_dispatch_count: 1,
            launch_reduction_bps: 8_000,
            megakernel_shmem_bytes: 6_468,
            megakernel_wg_size: 128,
            coop_tile_m: 16,
            coop_tile_n: 16,
            coop_tile_k: 32,
            xor_swizzle_banks: 8,
            ring_q: RING_Q,
            ring_n: RING_N as u32,
            ajtai_rows: AJTAI_ROWS as u32,
            ajtai_cols: AJTAI_COLS as u32,
            fold_arity: FOLD_ARITY_16 as u32,
            leaves_depth_4: LEAVES_DEPTH_4 as u32,
            gain_vs_4ary_d4: GAIN_VS_4ARY_D4 as u32,
            last_wire_frame_bytes: 168,
            wire_kind: u32::from(WIRE_KIND_CONSENSUS_PROOF),
            wire_subkind: u32::from(WIRE_SUBKIND_LATTICEFOLD_PCD),
            epoch_id: 46,
        };
        let mut buf = [0i32; SAB_CL23_I32_WORDS];
        sample.encode_to_cl23(&mut buf)?;
        assert_eq!(buf[0] as u32, SAB_CL23_MAGIC);
        assert_eq!(buf[1] as u32, SAB_CL23_VERSION);
        for &w in &buf[23..SAB_CL23_I32_WORDS] {
            assert_eq!(w, 0);
        }
        let decoded = SabCl23Telemetry::decode_from_cl23(&buf)?;
        assert_eq!(sample, decoded);

        buf[22] ^= 1;
        assert_eq!(
            SabCl23Telemetry::decode_from_cl23(&buf),
            Err(LatticePcdError::TelemetryChecksumMismatch)
        );
        Ok(())
    }

    #[test]
    fn balanced_base16_boundary_roundtrips() -> Result<(), LatticePcdError> {
        let edges = [-16_383, -2_048, -9, -8, -1, 0, 1, 7, 8, 2_048, 16_383];
        for &v in &edges {
            let digits = balanced_base16_decomp(v)?;
            for &d in &digits {
                assert!((-8..=7).contains(&d));
            }
            assert_eq!(balanced_base16_recompose(digits)?, v);
        }
        assert_eq!(balanced_base16_decomp(8)?, [-8, 1, 0, 0]);
        assert_eq!(balanced_base16_decomp(-8)?, [-8, 0, 0, 0]);
        assert_eq!(balanced_base16_decomp(-9)?, [7, -1, 0, 0]);
        assert_eq!(balanced_base16_decomp(16_383)?, [-1, 0, 0, 4]);
        assert_eq!(balanced_base16_decomp(-16_383)?, [1, 0, 0, -4]);
        Ok(())
    }

    #[test]
    fn balanced_base16_exhaustive_full_domain() -> Result<(), LatticePcdError> {
        for v in -BALANCED_BASE16_HARD_CAP..=BALANCED_BASE16_HARD_CAP {
            let d = balanced_base16_decomp(v)?;
            for &dk in &d {
                assert!((-8..=7).contains(&dk));
            }
            assert_eq!(balanced_base16_recompose(d)?, v);
        }
        Ok(())
    }

    #[test]
    fn balanced_base16_rejects_out_of_range_and_bad_digits() {
        assert_eq!(
            balanced_base16_decomp(16_384),
            Err(LatticePcdError::NormBoundExceeded)
        );
        assert_eq!(
            balanced_base16_decomp(-16_384),
            Err(LatticePcdError::NormBoundExceeded)
        );
        assert_eq!(
            balanced_base16_decomp(i32::MAX),
            Err(LatticePcdError::NormBoundExceeded)
        );
        assert_eq!(
            balanced_base16_decomp(i32::MIN),
            Err(LatticePcdError::NormBoundExceeded)
        );
        assert_eq!(
            balanced_base16_recompose([8, 0, 0, 0]),
            Err(LatticePcdError::InvalidDecomposition)
        );
        assert_eq!(
            balanced_base16_recompose([-9, 0, 0, 0]),
            Err(LatticePcdError::InvalidDecomposition)
        );
        assert_eq!(
            balanced_base16_recompose([0, 0, 0, 4]),
            Err(LatticePcdError::NormBoundExceeded)
        );
        assert_eq!(
            balanced_base16_recompose([0, 0, 0, -4]),
            Err(LatticePcdError::NormBoundExceeded)
        );
    }

    #[test]
    fn check_raw_norm_envelope_slack_and_hard_cap() -> Result<(), LatticePcdError> {
        assert_eq!(check_raw_norm_envelope(2_048, 2_048)?, 2_048);
        assert_eq!(check_raw_norm_envelope(-2_048, 2_048)?, -2_048);
        assert_eq!(
            check_raw_norm_envelope(2_049, 2_048),
            Err(LatticePcdError::NormBoundExceeded)
        );
        assert_eq!(
            check_raw_norm_envelope(-2_049, 2_048),
            Err(LatticePcdError::NormBoundExceeded)
        );
        assert_eq!(check_raw_norm_envelope(16_382, 16_383)?, 16_382);
        assert_eq!(
            check_raw_norm_envelope(16_383, 16_383),
            Err(LatticePcdError::NormBoundExceeded)
        );
        assert_eq!(
            check_raw_norm_envelope(-16_383, 16_383),
            Err(LatticePcdError::NormBoundExceeded)
        );
        Ok(())
    }

    #[test]
    fn fold_batch16_full_depth5_aggregation_resets_norm() -> Result<(), LatticePcdError> {
        let mut agg = FoldBatch16Aggregator::new_depth5();
        assert_eq!(agg.total_leaves, LEAVES_DEPTH_5);
        assert!(!agg.is_complete());
        let challenges: [i8; FOLD_ARITY_16] = [
            1, -1, 1, -1, 1, -1, 1, -1, 1, -1, 1, -1, 1, -1, 1, -1,
        ];
        let mut cur_plane = vec![127, -128, 64, -64];
        for level in 0..5u32 {
            let children: [&[i32]; FOLD_ARITY_16] = [&cur_plane; FOLD_ARITY_16];
            let res = agg.fold_level(&challenges, &children)?;
            assert_eq!(res.level, level);
            assert_eq!(res.challenge_l1_norm, 16);
            assert!(res.raw_linf_norm <= FOLD_RAW_NORM_SLACK_MAX);
            assert!(res.reset_linf_norm <= BALANCED_BASE16_NORM_RESET);
            assert_eq!(
                FoldBatch16Aggregator::recompose_level_digits(&res.digits)?,
                res.raw_witness
            );
            cur_plane = FoldBatch16Aggregator::next_digit_plane(&res.digits, 0)?;
        }
        assert!(agg.is_complete());
        let extra: [&[i32]; FOLD_ARITY_16] = [&cur_plane; FOLD_ARITY_16];
        assert_eq!(
            agg.fold_level(&challenges, &extra),
            Err(LatticePcdError::InvalidDepth)
        );
        Ok(())
    }

    #[test]
    fn fold_batch16_adv_norm_slack_overflow_2049_rejected() -> Result<(), LatticePcdError> {
        let mut agg = FoldBatch16Aggregator::new_depth5();
        let mut challenges = [0i8; FOLD_ARITY_16];
        challenges[0] = 1;
        let w_over = [2_049i32, 0, 0, 0];
        let w_zero = [0i32; 4];
        let children: [&[i32]; FOLD_ARITY_16] = [
            &w_over, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero,
            &w_zero, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero,
        ];
        assert_eq!(
            agg.fold_level(&challenges, &children),
            Err(LatticePcdError::NormBoundExceeded)
        );
        assert_eq!(agg.current_level, 0);
        Ok(())
    }

    #[test]
    fn fold_batch16_adv_negative_norm_slack_overflow_rejected() -> Result<(), LatticePcdError> {
        let mut agg = FoldBatch16Aggregator::new_depth5();
        let mut challenges = [0i8; FOLD_ARITY_16];
        challenges[0] = -1;
        challenges[1] = -1;
        let w0 = [1_025i32, 0];
        let w1 = [1_024i32, 0];
        let wz = [0i32; 2];
        let children: [&[i32]; FOLD_ARITY_16] = [
            &w0, &w1, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz,
        ];
        assert_eq!(
            agg.fold_level(&challenges, &children),
            Err(LatticePcdError::NormBoundExceeded)
        );
        Ok(())
    }

    #[test]
    fn fold_batch16_adv_hard_cap_16383_rejected() -> Result<(), LatticePcdError> {
        let mut agg = FoldBatch16Aggregator::with_slack_limit(BALANCED_BASE16_HARD_CAP)?;
        let mut challenges = [0i8; FOLD_ARITY_16];
        challenges[0] = 1;
        challenges[1] = 1;
        let w0 = [10_000i32];
        let w1 = [6_383i32];
        let wz = [0i32];
        let children: [&[i32]; FOLD_ARITY_16] = [
            &w0, &w1, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz,
        ];
        assert_eq!(
            agg.fold_level(&challenges, &children),
            Err(LatticePcdError::NormBoundExceeded)
        );
        Ok(())
    }

    #[test]
    fn fold_batch16_adv_challenge_l1_norm_gt_16_rejected() {
        let mut agg = FoldBatch16Aggregator::new_depth5();
        let w = [1i32; 2];
        let children: [&[i32]; FOLD_ARITY_16] = [&w; FOLD_ARITY_16];
        let mut c17 = [1i8; FOLD_ARITY_16];
        c17[0] = 2;
        assert_eq!(
            agg.fold_level(&c17, &children),
            Err(LatticePcdError::NormBoundExceeded)
        );
        let mut c_min = [0i8; FOLD_ARITY_16];
        c_min[0] = i8::MIN;
        assert_eq!(
            agg.fold_level(&c_min, &children),
            Err(LatticePcdError::NormBoundExceeded)
        );
    }

    #[test]
    fn fold_batch16_adv_child_dim_mismatch_and_empty_rejected() {
        let mut agg = FoldBatch16Aggregator::new_depth5();
        let challenges = [0i8; FOLD_ARITY_16];
        let empty: [&[i32]; FOLD_ARITY_16] = [&[]; FOLD_ARITY_16];
        assert_eq!(
            agg.fold_level(&challenges, &empty),
            Err(LatticePcdError::InvalidDecomposition)
        );
        let w2 = [1i32, 2];
        let w3 = [1i32, 2, 3];
        let mismatch: [&[i32]; FOLD_ARITY_16] = [
            &w2, &w3, &w2, &w2, &w2, &w2, &w2, &w2, &w2, &w2, &w2, &w2, &w2, &w2, &w2, &w2,
        ];
        assert_eq!(
            agg.fold_level(&challenges, &mismatch),
            Err(LatticePcdError::InvalidDecomposition)
        );
    }

    #[test]
    fn fold_batch16_recompose_level_digits_exact_and_plane_bounds() -> Result<(), LatticePcdError> {
        let mut agg = FoldBatch16Aggregator::new_depth5();
        let mut challenges = [0i8; FOLD_ARITY_16];
        challenges[0] = 2;
        challenges[1] = -3;
        let w0 = [500i32, -500, 1_024, -1_024];
        let w1 = [300i32, 200, 0, 0];
        let wz = [0i32; 4];
        let children: [&[i32]; FOLD_ARITY_16] = [
            &w0, &w1, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz,
        ];
        let res = agg.fold_level(&challenges, &children)?;
        assert_eq!(res.raw_witness, vec![100, -1_600, 2_048, -2_048]);
        assert_eq!(res.raw_linf_norm, 2_048);
        assert!(res.reset_linf_norm <= 8);
        assert_eq!(
            FoldBatch16Aggregator::recompose_level_digits(&res.digits)?,
            res.raw_witness
        );
        for plane in 0..BALANCED_BASE16_DIGITS {
            let p = FoldBatch16Aggregator::next_digit_plane(&res.digits, plane)?;
            for &coord in &p {
                assert!((-8..=7).contains(&coord));
            }
        }
        assert_eq!(
            FoldBatch16Aggregator::next_digit_plane(&res.digits, BALANCED_BASE16_DIGITS),
            Err(LatticePcdError::InvalidDecomposition)
        );
        Ok(())
    }

    #[test]
    fn fold_batch16_adv_extreme_i32_child_overflow_safe() {
        let mut agg = FoldBatch16Aggregator::new_depth5();
        let mut challenges = [0i8; FOLD_ARITY_16];
        challenges[0] = 1;
        let w_max = [i32::MAX];
        let w_min = [i32::MIN];
        let wz = [0i32];
        let c1: [&[i32]; FOLD_ARITY_16] = [
            &w_max, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz,
        ];
        let c2: [&[i32]; FOLD_ARITY_16] = [
            &w_min, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz, &wz,
        ];
        assert_eq!(
            agg.fold_level(&challenges, &c1),
            Err(LatticePcdError::NormBoundExceeded)
        );
        assert_eq!(
            agg.fold_level(&challenges, &c2),
            Err(LatticePcdError::NormBoundExceeded)
        );
    }

    #[test]
    fn balanced_base16_1bit_tamper_digit_rejected() -> Result<(), LatticePcdError> {
        let edges = [0i32, 7, 8, -8, -9, 2_048, -2_048, 16_383, -16_383];
        for &val in &edges {
            let digits = balanced_base16_decomp(val)?;
            for idx in 0..BALANCED_BASE16_DIGITS {
                for bit in [0x01i8, 0x08i8] {
                    let mut tampered = digits;
                    tampered[idx] ^= bit;
                    if let Ok(rebuilt) = balanced_base16_recompose(tampered) {
                        assert_ne!(rebuilt, val);
                    }
                }
            }
        }
        assert_eq!(
            balanced_base16_recompose([8, 0, 0, 0]),
            Err(LatticePcdError::InvalidDecomposition)
        );
        assert_eq!(
            balanced_base16_recompose([-9, 0, 0, 0]),
            Err(LatticePcdError::InvalidDecomposition)
        );
        assert_eq!(
            FoldBatch16Aggregator::next_digit_plane(&[[8, 0, 0, 0]], 0),
            Err(LatticePcdError::InvalidDecomposition)
        );
        assert_eq!(
            FoldBatch16Aggregator::next_digit_plane(&[[-9, 0, 0, 0]], 0),
            Err(LatticePcdError::InvalidDecomposition)
        );
        Ok(())
    }

    #[test]
    fn fold_batch16_mutated_public_bounds_rejected() {
        let challenges = [0i8; FOLD_ARITY_16];
        let w = [1i32; 2];
        let children: [&[i32]; FOLD_ARITY_16] = [&w; FOLD_ARITY_16];

        let mut bad_cap = FoldBatch16Aggregator::new_depth5();
        bad_cap.hard_cap = -1;
        assert_eq!(
            bad_cap.fold_level(&challenges, &children),
            Err(LatticePcdError::NormBoundExceeded)
        );

        let mut bad_depth = FoldBatch16Aggregator::new_depth5();
        bad_depth.max_depth = 6;
        assert_eq!(
            bad_depth.fold_level(&challenges, &children),
            Err(LatticePcdError::InvalidDepth)
        );
    }
}

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_lattice_pcd_bounds.rs"]
mod kani_proofs;
