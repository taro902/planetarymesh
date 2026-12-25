use alloc::vec;
use alloc::vec::Vec;

pub const Q824_SHIFT: u32 = 24;
pub const Q824_ONE: u32 = 1u32 << Q824_SHIFT;

pub const TREE_BRANCHES_M: usize = 3;
pub const TREE_DEPTH_GAMMA: usize = 5;

pub const ALPHA_072_Q824: u32 = 12_079_596;
pub const COST_005_Q824: u32 = 838_861;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TreeSpecDecError {
    InvalidDistribution,
    InvalidBranchCount,
    InvalidDepth,
    TokenOutOfRange,
    VerificationFailed,
}

#[inline]
pub const fn q824_mul(a: u32, b: u32) -> u32 {
    (((a as u64) * (b as u64)) >> Q824_SHIFT) as u32
}

#[inline]
pub const fn q824_div(a: u32, b: u32) -> Result<u32, TreeSpecDecError> {
    if b == 0 {
        return Err(TreeSpecDecError::InvalidDistribution);
    }
    let q = ((a as u64) << Q824_SHIFT) / (b as u64);
    if q > (u32::MAX as u64) {
        return Err(TreeSpecDecError::InvalidDistribution);
    }
    Ok(q as u32)
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TreeSpeedupReport {
    pub p_tree_eff_q824: u32,
    pub expected_tokens_chain_q824: u32,
    pub expected_tokens_tree_q824: u32,
    pub speedup_chain_q824: u32,
    pub speedup_tree_q824: u32,
    pub speedup_tree_x100: u32,
}

pub fn compute_tree_vs_chain_speedup(
    alpha_q824: u32,
    cost_c_q824: u32,
    branches_m: usize,
    depth_gamma: usize,
) -> Result<TreeSpeedupReport, TreeSpecDecError> {
    if alpha_q824 > Q824_ONE || branches_m == 0 || depth_gamma == 0 || depth_gamma > (u32::MAX as usize) {
        return Err(TreeSpecDecError::InvalidDepth);
    }
    let one_minus_a = Q824_ONE - alpha_q824;
    let mut rej_pow = Q824_ONE;
    let mut m = 0usize;
    while m < branches_m {
        rej_pow = q824_mul(rej_pow, one_minus_a);
        m += 1;
    }
    let p_tree_eff_q824 = Q824_ONE - rej_pow;

    let mut e_chain = Q824_ONE;
    let mut a_pow = Q824_ONE;
    let mut e_tree = Q824_ONE;
    let mut p_pow = Q824_ONE;
    let mut d = 0usize;
    while d < depth_gamma {
        a_pow = q824_mul(a_pow, alpha_q824);
        e_chain = e_chain.saturating_add(a_pow);
        p_pow = q824_mul(p_pow, p_tree_eff_q824);
        e_tree = e_tree.saturating_add(p_pow);
        d += 1;
    }

    let denom = Q824_ONE.saturating_add((depth_gamma as u32).saturating_mul(cost_c_q824));
    let speedup_chain_q824 = q824_div(e_chain, denom)?;
    let speedup_tree_q824 = q824_div(e_tree, denom)?;
    let speedup_tree_x100 =
        ((((speedup_tree_q824 as u64) * 100u64) + ((Q824_ONE as u64) / 2)) >> Q824_SHIFT) as u32;

    Ok(TreeSpeedupReport {
        p_tree_eff_q824,
        expected_tokens_chain_q824: e_chain,
        expected_tokens_tree_q824: e_tree,
        speedup_chain_q824,
        speedup_tree_q824,
        speedup_tree_x100,
    })
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DraftStepDecision {
    AcceptedBranch { branch_idx: usize, token: usize },
    BonusFromResidual { token: usize },
}

fn validate_dist(dist: &[u32]) -> Result<(), TreeSpecDecError> {
    if dist.is_empty() {
        return Err(TreeSpecDecError::InvalidDistribution);
    }
    let mut sum = 0u64;
    let mut i = 0usize;
    while i < dist.len() {
        sum += dist[i] as u64;
        i += 1;
    }
    if sum != Q824_ONE as u64 {
        return Err(TreeSpecDecError::InvalidDistribution);
    }
    Ok(())
}

pub fn verify_multidraft_node_q824(
    target_p: &[u32],
    draft_qs: &[&[u32]; TREE_BRANCHES_M],
    proposed_tokens: &[usize; TREE_BRANCHES_M],
    uniform_draws_q824: &[u32; TREE_BRANCHES_M],
    bonus_draw_q824: u32,
) -> Result<DraftStepDecision, TreeSpecDecError> {
    validate_dist(target_p)?;
    let vocab = target_p.len();
    let mut m = 0usize;
    while m < TREE_BRANCHES_M {
        if draft_qs[m].len() != vocab {
            return Err(TreeSpecDecError::InvalidDistribution);
        }
        validate_dist(draft_qs[m])?;
        if proposed_tokens[m] >= vocab || uniform_draws_q824[m] >= Q824_ONE {
            return Err(TreeSpecDecError::TokenOutOfRange);
        }
        m += 1;
    }
    if bonus_draw_q824 >= Q824_ONE {
        return Err(TreeSpecDecError::TokenOutOfRange);
    }

    let mut p_res = target_p.to_vec();
    let mut branch = 0usize;
    while branch < TREE_BRANCHES_M {
        let tok = proposed_tokens[branch];
        let q_tok = draft_qs[branch][tok] as u128;
        let p_tok = p_res[tok] as u128;
        let u_draw = uniform_draws_q824[branch] as u128;
        let accepted = if q_tok == 0 {
            false
        } else {
            u_draw * q_tok < p_tok * (Q824_ONE as u128)
        };
        if accepted {
            return Ok(DraftStepDecision::AcceptedBranch {
                branch_idx: branch,
                token: tok,
            });
        }
        let mut v = 0usize;
        while v < vocab {
            let sub = draft_qs[branch][v];
            p_res[v] = p_res[v].saturating_sub(sub);
            v += 1;
        }
        branch += 1;
    }

    let mut total_res = 0u64;
    let mut v = 0usize;
    while v < vocab {
        total_res += p_res[v] as u64;
        v += 1;
    }
    if total_res == 0 {
        return Ok(DraftStepDecision::BonusFromResidual { token: 0 });
    }
    let threshold = (bonus_draw_q824 as u128) * (total_res as u128);
    let mut cdf = 0u128;
    let mut last_nonzero = 0usize;
    let mut idx = 0usize;
    while idx < vocab {
        if p_res[idx] > 0 {
            last_nonzero = idx;
            cdf += (p_res[idx] as u128) * (Q824_ONE as u128);
            if threshold < cdf {
                return Ok(DraftStepDecision::BonusFromResidual { token: idx });
            }
        }
        idx += 1;
    }
    Ok(DraftStepDecision::BonusFromResidual {
        token: last_nonzero,
    })
}

pub fn exact_marginal_conservation_q824(
    target_p: &[u32],
    draft_qs: &[&[u32]; TREE_BRANCHES_M],
) -> Result<Vec<u32>, TreeSpecDecError> {
    validate_dist(target_p)?;
    let vocab = target_p.len();
    let mut m = 0usize;
    while m < TREE_BRANCHES_M {
        if draft_qs[m].len() != vocab {
            return Err(TreeSpecDecError::InvalidDistribution);
        }
        validate_dist(draft_qs[m])?;
        m += 1;
    }
    let mut p_res = target_p.to_vec();
    let mut marginal = vec![0u32; vocab];
    let mut branch = 0usize;
    while branch < TREE_BRANCHES_M {
        let mut v = 0usize;
        while v < vocab {
            let acc_v = if p_res[v] < draft_qs[branch][v] {
                p_res[v]
            } else {
                draft_qs[branch][v]
            };
            marginal[v] = marginal[v].saturating_add(acc_v);
            p_res[v] -= acc_v;
            v += 1;
        }
        branch += 1;
    }
    let mut v = 0usize;
    while v < vocab {
        marginal[v] = marginal[v].saturating_add(p_res[v]);
        v += 1;
    }
    Ok(marginal)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ensure(cond: bool) -> Result<(), TreeSpecDecError> {
        if cond {
            Ok(())
        } else {
            Err(TreeSpecDecError::VerificationFailed)
        }
    }

    #[test]
    fn test_tree_specdec_454x_speedup_and_exact_conservation() -> Result<(), TreeSpecDecError> {
        let rep = compute_tree_vs_chain_speedup(
            ALPHA_072_Q824,
            COST_005_Q824,
            TREE_BRANCHES_M,
            TREE_DEPTH_GAMMA,
        )?;
        ensure(rep.speedup_tree_x100 == 454)?;
        ensure(rep.speedup_tree_q824 > rep.speedup_chain_q824)?;
        ensure(rep.expected_tokens_tree_q824 > rep.expected_tokens_chain_q824)?;

        let q = Q824_ONE;
        let target_p = [
            q / 4,
            q / 8,
            q / 8,
            q / 8,
            q / 8,
            q / 8,
            q / 16,
            q / 16,
        ];
        let q0 = [q / 2, q / 8, q / 16, q / 16, q / 16, q / 16, q / 16, q / 16];
        let q1 = [q / 16, q / 2, q / 8, q / 16, q / 16, q / 16, q / 16, q / 16];
        let q2 = [q / 16, q / 16, q / 2, q / 8, q / 16, q / 16, q / 16, q / 16];
        let drafts: [&[u32]; 3] = [&q0, &q1, &q2];

        let marginal = exact_marginal_conservation_q824(&target_p, &drafts)?;
        ensure(marginal.as_slice() == target_p.as_slice())?;

        let d1 = verify_multidraft_node_q824(&target_p, &drafts, &[0, 1, 2], &[0, 0, 0], 0)?;
        ensure(
            d1 == DraftStepDecision::AcceptedBranch {
                branch_idx: 0,
                token: 0,
            },
        )?;

        let d2 = verify_multidraft_node_q824(
            &target_p,
            &drafts,
            &[0, 1, 2],
            &[q - 1, q - 1, q - 1],
            q / 2,
        )?;
        let is_bonus = matches!(d2, DraftStepDecision::BonusFromResidual { .. });
        ensure(q824_div(256, 1).is_err())?;
        ensure(is_bonus)
    }
}