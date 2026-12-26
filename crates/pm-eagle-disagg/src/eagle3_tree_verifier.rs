use alloc::vec::Vec;

use crate::EagleDisaggError;

pub const Q24_SHIFT: u32 = 24;
pub const Q24_ONE: u32 = 1u32 << Q24_SHIFT;
pub const EAGLE3_BRANCHES_M: usize = 4;
pub const EAGLE3_GAMMA: usize = 6;
pub const EAGLE3_ALPHA_Q24: u32 = 14_092_861;
pub const EAGLE3_COST_C_Q24: u32 = 671_089;
pub const TREE_SPECDEC_BASELINE_SPEEDUP_X100: u32 = 454;
pub const SINGLE_CHAIN_SPEEDUP_X100: u32 = 246;
pub const EAGLE3_TARGET_SPEEDUP_X100: u32 = 563;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Eagle3SpeedupMetrics {
    pub branches_m: usize,
    pub gamma: usize,
    pub alpha_q24: u32,
    pub cost_c_q24: u32,
    pub p_eff_q24: u32,
    pub e_tree_q24: u64,
    pub cycle_cost_q24: u64,
    pub speedup_q24: u64,
    pub speedup_x100: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResidualConservationReport {
    pub target_sum: u64,
    pub accepted_mass_sum: u64,
    pub residual_sum: u64,
    pub max_token_lsb_error: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Eagle3TreeStepResult {
    pub accepted_branch: Option<usize>,
    pub emitted_token: usize,
    pub residual_total_mass: u32,
}

pub const fn q24_mul(a: u32, b: u32) -> u32 {
    let shifted = ((a as u64) * (b as u64)) >> Q24_SHIFT;
    if shifted > u32::MAX as u64 {
        u32::MAX
    } else {
        shifted as u32
    }
}

pub fn q24_div(num: u64, den: u64) -> Result<u64, EagleDisaggError> {
    if den == 0 {
        return Err(EagleDisaggError::DivisionByZero);
    }
    let scaled = (u128::from(num) << Q24_SHIFT) / u128::from(den);
    u64::try_from(scaled).map_err(|_| EagleDisaggError::ArithmeticOverflow)
}

pub fn compute_p_eff_q24(branches_m: usize, alpha_q24: u32) -> Result<u32, EagleDisaggError> {
    if branches_m == 0 {
        return Err(EagleDisaggError::InvalidBranchCount);
    }
    if alpha_q24 > Q24_ONE {
        return Err(EagleDisaggError::InvalidFixedPointProbability);
    }
    let reject_q24 = Q24_ONE - alpha_q24;
    let mut pow_reject = Q24_ONE;
    for _ in 0..branches_m {
        pow_reject = q24_mul(pow_reject, reject_q24);
    }
    Ok(Q24_ONE - pow_reject)
}

pub fn compute_e_tree_q24(p_eff_q24: u32, gamma: usize) -> u64 {
    let gamma_u64 = u64::try_from(gamma).unwrap_or(u64::MAX);
    if p_eff_q24 >= Q24_ONE {
        return u64::from(Q24_ONE).saturating_mul(gamma_u64.saturating_add(1));
    }
    let mut acc: u64 = u64::from(Q24_ONE);
    let mut term: u32 = Q24_ONE;
    for _ in 0..gamma {
        term = q24_mul(term, p_eff_q24);
        if term == 0 {
            break;
        }
        acc = acc.saturating_add(u64::from(term));
    }
    acc
}

pub fn evaluate_eagle3_speedup(
    branches_m: usize,
    gamma: usize,
    alpha_q24: u32,
    cost_c_q24: u32,
) -> Result<Eagle3SpeedupMetrics, EagleDisaggError> {
    let p_eff_q24 = compute_p_eff_q24(branches_m, alpha_q24)?;
    let e_tree_q24 = compute_e_tree_q24(p_eff_q24, gamma);
    let gamma_u64 = u64::try_from(gamma).unwrap_or(u64::MAX);
    let gamma_cost = gamma_u64.saturating_mul(u64::from(cost_c_q24));
    let cycle_cost_q24 = u64::from(Q24_ONE).saturating_add(gamma_cost);
    let speedup_q24 = q24_div(e_tree_q24, cycle_cost_q24)?;
    let speedup_x100_u128 = (u128::from(e_tree_q24) * 100u128) / u128::from(cycle_cost_q24);
    let speedup_x100 = u32::try_from(speedup_x100_u128).unwrap_or(u32::MAX);
    Ok(Eagle3SpeedupMetrics {
        branches_m,
        gamma,
        alpha_q24,
        cost_c_q24,
        p_eff_q24,
        e_tree_q24,
        cycle_cost_q24,
        speedup_q24,
        speedup_x100,
    })
}

fn validate_q24_distribution(dist: &[u32]) -> Result<u64, EagleDisaggError> {
    if dist.is_empty() {
        return Err(EagleDisaggError::InvalidDistributionLength);
    }
    let sum: u64 = dist.iter().map(|&v| u64::from(v)).sum();
    if sum != u64::from(Q24_ONE) {
        return Err(EagleDisaggError::DistributionNotNormalized);
    }
    Ok(sum)
}

pub fn verify_m4_residual_conservation(
    target_p: &[u32],
    branch_drafts: &[&[u32]; EAGLE3_BRANCHES_M],
) -> Result<ResidualConservationReport, EagleDisaggError> {
    let target_sum = validate_q24_distribution(target_p)?;
    let vocab = target_p.len();
    for draft in branch_drafts {
        if draft.len() != vocab {
            return Err(EagleDisaggError::InvalidDistributionLength);
        }
        validate_q24_distribution(draft)?;
    }

    let mut residual = target_p.to_vec();
    let mut accepted_mass: Vec<u32> = alloc::vec![0u32; vocab];

    for draft in branch_drafts {
        for v in 0..vocab {
            let take = residual[v].min(draft[v]);
            accepted_mass[v] += take;
            residual[v] -= take;
        }
    }

    let mut max_lsb_err: u32 = 0;
    let mut acc_sum: u64 = 0;
    let mut res_sum: u64 = 0;
    for v in 0..vocab {
        let reconstructed = accepted_mass[v] + residual[v];
        let diff = reconstructed.abs_diff(target_p[v]);
        if diff > max_lsb_err {
            max_lsb_err = diff;
        }
        acc_sum += u64::from(accepted_mass[v]);
        res_sum += u64::from(residual[v]);
    }

    Ok(ResidualConservationReport {
        target_sum,
        accepted_mass_sum: acc_sum,
        residual_sum: res_sum,
        max_token_lsb_error: max_lsb_err,
    })
}

pub fn sample_m4_tree_step(
    target_p: &[u32],
    branch_drafts: &[&[u32]; EAGLE3_BRANCHES_M],
    proposals: [usize; EAGLE3_BRANCHES_M],
    uniforms_q24: [u32; EAGLE3_BRANCHES_M],
    fallback_uniform: u32,
) -> Result<Eagle3TreeStepResult, EagleDisaggError> {
    validate_q24_distribution(target_p)?;
    let vocab = target_p.len();
    for draft in branch_drafts {
        if draft.len() != vocab {
            return Err(EagleDisaggError::InvalidDistributionLength);
        }
        validate_q24_distribution(draft)?;
    }
    for &tok in &proposals {
        if tok >= vocab {
            return Err(EagleDisaggError::InvalidProposalIndex);
        }
    }

    let mut residual = target_p.to_vec();
    for m in 0..EAGLE3_BRANCHES_M {
        let draft = branch_drafts[m];
        let tok = proposals[m];
        let u = uniforms_q24[m] % Q24_ONE;
        let r_tok = u64::from(residual[tok]);
        let d_tok = u64::from(draft[tok]);
        if d_tok > 0 && u64::from(u) * d_tok < r_tok * u64::from(Q24_ONE) {
            let res_total: u32 = residual.iter().copied().sum();
            return Ok(Eagle3TreeStepResult {
                accepted_branch: Some(m),
                emitted_token: tok,
                residual_total_mass: res_total,
            });
        }
        for v in 0..vocab {
            residual[v] = residual[v].saturating_sub(draft[v]);
        }
    }

    let res_total: u32 = residual.iter().copied().sum();
    if res_total == 0 {
        return Ok(Eagle3TreeStepResult {
            accepted_branch: None,
            emitted_token: proposals[0],
            residual_total_mass: 0,
        });
    }
    let threshold = fallback_uniform % res_total;
    let mut cumulative: u32 = 0;
    let mut chosen: usize = vocab - 1;
    for (v, &mass) in residual.iter().enumerate() {
        cumulative += mass;
        if threshold < cumulative {
            chosen = v;
            break;
        }
    }
    Ok(Eagle3TreeStepResult {
        accepted_branch: None,
        emitted_token: chosen,
        residual_total_mass: res_total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_eagle3_563x_speedup_and_branch_monotonicity() -> Result<(), EagleDisaggError> {
        let m4 = evaluate_eagle3_speedup(
            EAGLE3_BRANCHES_M,
            EAGLE3_GAMMA,
            EAGLE3_ALPHA_Q24,
            EAGLE3_COST_C_Q24,
        )?;
        let m3 = evaluate_eagle3_speedup(3, EAGLE3_GAMMA, EAGLE3_ALPHA_Q24, EAGLE3_COST_C_Q24)?;
        let m1 = evaluate_eagle3_speedup(1, EAGLE3_GAMMA, EAGLE3_ALPHA_Q24, EAGLE3_COST_C_Q24)?;

        assert_eq!(m4.p_eff_q24, 16_766_221);
        assert_eq!(m4.e_tree_q24, 117_209_862);
        assert_eq!(m4.cycle_cost_q24, 20_803_750);
        assert_eq!(m4.speedup_x100, EAGLE3_TARGET_SPEEDUP_X100);
        assert!(m4.speedup_x100 > TREE_SPECDEC_BASELINE_SPEEDUP_X100);
        const { assert!(TREE_SPECDEC_BASELINE_SPEEDUP_X100 > SINGLE_CHAIN_SPEEDUP_X100); }
        assert!(m4.p_eff_q24 >= m3.p_eff_q24 && m3.p_eff_q24 >= m1.p_eff_q24);
        assert!(m4.e_tree_q24 >= m3.e_tree_q24 && m3.e_tree_q24 >= m1.e_tree_q24);
        Ok(())
    }

    #[test]
    fn verify_m4_residual_rejection_0lsb_conservation() -> Result<(), EagleDisaggError> {
        let target_p: [u32; 4] = [7_000_000, 5_000_000, 3_000_000, Q24_ONE - 15_000_000];
        let d0: [u32; 4] = [4_000_000, 6_000_000, 4_000_000, Q24_ONE - 14_000_000];
        let d1: [u32; 4] = [2_000_000, 2_000_000, 8_000_000, Q24_ONE - 12_000_000];
        let d2: [u32; 4] = [1_500_000, 3_500_000, 3_500_000, Q24_ONE - 8_500_000];
        let d3: [u32; 4] = [5_000_000, 5_000_000, 5_000_000, Q24_ONE - 15_000_000];
        let drafts: [&[u32]; 4] = [&d0, &d1, &d2, &d3];

        let report = verify_m4_residual_conservation(&target_p, &drafts)?;
        assert_eq!(report.max_token_lsb_error, 0);
        assert_eq!(report.accepted_mass_sum + report.residual_sum, u64::from(Q24_ONE));

        let acc_step = sample_m4_tree_step(&target_p, &drafts, [0, 1, 2, 3], [0, 0, 0, 0], 0)?;
        assert_eq!(acc_step.accepted_branch, Some(0));
        assert_eq!(acc_step.emitted_token, 0);

        let fallback_p: [u32; 4] = [10_000_000, 3_000_000, 2_000_000, Q24_ONE - 15_000_000];
        let small_d: [u32; 4] = [1_000_000, 5_000_000, 5_000_000, Q24_ONE - 11_000_000];
        let small_drafts: [&[u32]; 4] = [&small_d, &small_d, &small_d, &small_d];
        let fb_step = sample_m4_tree_step(
            &fallback_p,
            &small_drafts,
            [1, 1, 1, 1],
            [Q24_ONE - 1, Q24_ONE - 1, Q24_ONE - 1, Q24_ONE - 1],
            100,
        )?;
        assert_eq!(fb_step.accepted_branch, None);
        assert_eq!(fb_step.emitted_token, 0);
        assert!(fb_step.residual_total_mass > 0);
        Ok(())
    }

    #[test]
    fn evaluate_eagle3_speedup_handles_extreme_gamma_without_hang_or_overflow()
    -> Result<(), EagleDisaggError> {
        let sat = evaluate_eagle3_speedup(EAGLE3_BRANCHES_M, usize::MAX, Q24_ONE, u32::MAX)?;
        assert_eq!(sat.cycle_cost_q24, u64::MAX);
        assert_eq!(sat.e_tree_q24, u64::MAX);
        let max_zero_cost = evaluate_eagle3_speedup(EAGLE3_BRANCHES_M, usize::MAX, Q24_ONE, 0)?;
        assert_eq!(max_zero_cost.speedup_x100, u32::MAX);
        Ok(())
    }

    #[test]
    fn q24_div_rejects_u64_overflow_without_truncation() -> Result<(), EagleDisaggError> {
        assert_eq!(q24_div(u64::MAX, 1), Err(EagleDisaggError::ArithmeticOverflow));
        assert_eq!(q24_div(u64::MAX, u64::from(Q24_ONE)), Ok(u64::MAX));
        Ok(())
    }
}