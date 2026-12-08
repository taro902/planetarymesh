use alloc::vec;
use alloc::vec::Vec;

use crate::ccs_instance::{
    CcsInstance, CcsWitness, LinearizedCcsInstance, build_eq_table, check_ccs_satisfied, eq_eval,
    eval_ccs_deg3_row, eval_ccs_matrices, validate_4ary_dag_intervals, validate_nu,
};
use crate::{
    Fp61, Fp61Ext2, INV4_FP61, INV24_FP61, K_ARY, NEG_INV6_FP61, PcdError, blake3_hash_32,
    digest_to_ext2,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Deg4SumcheckRound {
    pub y0: Fp61Ext2,
    pub y2: Fp61Ext2,
    pub y3: Fp61Ext2,
    pub y4: Fp61Ext2,
}

impl Deg4SumcheckRound {
    pub const WIRE_LEN: usize = 64;

    pub fn eval_at(&self, claim: Fp61Ext2, r: Fp61Ext2) -> Fp61Ext2 {
        let y1 = claim.sub(self.y0);
        let ys = [self.y0, y1, self.y2, self.y3, self.y4];
        let r0 = r;
        let r1 = r.sub(Fp61Ext2::ONE);
        let r2 = r.sub(Fp61Ext2::from_base(Fp61::TWO));
        let r3 = r.sub(Fp61Ext2::from_base(Fp61::THREE));
        let four = Fp61::from_u64_reduced(4);
        let r4 = r.sub(Fp61Ext2::from_base(four));

        let inv24 = Fp61::from_u64_reduced(INV24_FP61);
        let neg_inv6 = Fp61::from_u64_reduced(NEG_INV6_FP61);
        let inv4 = Fp61::from_u64_reduced(INV4_FP61);

        let l0 = r1.mul(r2).mul(r3.mul(r4)).mul_base(inv24);
        let l1 = r0.mul(r2).mul(r3.mul(r4)).mul_base(neg_inv6);
        let l2 = r0.mul(r1).mul(r3.mul(r4)).mul_base(inv4);
        let l3 = r0.mul(r1).mul(r2.mul(r4)).mul_base(neg_inv6);
        let l4 = r0.mul(r1).mul(r2.mul(r3)).mul_base(inv24);

        l0.mul(ys[0])
            .add(l1.mul(ys[1]))
            .add(l2.mul(ys[2]))
            .add(l3.mul(ys[3]))
            .add(l4.mul(ys[4]))
    }

    pub fn to_bytes(&self) -> [u8; Self::WIRE_LEN] {
        let mut out = [0u8; Self::WIRE_LEN];
        let b0 = self.y0.to_le_bytes();
        let b2 = self.y2.to_le_bytes();
        let b3 = self.y3.to_le_bytes();
        let b4 = self.y4.to_le_bytes();
        let mut i = 0usize;
        while i < 16 {
            out[i] = b0[i];
            out[16 + i] = b2[i];
            out[32 + i] = b3[i];
            out[48 + i] = b4[i];
            i += 1;
        }
        out
    }

    pub fn from_bytes(inp: &[u8]) -> Result<Self, PcdError> {
        if inp.len() < Self::WIRE_LEN {
            return Err(PcdError::InvalidProofEncoding);
        }
        let mut b0 = [0u8; 16];
        let mut b2 = [0u8; 16];
        let mut b3 = [0u8; 16];
        let mut b4 = [0u8; 16];
        let mut i = 0usize;
        while i < 16 {
            b0[i] = inp[i];
            b2[i] = inp[16 + i];
            b3[i] = inp[32 + i];
            b4[i] = inp[48 + i];
            i += 1;
        }
        Ok(Self {
            y0: Fp61Ext2::from_le_bytes(&b0)?,
            y2: Fp61Ext2::from_le_bytes(&b2)?,
            y3: Fp61Ext2::from_le_bytes(&b3)?,
            y4: Fp61Ext2::from_le_bytes(&b4)?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HyperNova4AryFoldProof {
    pub nu: usize,
    pub rounds: Vec<Deg4SumcheckRound>,
    pub theta_claims: [[Fp61Ext2; 3]; K_ARY],
}

fn transcript_seed_from_instances(instances: &[CcsInstance; K_ARY]) -> [u8; 32] {
    let mut buf = Vec::with_capacity(4 + K_ARY * 120);
    buf.extend_from_slice(&[b'H', b'N', b'4', instances[0].nu as u8]);
    let mut k = 0usize;
    while k < K_ARY {
        buf.push(instances[k].role as u8);
        buf.extend_from_slice(&instances[k].epoch.to_be_bytes());
        buf.extend_from_slice(&instances[k].interval.dag_depth.to_be_bytes());
        buf.extend_from_slice(&instances[k].interval.leaf_span_start.to_be_bytes());
        buf.extend_from_slice(&instances[k].interval.leaf_span_end.to_be_bytes());
        buf.extend_from_slice(&instances[k].commitment);
        let mut j = 0usize;
        while j < 4 {
            buf.extend_from_slice(&instances[k].public_io[j].to_le_bytes());
            j += 1;
        }
        k += 1;
    }
    blake3_hash_32(&buf)
}

fn derive_indexed_challenge(state: &[u8; 32], tag: u8, idx: u32) -> Fp61Ext2 {
    let mut msg = [0u8; 37];
    let mut i = 0usize;
    while i < 32 {
        msg[i] = state[i];
        i += 1;
    }
    msg[32] = tag;
    let ib = idx.to_be_bytes();
    msg[33] = ib[0];
    msg[34] = ib[1];
    msg[35] = ib[2];
    msg[36] = ib[3];
    let d = blake3_hash_32(&msg);
    digest_to_ext2(&d)
}

fn absorb_round(state: &[u8; 32], round_idx: usize, round: &Deg4SumcheckRound) -> [u8; 32] {
    let mut msg = [0u8; 32 + 4 + Deg4SumcheckRound::WIRE_LEN];
    let mut i = 0usize;
    while i < 32 {
        msg[i] = state[i];
        i += 1;
    }
    let rb = (round_idx as u32).to_be_bytes();
    msg[32] = rb[0];
    msg[33] = rb[1];
    msg[34] = rb[2];
    msg[35] = rb[3];
    let payload = round.to_bytes();
    let mut j = 0usize;
    while j < Deg4SumcheckRound::WIRE_LEN {
        msg[36 + j] = payload[j];
        j += 1;
    }
    blake3_hash_32(&msg)
}

fn absorb_thetas(state: &[u8; 32], thetas: &[[Fp61Ext2; 3]; K_ARY]) -> [u8; 32] {
    let mut msg = [0u8; 32 + K_ARY * 3 * 16];
    let mut i = 0usize;
    while i < 32 {
        msg[i] = state[i];
        i += 1;
    }
    let mut offset = 32usize;
    let mut k = 0usize;
    while k < K_ARY {
        let mut m = 0usize;
        while m < 3 {
            let b = thetas[k][m].to_le_bytes();
            let mut j = 0usize;
            while j < 16 {
                msg[offset + j] = b[j];
                j += 1;
            }
            offset += 16;
            m += 1;
        }
        k += 1;
    }
    blake3_hash_32(&msg)
}

#[inline]
fn extrap_linear(lo: Fp61Ext2, hi: Fp61Ext2, t: u64) -> Fp61Ext2 {
    if t == 0 {
        lo
    } else if t == 1 {
        hi
    } else {
        let diff = hi.sub(lo);
        lo.add(diff.mul_base(Fp61::from_u64_reduced(t)))
    }
}

fn fold_table(tbl: &[Fp61Ext2], r: Fp61Ext2) -> Vec<Fp61Ext2> {
    let half = tbl.len() / 2;
    let mut out = Vec::with_capacity(half);
    let mut i = 0usize;
    while i < half {
        let lo = tbl[2 * i];
        let hi = tbl[2 * i + 1];
        out.push(lo.add(r.mul(hi.sub(lo))));
        i += 1;
    }
    out
}

pub fn prove_hypernova_4ary_fold(
    instances: &[CcsInstance; K_ARY],
    witnesses: &[CcsWitness; K_ARY],
) -> Result<(HyperNova4AryFoldProof, LinearizedCcsInstance, Vec<Fp61Ext2>), PcdError> {
    let nu = instances[0].nu;
    let n = validate_nu(nu)?;
    let mut intervals = [instances[0].interval; K_ARY];
    let mut k = 0usize;
    while k < K_ARY {
        if instances[k].nu != nu || witnesses[k].z.len() != n {
            return Err(PcdError::InvalidDimension);
        }
        check_ccs_satisfied(nu, &witnesses[k])?;
        intervals[k] = instances[k].interval;
        k += 1;
    }
    let parent_interval = validate_4ary_dag_intervals(&intervals)?;

    let mut state = transcript_seed_from_instances(instances);
    let mut beta = Vec::with_capacity(nu);
    let mut j = 0usize;
    while j < nu {
        beta.push(derive_indexed_challenge(&state, b'B', j as u32));
        j += 1;
    }
    let gamma = derive_indexed_challenge(&state, b'G', 0);
    let mut gamma_pows = [Fp61Ext2::ONE; K_ARY];
    let mut gp = 1usize;
    while gp < K_ARY {
        gamma_pows[gp] = gamma_pows[gp - 1].mul(gamma);
        gp += 1;
    }

    let mut eq_tbl = build_eq_table(&beta);
    let mut a_tbls: [Vec<Fp61Ext2>; K_ARY] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let mut b_tbls: [Vec<Fp61Ext2>; K_ARY] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let mut c_tbls: [Vec<Fp61Ext2>; K_ARY] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let mut idx_k = 0usize;
    while idx_k < K_ARY {
        let (m0, m1, m2) = eval_ccs_matrices(nu, &witnesses[idx_k].z)?;
        a_tbls[idx_k] = m0;
        b_tbls[idx_k] = m1;
        c_tbls[idx_k] = m2;
        idx_k += 1;
    }

    let mut rounds = Vec::with_capacity(nu);
    let mut r_x = Vec::with_capacity(nu);
    let mut round_idx = 0usize;
    while round_idx < nu {
        let half = eq_tbl.len() / 2;
        let mut evals = [Fp61Ext2::ZERO; 5];
        let mut pair = 0usize;
        while pair < half {
            let eq_lo = eq_tbl[2 * pair];
            let eq_hi = eq_tbl[2 * pair + 1];
            let mut t = 0usize;
            while t < 5 {
                let eq_t = extrap_linear(eq_lo, eq_hi, t as u64);
                let mut inner = Fp61Ext2::ZERO;
                let mut inst = 0usize;
                while inst < K_ARY {
                    let a_t = extrap_linear(
                        a_tbls[inst][2 * pair],
                        a_tbls[inst][2 * pair + 1],
                        t as u64,
                    );
                    let b_t = extrap_linear(
                        b_tbls[inst][2 * pair],
                        b_tbls[inst][2 * pair + 1],
                        t as u64,
                    );
                    let c_t = extrap_linear(
                        c_tbls[inst][2 * pair],
                        c_tbls[inst][2 * pair + 1],
                        t as u64,
                    );
                    let row = eval_ccs_deg3_row(a_t, b_t, c_t);
                    inner = inner.add(gamma_pows[inst].mul(row));
                    inst += 1;
                }
                evals[t] = evals[t].add(eq_t.mul(inner));
                t += 1;
            }
            pair += 1;
        }
        let r_msg = Deg4SumcheckRound {
            y0: evals[0],
            y2: evals[2],
            y3: evals[3],
            y4: evals[4],
        };
        state = absorb_round(&state, round_idx, &r_msg);
        let r_j = derive_indexed_challenge(&state, b'R', round_idx as u32);
        eq_tbl = fold_table(&eq_tbl, r_j);
        let mut inst = 0usize;
        while inst < K_ARY {
            a_tbls[inst] = fold_table(&a_tbls[inst], r_j);
            b_tbls[inst] = fold_table(&b_tbls[inst], r_j);
            c_tbls[inst] = fold_table(&c_tbls[inst], r_j);
            inst += 1;
        }
        rounds.push(r_msg);
        r_x.push(r_j);
        round_idx += 1;
    }

    let mut theta_claims = [[Fp61Ext2::ZERO; 3]; K_ARY];
    let mut inst = 0usize;
    while inst < K_ARY {
        theta_claims[inst][0] = a_tbls[inst][0];
        theta_claims[inst][1] = b_tbls[inst][0];
        theta_claims[inst][2] = c_tbls[inst][0];
        inst += 1;
    }

    state = absorb_thetas(&state, &theta_claims);
    let rho = derive_indexed_challenge(&state, b'F', 0);
    let mut rho_pows = [Fp61Ext2::ONE; K_ARY];
    let mut rp = 1usize;
    while rp < K_ARY {
        rho_pows[rp] = rho_pows[rp - 1].mul(rho);
        rp += 1;
    }

    let mut folded_z = vec![Fp61Ext2::ZERO; n];
    let mut idx = 0usize;
    while idx < n {
        let mut acc = Fp61Ext2::ZERO;
        let mut inst_k = 0usize;
        while inst_k < K_ARY {
            acc = acc.add(rho_pows[inst_k].mul(witnesses[inst_k].z[idx]));
            inst_k += 1;
        }
        folded_z[idx] = acc;
        idx += 1;
    }

    let mut v_evals = [Fp61Ext2::ZERO; 3];
    let mut m = 0usize;
    while m < 3 {
        let mut acc = Fp61Ext2::ZERO;
        let mut inst_k = 0usize;
        while inst_k < K_ARY {
            acc = acc.add(rho_pows[inst_k].mul(theta_claims[inst_k][m]));
            inst_k += 1;
        }
        v_evals[m] = acc;
        m += 1;
    }

    let mut u_scalar = Fp61Ext2::ZERO;
    let mut uk = 0usize;
    while uk < K_ARY {
        u_scalar = u_scalar.add(rho_pows[uk]);
        uk += 1;
    }

    let proof = HyperNova4AryFoldProof {
        nu,
        rounds,
        theta_claims,
    };
    let folded_lccs = LinearizedCcsInstance {
        nu,
        epoch: instances[0].epoch.saturating_add(1),
        interval: parent_interval,
        commitment: state,
        r_x,
        v_evals,
        u_scalar,
    };
    Ok((proof, folded_lccs, folded_z))
}

pub fn verify_hypernova_4ary_fold(
    instances: &[CcsInstance; K_ARY],
    proof: &HyperNova4AryFoldProof,
) -> Result<LinearizedCcsInstance, PcdError> {
    let nu = instances[0].nu;
    let _ = validate_nu(nu)?;
    if proof.nu != nu || proof.rounds.len() != nu {
        return Err(PcdError::InvalidDimension);
    }
    let mut intervals = [instances[0].interval; K_ARY];
    let mut k = 0usize;
    while k < K_ARY {
        if instances[k].nu != nu {
            return Err(PcdError::InvalidDimension);
        }
        intervals[k] = instances[k].interval;
        k += 1;
    }
    let parent_interval = validate_4ary_dag_intervals(&intervals)?;

    let mut state = transcript_seed_from_instances(instances);
    let mut beta = Vec::with_capacity(nu);
    let mut j = 0usize;
    while j < nu {
        beta.push(derive_indexed_challenge(&state, b'B', j as u32));
        j += 1;
    }
    let gamma = derive_indexed_challenge(&state, b'G', 0);
    let mut gamma_pows = [Fp61Ext2::ONE; K_ARY];
    let mut gp = 1usize;
    while gp < K_ARY {
        gamma_pows[gp] = gamma_pows[gp - 1].mul(gamma);
        gp += 1;
    }

    let mut claim = Fp61Ext2::ZERO;
    let mut r_x = Vec::with_capacity(nu);
    let mut round_idx = 0usize;
    while round_idx < nu {
        let r_msg = &proof.rounds[round_idx];
        state = absorb_round(&state, round_idx, r_msg);
        let r_j = derive_indexed_challenge(&state, b'R', round_idx as u32);
        claim = r_msg.eval_at(claim, r_j);
        r_x.push(r_j);
        round_idx += 1;
    }

    let eq_val = eq_eval(&beta, &r_x)?;
    let mut oracle_inner = Fp61Ext2::ZERO;
    let mut inst = 0usize;
    while inst < K_ARY {
        let row = eval_ccs_deg3_row(
            proof.theta_claims[inst][0],
            proof.theta_claims[inst][1],
            proof.theta_claims[inst][2],
        );
        oracle_inner = oracle_inner.add(gamma_pows[inst].mul(row));
        inst += 1;
    }
    if claim != eq_val.mul(oracle_inner) {
        return Err(PcdError::SumcheckVerificationFailed);
    }

    state = absorb_thetas(&state, &proof.theta_claims);
    let rho = derive_indexed_challenge(&state, b'F', 0);
    let mut rho_pows = [Fp61Ext2::ONE; K_ARY];
    let mut rp = 1usize;
    while rp < K_ARY {
        rho_pows[rp] = rho_pows[rp - 1].mul(rho);
        rp += 1;
    }

    let mut v_evals = [Fp61Ext2::ZERO; 3];
    let mut m = 0usize;
    while m < 3 {
        let mut acc = Fp61Ext2::ZERO;
        let mut inst_k = 0usize;
        while inst_k < K_ARY {
            acc = acc.add(rho_pows[inst_k].mul(proof.theta_claims[inst_k][m]));
            inst_k += 1;
        }
        v_evals[m] = acc;
        m += 1;
    }
    let mut u_scalar = Fp61Ext2::ZERO;
    let mut uk = 0usize;
    while uk < K_ARY {
        u_scalar = u_scalar.add(rho_pows[uk]);
        uk += 1;
    }

    Ok(LinearizedCcsInstance {
        nu,
        epoch: instances[0].epoch.saturating_add(1),
        interval: parent_interval,
        commitment: state,
        r_x,
        v_evals,
        u_scalar,
    })
}
