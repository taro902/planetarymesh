#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod egraph_cost_extractor;
pub mod indirect_megakernel;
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

pub const Q16_SHIFT: u32 = 16;
pub const Q16_ONE: u64 = 1u64 << Q16_SHIFT;
pub const ROOFLINE_MIN_SMEM_BYTES: u32 = 2_048;
pub const ROOFLINE_MAX_SMEM_BYTES: u32 = 16_384;
pub const ROOFLINE_SMEM_ALIGN_BYTES: u32 = 16;
pub const ROOFLINE_MAX_DISPATCH_US: u64 = 300;
const UNITS_PER_US_DIVISOR: u128 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RooflineTileCandidate {
    pub bm: u32,
    pub bn: u32,
    pub bk: u32,
}

pub const ROOFLINE_TILE_CANDIDATES: [RooflineTileCandidate; 4] = [
    RooflineTileCandidate {
        bm: 16,
        bn: 16,
        bk: 16,
    },
    RooflineTileCandidate {
        bm: 32,
        bn: 32,
        bk: 16,
    },
    RooflineTileCandidate {
        bm: 64,
        bn: 32,
        bk: 16,
    },
    RooflineTileCandidate {
        bm: 64,
        bn: 64,
        bk: 8,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RooflineHwModel {
    pub peak_gflops_q16: u64,
    pub mem_bw_gbps_q16: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RooflineProblem {
    pub m: u32,
    pub n: u32,
    pub k: u32,
    pub elem_bytes: u32,
    pub hw_smem_bytes: u32,
    pub hw_max_invoc: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RooflineSelection {
    pub candidate: RooflineTileCandidate,
    pub smem_bytes: u32,
    pub op_intensity_q16: u64,
    pub problem_op_intensity_q16: u64,
    pub compute_us: u64,
    pub memory_us: u64,
    pub est_dispatch_us: u64,
    pub micro_batches: u64,
    pub per_batch_us: u64,
    pub is_compute_bound: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RooflineError {
    ZeroDimension,
    ZeroElementBytes,
    ZeroComputePeak,
    ZeroMemoryBandwidth,
    InsufficientSharedMemory,
    ZeroMaxInvocations,
    NoFeasibleTile,
    ArithmeticOverflow,
}

pub const fn candidate_smem_bytes(candidate: RooflineTileCandidate, elem_bytes: u32) -> Option<u32> {
    let a = match candidate.bm.checked_mul(candidate.bk) {
        Some(v) => v,
        None => return None,
    };
    let b = match candidate.bk.checked_mul(candidate.bn) {
        Some(v) => v,
        None => return None,
    };
    let sum = match a.checked_add(b) {
        Some(v) => v,
        None => return None,
    };
    sum.checked_mul(elem_bytes)
}

pub const fn split_dispatch_micro_batches(est_dispatch_us: u64) -> (u64, u64) {
    let micro_batches = if est_dispatch_us == 0 {
        1
    } else {
        est_dispatch_us.div_ceil(ROOFLINE_MAX_DISPATCH_US)
    };
    let per_batch_us = est_dispatch_us.div_ceil(micro_batches);
    (micro_batches, per_batch_us)
}

fn saturating_u128_to_u64(val: u128) -> u64 {
    if val > u128::from(u64::MAX) {
        u64::MAX
    } else {
        val as u64
    }
}

const fn validate_candidate_table() -> bool {
    let mut i = 0usize;
    while i < ROOFLINE_TILE_CANDIDATES.len() {
        let c = ROOFLINE_TILE_CANDIDATES[i];
        if !c.bm.is_multiple_of(4) || !c.bn.is_multiple_of(4) || !c.bk.is_multiple_of(4) {
            return false;
        }
        match candidate_smem_bytes(c, 4) {
            Some(bytes) => {
                if bytes < ROOFLINE_MIN_SMEM_BYTES
                    || bytes > ROOFLINE_MAX_SMEM_BYTES
                    || !bytes.is_multiple_of(ROOFLINE_SMEM_ALIGN_BYTES)
                {
                    return false;
                }
            }
            None => return false,
        }
        i += 1;
    }
    true
}

const _: () = {
    assert!(ROOFLINE_MIN_SMEM_BYTES == 2_048);
    assert!(ROOFLINE_MAX_SMEM_BYTES == 16_384);
    assert!(ROOFLINE_SMEM_ALIGN_BYTES == 16);
    assert!(ROOFLINE_MAX_DISPATCH_US == 300);
    assert!(validate_candidate_table());
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RooflineTileSelector {
    hw: RooflineHwModel,
}

impl RooflineTileSelector {
    pub fn new(hw: RooflineHwModel) -> Result<Self, RooflineError> {
        if hw.peak_gflops_q16 == 0 {
            return Err(RooflineError::ZeroComputePeak);
        }
        if hw.mem_bw_gbps_q16 == 0 {
            return Err(RooflineError::ZeroMemoryBandwidth);
        }
        Ok(Self { hw })
    }

    pub fn hw_model(&self) -> RooflineHwModel {
        self.hw
    }

    pub fn select(&self, problem: &RooflineProblem) -> Result<RooflineSelection, RooflineError> {
        if problem.m == 0 || problem.n == 0 || problem.k == 0 {
            return Err(RooflineError::ZeroDimension);
        }
        if problem.elem_bytes == 0 {
            return Err(RooflineError::ZeroElementBytes);
        }
        if problem.hw_smem_bytes < ROOFLINE_MIN_SMEM_BYTES {
            return Err(RooflineError::InsufficientSharedMemory);
        }
        if problem.hw_max_invoc == 0 {
            return Err(RooflineError::ZeroMaxInvocations);
        }

        let smem_cap = problem.hw_smem_bytes.min(ROOFLINE_MAX_SMEM_BYTES);
        let max_tile_elems = problem.hw_max_invoc.saturating_mul(4);
        let total_flops = u128::from(problem.m)
            .checked_mul(u128::from(problem.n))
            .and_then(|v| v.checked_mul(u128::from(problem.k)))
            .and_then(|v| v.checked_mul(2))
            .ok_or(RooflineError::ArithmeticOverflow)?;
        let compute_den = u128::from(self.hw.peak_gflops_q16)
            .checked_mul(UNITS_PER_US_DIVISOR)
            .ok_or(RooflineError::ArithmeticOverflow)?;
        let bw_den = u128::from(self.hw.mem_bw_gbps_q16)
            .checked_mul(UNITS_PER_US_DIVISOR)
            .ok_or(RooflineError::ArithmeticOverflow)?;
        let flops_q16 = total_flops
            .checked_shl(Q16_SHIFT)
            .ok_or(RooflineError::ArithmeticOverflow)?;
        let compute_us = saturating_u128_to_u64(flops_q16.div_ceil(compute_den).max(1));

        let mut best: Option<RooflineSelection> = None;

        for candidate in ROOFLINE_TILE_CANDIDATES {
            if !candidate.bm.is_multiple_of(4)
                || !candidate.bn.is_multiple_of(4)
                || !candidate.bk.is_multiple_of(4)
            {
                continue;
            }
            let Some(tile_elems) = candidate.bm.checked_mul(candidate.bn) else {
                continue;
            };
            if tile_elems > max_tile_elems {
                continue;
            }
            let Some(smem_bytes) = candidate_smem_bytes(candidate, problem.elem_bytes) else {
                continue;
            };
            if smem_bytes < ROOFLINE_MIN_SMEM_BYTES
                || smem_bytes > smem_cap
                || !smem_bytes.is_multiple_of(ROOFLINE_SMEM_ALIGN_BYTES)
            {
                continue;
            }

            let tiles_m = u128::from(problem.m.div_ceil(candidate.bm));
            let tiles_n = u128::from(problem.n.div_ceil(candidate.bn));
            let tiles_k = u128::from(problem.k.div_ceil(candidate.bk));
            let total_bytes = tiles_m
                .checked_mul(tiles_n)
                .and_then(|v| v.checked_mul(tiles_k))
                .and_then(|v| v.checked_mul(u128::from(smem_bytes)))
                .ok_or(RooflineError::ArithmeticOverflow)?;
            let bytes_q16 = total_bytes
                .checked_shl(Q16_SHIFT)
                .ok_or(RooflineError::ArithmeticOverflow)?;
            let memory_us = saturating_u128_to_u64(bytes_q16.div_ceil(bw_den).max(1));
            let est_dispatch_us = compute_us.max(memory_us);
            let (micro_batches, per_batch_us) = split_dispatch_micro_batches(est_dispatch_us);

            let tile_flops = u128::from(candidate.bm)
                .saturating_mul(u128::from(candidate.bn))
                .saturating_mul(u128::from(candidate.bk))
                .saturating_mul(2);
            let op_intensity_q16 =
                saturating_u128_to_u64((tile_flops << Q16_SHIFT) / u128::from(smem_bytes));
            let problem_op_intensity_q16 = saturating_u128_to_u64(flops_q16 / total_bytes);

            let current = RooflineSelection {
                candidate,
                smem_bytes,
                op_intensity_q16,
                problem_op_intensity_q16,
                compute_us,
                memory_us,
                est_dispatch_us,
                micro_batches,
                per_batch_us,
                is_compute_bound: compute_us >= memory_us,
            };

            let replace = match best {
                None => true,
                Some(prev) => {
                    current.est_dispatch_us < prev.est_dispatch_us
                        || (current.est_dispatch_us == prev.est_dispatch_us
                            && (current.problem_op_intensity_q16 > prev.problem_op_intensity_q16
                                || (current.problem_op_intensity_q16
                                    == prev.problem_op_intensity_q16
                                    && (current.op_intensity_q16 > prev.op_intensity_q16
                                        || (current.op_intensity_q16 == prev.op_intensity_q16
                                            && current.smem_bytes < prev.smem_bytes)))))
                }
            };
            if replace {
                best = Some(current);
            }
        }

        best.ok_or(RooflineError::NoFeasibleTile)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_hw() -> RooflineHwModel {
        RooflineHwModel {
            peak_gflops_q16: 1_000u64 << Q16_SHIFT,
            mem_bw_gbps_q16: 50u64 << Q16_SHIFT,
        }
    }

    #[test]
    fn roofline_minimal_2048_smem_selects_16x16x16() -> Result<(), RooflineError> {
        let selector = RooflineTileSelector::new(default_hw())?;
        let problem = RooflineProblem {
            m: 128,
            n: 128,
            k: 128,
            elem_bytes: 4,
            hw_smem_bytes: 2_048,
            hw_max_invoc: 256,
        };
        let sel = selector.select(&problem)?;
        assert_eq!(sel.candidate, ROOFLINE_TILE_CANDIDATES[0]);
        assert_eq!(sel.smem_bytes, 2_048);
        assert_eq!(sel.op_intensity_q16, 4u64 << Q16_SHIFT);
        assert!(sel.per_batch_us <= ROOFLINE_MAX_DISPATCH_US);
        Ok(())
    }

    #[test]
    fn roofline_huge_dims_splits_micro_batches_under_300us() -> Result<(), RooflineError> {
        let selector = RooflineTileSelector::new(default_hw())?;
        let problem = RooflineProblem {
            m: 4_096,
            n: 4_096,
            k: 4_096,
            elem_bytes: 4,
            hw_smem_bytes: 16_384,
            hw_max_invoc: 1_024,
        };
        let sel = selector.select(&problem)?;
        assert_eq!(sel.candidate, ROOFLINE_TILE_CANDIDATES[3]);
        assert!(sel.est_dispatch_us > ROOFLINE_MAX_DISPATCH_US);
        assert!(sel.micro_batches > 1);
        assert!(sel.per_batch_us <= ROOFLINE_MAX_DISPATCH_US);
        assert!(
            u128::from(sel.micro_batches) * u128::from(sel.per_batch_us)
                >= u128::from(sel.est_dispatch_us)
        );
        Ok(())
    }

    #[test]
    fn roofline_small_dims_single_batch_within_300us() -> Result<(), RooflineError> {
        let selector = RooflineTileSelector::new(default_hw())?;
        let problem = RooflineProblem {
            m: 16,
            n: 16,
            k: 16,
            elem_bytes: 4,
            hw_smem_bytes: 16_384,
            hw_max_invoc: 1_024,
        };
        let sel = selector.select(&problem)?;
        assert_eq!(sel.candidate, ROOFLINE_TILE_CANDIDATES[0]);
        assert_eq!(sel.micro_batches, 1);
        assert!(sel.per_batch_us <= ROOFLINE_MAX_DISPATCH_US);
        Ok(())
    }

    #[test]
    fn roofline_rejects_zero_dimensions() -> Result<(), RooflineError> {
        let selector = RooflineTileSelector::new(default_hw())?;
        let cases = [
            (0, 64, 64),
            (64, 0, 64),
            (64, 64, 0),
        ];
        for (m, n, k) in cases {
            let problem = RooflineProblem {
                m,
                n,
                k,
                elem_bytes: 4,
                hw_smem_bytes: 16_384,
                hw_max_invoc: 256,
            };
            assert_eq!(selector.select(&problem), Err(RooflineError::ZeroDimension));
        }
        Ok(())
    }

    #[test]
    fn roofline_rejects_zero_element_bytes() -> Result<(), RooflineError> {
        let selector = RooflineTileSelector::new(default_hw())?;
        let problem = RooflineProblem {
            m: 64,
            n: 64,
            k: 64,
            elem_bytes: 0,
            hw_smem_bytes: 16_384,
            hw_max_invoc: 256,
        };
        assert_eq!(
            selector.select(&problem),
            Err(RooflineError::ZeroElementBytes)
        );
        Ok(())
    }

    #[test]
    fn roofline_rejects_zero_hw_model_rates() -> Result<(), RooflineError> {
        let zero_compute = RooflineHwModel {
            peak_gflops_q16: 0,
            mem_bw_gbps_q16: 50u64 << Q16_SHIFT,
        };
        assert_eq!(
            RooflineTileSelector::new(zero_compute),
            Err(RooflineError::ZeroComputePeak)
        );
        let zero_bw = RooflineHwModel {
            peak_gflops_q16: 1_000u64 << Q16_SHIFT,
            mem_bw_gbps_q16: 0,
        };
        assert_eq!(
            RooflineTileSelector::new(zero_bw),
            Err(RooflineError::ZeroMemoryBandwidth)
        );
        Ok(())
    }

    #[test]
    fn roofline_rejects_smem_below_2048() -> Result<(), RooflineError> {
        let selector = RooflineTileSelector::new(default_hw())?;
        let problem = RooflineProblem {
            m: 64,
            n: 64,
            k: 64,
            elem_bytes: 4,
            hw_smem_bytes: 2_047,
            hw_max_invoc: 256,
        };
        assert_eq!(
            selector.select(&problem),
            Err(RooflineError::InsufficientSharedMemory)
        );
        Ok(())
    }

    #[test]
    fn roofline_rejects_zero_max_invoc_and_infeasible_invoc() -> Result<(), RooflineError> {
        let selector = RooflineTileSelector::new(default_hw())?;
        let zero_invoc = RooflineProblem {
            m: 64,
            n: 64,
            k: 64,
            elem_bytes: 4,
            hw_smem_bytes: 16_384,
            hw_max_invoc: 0,
        };
        assert_eq!(
            selector.select(&zero_invoc),
            Err(RooflineError::ZeroMaxInvocations)
        );
        let too_small = RooflineProblem {
            m: 64,
            n: 64,
            k: 64,
            elem_bytes: 4,
            hw_smem_bytes: 16_384,
            hw_max_invoc: 63,
        };
        assert_eq!(
            selector.select(&too_small),
            Err(RooflineError::NoFeasibleTile)
        );
        let huge_elem = RooflineProblem {
            m: 64,
            n: 64,
            k: 64,
            elem_bytes: 64,
            hw_smem_bytes: 16_384,
            hw_max_invoc: 1_024,
        };
        assert_eq!(
            selector.select(&huge_elem),
            Err(RooflineError::NoFeasibleTile)
        );
        Ok(())
    }

    #[test]
    fn roofline_caps_effective_smem_at_16384() -> Result<(), RooflineError> {
        let selector = RooflineTileSelector::new(default_hw())?;
        let at_cap = RooflineProblem {
            m: 512,
            n: 512,
            k: 512,
            elem_bytes: 4,
            hw_smem_bytes: 16_384,
            hw_max_invoc: 1_024,
        };
        let above_cap = RooflineProblem {
            hw_smem_bytes: 65_536,
            ..at_cap
        };
        let sel_cap = selector.select(&at_cap)?;
        let sel_above = selector.select(&above_cap)?;
        assert_eq!(sel_cap, sel_above);
        assert!(sel_above.smem_bytes <= ROOFLINE_MAX_SMEM_BYTES);
        Ok(())
    }

    #[test]
    fn roofline_hw_max_invoc_filters_large_tiles() -> Result<(), RooflineError> {
        let selector = RooflineTileSelector::new(default_hw())?;
        let p64 = RooflineProblem {
            m: 512,
            n: 512,
            k: 512,
            elem_bytes: 4,
            hw_smem_bytes: 16_384,
            hw_max_invoc: 64,
        };
        let p256 = RooflineProblem {
            hw_max_invoc: 256,
            ..p64
        };
        let p512 = RooflineProblem {
            hw_max_invoc: 512,
            ..p64
        };
        let p1024 = RooflineProblem {
            hw_max_invoc: 1_024,
            ..p64
        };
        assert_eq!(selector.select(&p64)?.candidate, ROOFLINE_TILE_CANDIDATES[0]);
        assert_eq!(selector.select(&p256)?.candidate, ROOFLINE_TILE_CANDIDATES[1]);
        assert_eq!(selector.select(&p512)?.candidate, ROOFLINE_TILE_CANDIDATES[2]);
        assert_eq!(selector.select(&p1024)?.candidate, ROOFLINE_TILE_CANDIDATES[3]);
        Ok(())
    }

    #[test]
    fn roofline_q16_selection_is_deterministic_and_4wide() -> Result<(), RooflineError> {
        let selector = RooflineTileSelector::new(default_hw())?;
        let problem = RooflineProblem {
            m: 256,
            n: 384,
            k: 512,
            elem_bytes: 2,
            hw_smem_bytes: 8_192,
            hw_max_invoc: 512,
        };
        let first = selector.select(&problem)?;
        let second = selector.select(&problem)?;
        assert_eq!(first, second);
        assert!(first.smem_bytes >= ROOFLINE_MIN_SMEM_BYTES);
        assert!(first.smem_bytes <= ROOFLINE_MAX_SMEM_BYTES);
        assert!(first.smem_bytes.is_multiple_of(ROOFLINE_SMEM_ALIGN_BYTES));
        assert!(first.candidate.bm.is_multiple_of(4));
        assert!(first.candidate.bn.is_multiple_of(4));
        assert!(first.candidate.bk.is_multiple_of(4));
        assert!(first.op_intensity_q16 > 0);
        assert!(first.problem_op_intensity_q16 > 0);
        Ok(())
    }

    #[test]
    fn roofline_extreme_u32_max_dims_no_overflow_and_300us_cap() -> Result<(), RooflineError> {
        let selector = RooflineTileSelector::new(RooflineHwModel {
            peak_gflops_q16: 1,
            mem_bw_gbps_q16: 1,
        })?;
        let problem = RooflineProblem {
            m: u32::MAX,
            n: u32::MAX,
            k: u32::MAX,
            elem_bytes: 4,
            hw_smem_bytes: 16_384,
            hw_max_invoc: u32::MAX,
        };
        let sel = selector.select(&problem)?;
        assert_eq!(sel.est_dispatch_us, u64::MAX);
        assert!(sel.per_batch_us <= ROOFLINE_MAX_DISPATCH_US);
        assert!(sel.micro_batches > 1);
        Ok(())
    }
}
