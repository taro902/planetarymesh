use crate::field_ext2::Ext2;
use crate::multilinear_sumcheck::{ProductSumcheckProof, eval_mle, prove_product_sumcheck, verify_product_sumcheck};
use crate::transcript_blake3::FiatShamirTranscript;
use alloc::vec::Vec;

pub const BISECTION_ARITY: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinearizedEvalClaim {
    pub commitment_root: [u8; 32],
    pub point: Vec<Ext2>,
    pub value: Ext2,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldedAccumulator {
    pub num_folded: u64,
    pub combined_root: [u8; 32],
    pub point: Vec<Ext2>,
    pub claimed_value: Ext2,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldingStepProof {
    pub challenge_rho: Ext2,
    pub cross_sumcheck: ProductSumcheckProof,
    pub folded_eval_lhs: Ext2,
    pub folded_eval_rhs: Ext2,
}

pub fn fold_two_eval_claims(
    acc: &FoldedAccumulator,
    incoming: &LinearizedEvalClaim,
    poly_acc: &[Ext2],
    poly_in: &[Ext2],
    transcript: &mut FiatShamirTranscript,
) -> Option<(FoldedAccumulator, Vec<Ext2>, FoldingStepProof)> {
    let n = poly_acc.len();
    if n == 0 || n != poly_in.len() || !n.is_power_of_two() {
        return None;
    }
    if acc.point.len() != incoming.point.len()
        || 1usize.checked_shl(acc.point.len() as u32) != Some(n)
        || acc.point.len() >= usize::BITS as usize
    {
        return None;
    }
    if eval_mle(poly_acc, &acc.point)? != acc.claimed_value {
        return None;
    }
    if eval_mle(poly_in, &incoming.point)? != incoming.value {
        return None;
    }

    transcript.absorb_root(0x50, &acc.combined_root);
    transcript.absorb_ext2(0x51, acc.claimed_value);
    transcript.absorb_root(0x52, &incoming.commitment_root);
    transcript.absorb_ext2(0x53, incoming.value);
    let rho = transcript.challenge_ext2(0x54);

    let mut folded_poly = Vec::with_capacity(n);
    for i in 0..n {
        folded_poly.push(poly_acc[i].add(rho.mul(poly_in[i])));
    }
    let ones = alloc::vec![Ext2::ONE; n];
    let (_sum_val, cross_sumcheck) = prove_product_sumcheck(&folded_poly, &ones, transcript)?;

    let mut new_point = Vec::with_capacity(acc.point.len());
    for _ in 0..acc.point.len() {
        new_point.push(transcript.challenge_ext2(0x55));
    }
    let folded_eval_lhs = eval_mle(poly_acc, &new_point)?;
    let folded_eval_rhs = eval_mle(poly_in, &new_point)?;
    let new_value = folded_eval_lhs.add(rho.mul(folded_eval_rhs));

    let mut root_mix = [0u8; 80];
    root_mix[..32].copy_from_slice(&acc.combined_root);
    root_mix[32..64].copy_from_slice(&incoming.commitment_root);
    root_mix[64..80].copy_from_slice(&rho.to_le_bytes());
    let combined_root = crate::transcript_blake3::blake3_hash(&root_mix);

    let next_acc = FoldedAccumulator {
        num_folded: acc.num_folded.saturating_add(1),
        combined_root,
        point: new_point,
        claimed_value: new_value,
    };
    Some((
        next_acc,
        folded_poly,
        FoldingStepProof {
            challenge_rho: rho,
            cross_sumcheck,
            folded_eval_lhs,
            folded_eval_rhs,
        },
    ))
}

pub fn verify_folding_step(
    acc: &FoldedAccumulator,
    incoming: &LinearizedEvalClaim,
    next_acc: &FoldedAccumulator,
    claimed_poly_sum: Ext2,
    proof: &FoldingStepProof,
    transcript: &mut FiatShamirTranscript,
) -> bool {
    if acc.point.len() != incoming.point.len() || next_acc.point.len() != acc.point.len() {
        return false;
    }
    transcript.absorb_root(0x50, &acc.combined_root);
    transcript.absorb_ext2(0x51, acc.claimed_value);
    transcript.absorb_root(0x52, &incoming.commitment_root);
    transcript.absorb_ext2(0x53, incoming.value);
    let rho = transcript.challenge_ext2(0x54);
    if rho != proof.challenge_rho {
        return false;
    }
    if verify_product_sumcheck(
        claimed_poly_sum,
        acc.point.len(),
        &proof.cross_sumcheck,
        transcript,
    )
    .is_none()
    {
        return false;
    }
    for &p in next_acc.point.iter() {
        if transcript.challenge_ext2(0x55) != p {
            return false;
        }
    }
    let expected_val = proof.folded_eval_lhs.add(rho.mul(proof.folded_eval_rhs));
    let mut root_mix = [0u8; 80];
    root_mix[..32].copy_from_slice(&acc.combined_root);
    root_mix[32..64].copy_from_slice(&incoming.commitment_root);
    root_mix[64..80].copy_from_slice(&rho.to_le_bytes());
    let expected_root = crate::transcript_blake3::blake3_hash(&root_mix);
    next_acc.claimed_value == expected_val
        && next_acc.combined_root == expected_root
        && next_acc.num_folded == acc.num_folded.saturating_add(1)
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Bisection16State {
    pub lo: u64,
    pub hi: u64,
    pub rounds_taken: u32,
}

impl Bisection16State {
    pub const fn new(total_ops: u64) -> Self {
        Self {
            lo: 0,
            hi: total_ops,
            rounds_taken: 0,
        }
    }

    pub const fn is_localized(self) -> bool {
        self.hi.saturating_sub(self.lo) <= 1
    }

    pub const fn boundaries(self) -> [u64; BISECTION_ARITY + 1] {
        let mut pts = [0u64; BISECTION_ARITY + 1];
        let span = self.hi.saturating_sub(self.lo) as u128;
        let mut idx = 0usize;
        while idx <= BISECTION_ARITY {
            let off = ((span * (idx as u128)) / (BISECTION_ARITY as u128)) as u64;
            pts[idx] = self.lo.saturating_add(off);
            idx += 1;
        }
        pts[BISECTION_ARITY] = self.hi;
        pts
    }

    pub const fn narrow(self, worker_digests: &[[u8; 32]; BISECTION_ARITY + 1], auditor_digests: &[[u8; 32]; BISECTION_ARITY + 1]) -> Option<Self> {
        if self.is_localized() {
            return Some(self);
        }
        let pts = self.boundaries();
        let mut seg = 0usize;
        while seg < BISECTION_ARITY {
            let mut eq = true;
            let mut b = 0usize;
            while b < 32 {
                if worker_digests[seg + 1][b] != auditor_digests[seg + 1][b] {
                    eq = false;
                }
                b += 1;
            }
            if !eq {
                return Some(Self {
                    lo: pts[seg],
                    hi: pts[seg + 1],
                    rounds_taken: self.rounds_taken + 1,
                });
            }
            seg += 1;
        }
        None
    }

    pub const fn max_rounds_for_ops(total_ops: u64) -> u32 {
        let mut span = total_ops;
        let mut rounds = 0u32;
        while span > 1 {
            span = span.div_ceil(BISECTION_ARITY as u64);
            rounds += 1;
        }
        rounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bisection_16ary_localizes_2pow20_in_5_rounds() {
        assert_eq!(Bisection16State::max_rounds_for_ops(1 << 20), 5);
        let fault_op = 731_942u64;
        let mut st = Bisection16State::new(1 << 20);
        while !st.is_localized() {
            let pts = st.boundaries();
            let mut w_dig = [[0u8; 32]; BISECTION_ARITY + 1];
            let mut a_dig = [[0u8; 32]; BISECTION_ARITY + 1];
            for i in 0..=BISECTION_ARITY {
                a_dig[i][0] = (pts[i] & 0xFF) as u8;
                w_dig[i][0] = a_dig[i][0];
                if pts[i] >= fault_op {
                    w_dig[i][1] = 0xAA;
                }
            }
            let Some(next) = st.narrow(&w_dig, &a_dig) else {
                assert!(core::hint::black_box(false));
                return;
            };
            st = next;
        }
        assert_eq!(st.rounds_taken, 5);
        assert!(st.lo < fault_op && fault_op <= st.hi);
    }

    #[test]
    fn hypernova_folding_step_verifies_cleanly() {
        let p_acc: Vec<Ext2> = (0u64..16).map(|i| Ext2::new(i + 1, i * 3 + 2)).collect();
        let p_in: Vec<Ext2> = (0u64..16).map(|i| Ext2::new(i * 5 + 7, i + 11)).collect();
        let pt = alloc::vec![Ext2::from_base(3), Ext2::from_base(5), Ext2::from_base(7), Ext2::from_base(11)];
        let Some(v_acc) = eval_mle(&p_acc, &pt) else {
            assert!(core::hint::black_box(false));
            return;
        };
        let Some(v_in) = eval_mle(&p_in, &pt) else {
            assert!(core::hint::black_box(false));
            return;
        };
        let acc = FoldedAccumulator {
            num_folded: 1,
            combined_root: [0x11; 32],
            point: pt.clone(),
            claimed_value: v_acc,
        };
        let inc = LinearizedEvalClaim {
            commitment_root: [0x22; 32],
            point: pt,
            value: v_in,
        };
        let mut tp = FiatShamirTranscript::new(b"fold-test");
        let Some((next_acc, folded_poly, step_proof)) =
            fold_two_eval_claims(&acc, &inc, &p_acc, &p_in, &mut tp)
        else {
            assert!(core::hint::black_box(false));
            return;
        };
        let mut poly_sum = Ext2::ZERO;
        for &e in folded_poly.iter() {
            poly_sum = poly_sum.add(e);
        }
        let mut tv = FiatShamirTranscript::new(b"fold-test");
        assert!(verify_folding_step(
            &acc,
            &inc,
            &next_acc,
            poly_sum,
            &step_proof,
            &mut tv
        ));
    }

    #[test]
    fn prop_bisection16_all_boundary_fault_positions() {
        for &fault_op in &[1u64, 2, 16, 65_535, 65_536, 1_048_575, 1_048_576] {
            let mut st = Bisection16State::new(1 << 20);
            while !st.is_localized() {
                let pts = st.boundaries();
                let mut w_dig = [[0u8; 32]; BISECTION_ARITY + 1];
                let mut a_dig = [[0u8; 32]; BISECTION_ARITY + 1];
                for i in 0..=BISECTION_ARITY {
                    if pts[i] >= fault_op {
                        w_dig[i][0] = 0x55;
                    }
                    a_dig[i][0] = 0x00;
                }
                let Some(next) = st.narrow(&w_dig, &a_dig) else {
                    assert!(core::hint::black_box(false));
                    return;
                };
                st = next;
            }
            assert!(st.rounds_taken <= 5);
            assert!(st.lo < fault_op && fault_op <= st.hi);
        }
        assert_eq!(Bisection16State::max_rounds_for_ops(0), 0);
        assert_eq!(Bisection16State::max_rounds_for_ops(1), 0);
        assert_eq!(Bisection16State::max_rounds_for_ops(16), 1);
        assert_eq!(Bisection16State::max_rounds_for_ops(17), 2);
    }
}