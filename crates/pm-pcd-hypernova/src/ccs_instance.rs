use alloc::vec;
use alloc::vec::Vec;

use crate::{
    Fp61, Fp61Ext2, K_ARY, NU_COMPAT, NU_PCD, PcdError, blake3_hash_32, digest_to_ext2,
};

pub const CCS_C0: Fp61 = Fp61::ONE;
pub const CCS_C1: Fp61 = Fp61::TWO;
pub const CCS_C2: Fp61 = Fp61::THREE;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CcsRole {
    MoeRouting = 0,
    DagBftQuorum = 1,
    OpfsPostAudit = 2,
    ParentEpochFold = 3,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DagInterval {
    pub dag_depth: u32,
    pub leaf_span_start: u64,
    pub leaf_span_end: u64,
    pub covered_leaves: u64,
}

impl DagInterval {
    pub const fn new(dag_depth: u32, leaf_span_start: u64) -> Result<Self, PcdError> {
        if dag_depth > 28 {
            return Err(PcdError::InvalidDagInterval);
        }
        let span = 1u64 << (2 * dag_depth);
        let end = match leaf_span_start.checked_add(span) {
            Some(v) => v,
            None => return Err(PcdError::InvalidDagInterval),
        };
        Ok(Self {
            dag_depth,
            leaf_span_start,
            leaf_span_end: end,
            covered_leaves: span,
        })
    }
}

pub fn validate_4ary_dag_intervals(
    children: &[DagInterval; K_ARY],
) -> Result<DagInterval, PcdError> {
    let d = children[0].dag_depth;
    if d >= 28 {
        return Err(PcdError::InvalidDagInterval);
    }
    let expected_child_span = 1u64 << (2 * d);
    let mut k = 0usize;
    while k < K_ARY {
        if children[k].dag_depth != d || children[k].covered_leaves != expected_child_span {
            return Err(PcdError::InvalidDagInterval);
        }
        let expected_end = match children[k].leaf_span_start.checked_add(expected_child_span) {
            Some(v) => v,
            None => return Err(PcdError::InvalidDagInterval),
        };
        if children[k].leaf_span_end != expected_end {
            return Err(PcdError::InvalidDagInterval);
        }
        if k > 0 && children[k].leaf_span_start != children[k - 1].leaf_span_end {
            return Err(PcdError::InvalidDagInterval);
        }
        k += 1;
    }
    let parent_span = 1u64 << (2 * (d + 1));
    let parent_start = children[0].leaf_span_start;
    let parent_end = children[K_ARY - 1].leaf_span_end;
    if parent_end.saturating_sub(parent_start) != parent_span {
        return Err(PcdError::InvalidDagInterval);
    }
    Ok(DagInterval {
        dag_depth: d + 1,
        leaf_span_start: parent_start,
        leaf_span_end: parent_end,
        covered_leaves: parent_span,
    })
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CcsInstance {
    pub role: CcsRole,
    pub nu: usize,
    pub epoch: u64,
    pub interval: DagInterval,
    pub commitment: [u8; 32],
    pub public_io: [Fp61Ext2; 4],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CcsWitness {
    pub z: Vec<Fp61Ext2>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinearizedCcsInstance {
    pub nu: usize,
    pub epoch: u64,
    pub interval: DagInterval,
    pub commitment: [u8; 32],
    pub r_x: Vec<Fp61Ext2>,
    pub v_evals: [Fp61Ext2; 3],
    pub u_scalar: Fp61Ext2,
}

#[inline]
pub fn validate_nu(nu: usize) -> Result<usize, PcdError> {
    if nu != NU_PCD && nu != NU_COMPAT {
        return Err(PcdError::InvalidNuParameter);
    }
    Ok(1usize << nu)
}

pub type CcsMatrixEval = (Vec<Fp61Ext2>, Vec<Fp61Ext2>, Vec<Fp61Ext2>);

pub fn eval_ccs_matrices(
    nu: usize,
    z: &[Fp61Ext2],
) -> Result<CcsMatrixEval, PcdError> {
    let n = validate_nu(nu)?;
    if z.len() != n {
        return Err(PcdError::InvalidDimension);
    }
    let q = n / 4;
    let mut m0 = vec![Fp61Ext2::ZERO; n];
    let mut m1 = vec![Fp61Ext2::ZERO; n];
    let mut m2 = vec![Fp61Ext2::ZERO; n];
    let mut i = 0usize;
    while i < n {
        let base = i % q;
        m0[i] = z[base];
        m1[i] = z[q + base];
        m2[i] = z[2 * q + base];
        i += 1;
    }
    Ok((m0, m1, m2))
}

#[inline]
pub const fn eval_ccs_deg3_row(a: Fp61Ext2, b: Fp61Ext2, c: Fp61Ext2) -> Fp61Ext2 {
    let term0 = a.mul(b).mul(c).mul_base(CCS_C0);
    let term1 = a.mul_base(CCS_C1);
    let term2 = b.mul_base(CCS_C2);
    term0.add(term1).add(term2)
}

pub fn check_ccs_satisfied(nu: usize, witness: &CcsWitness) -> Result<(), PcdError> {
    let (m0, m1, m2) = eval_ccs_matrices(nu, &witness.z)?;
    let mut i = 0usize;
    while i < m0.len() {
        if eval_ccs_deg3_row(m0[i], m1[i], m2[i]) != Fp61Ext2::ZERO {
            return Err(PcdError::CcsUnsatisfied);
        }
        i += 1;
    }
    Ok(())
}

pub fn eq_eval(beta: &[Fp61Ext2], r: &[Fp61Ext2]) -> Result<Fp61Ext2, PcdError> {
    if beta.len() != r.len() {
        return Err(PcdError::InvalidDimension);
    }
    let mut acc = Fp61Ext2::ONE;
    let mut i = 0usize;
    while i < beta.len() {
        let one_minus_b = Fp61Ext2::ONE.sub(beta[i]);
        let one_minus_r = Fp61Ext2::ONE.sub(r[i]);
        let factor = beta[i].mul(r[i]).add(one_minus_b.mul(one_minus_r));
        acc = acc.mul(factor);
        i += 1;
    }
    Ok(acc)
}

pub fn build_eq_table(beta: &[Fp61Ext2]) -> Vec<Fp61Ext2> {
    let mut tbl = vec![Fp61Ext2::ONE];
    let mut j = beta.len();
    while j > 0 {
        j -= 1;
        let bj = beta[j];
        let one_minus_bj = Fp61Ext2::ONE.sub(bj);
        let mut next = Vec::with_capacity(tbl.len() * 2);
        let mut i = 0usize;
        while i < tbl.len() {
            next.push(tbl[i].mul(one_minus_bj));
            next.push(tbl[i].mul(bj));
            i += 1;
        }
        tbl = next;
    }
    tbl
}

pub fn mle_eval(values: &[Fp61Ext2], r: &[Fp61Ext2]) -> Result<Fp61Ext2, PcdError> {
    if r.len() >= usize::BITS as usize {
        return Err(PcdError::InvalidDimension);
    }
    let expected_len = 1usize << r.len();
    if values.len() != expected_len {
        return Err(PcdError::InvalidDimension);
    }
    let mut cur = values.to_vec();
    let mut j = 0usize;
    while j < r.len() {
        let rj = r[j];
        let half = cur.len() / 2;
        let mut next = Vec::with_capacity(half);
        let mut i = 0usize;
        while i < half {
            let lo = cur[2 * i];
            let hi = cur[2 * i + 1];
            next.push(lo.add(rj.mul(hi.sub(lo))));
            i += 1;
        }
        cur = next;
        j += 1;
    }
    Ok(cur[0])
}

pub fn commit_witness_digest(role: CcsRole, epoch: u64, z: &[Fp61Ext2]) -> [u8; 32] {
    let mut buf = Vec::with_capacity(16 + z.len() * 16);
    buf.extend_from_slice(&[b'C', b'C', b'S', role as u8]);
    buf.extend_from_slice(&epoch.to_be_bytes());
    buf.extend_from_slice(&(z.len() as u32).to_be_bytes());
    let mut i = 0usize;
    while i < z.len() {
        buf.extend_from_slice(&z[i].to_le_bytes());
        i += 1;
    }
    blake3_hash_32(&buf)
}

pub fn build_valid_ccs_pair(
    role: CcsRole,
    nu: usize,
    epoch: u64,
    interval: DagInterval,
    seed: &[u8; 32],
) -> Result<(CcsInstance, CcsWitness), PcdError> {
    let n = validate_nu(nu)?;
    let q = n / 4;
    let mut z = vec![Fp61Ext2::ZERO; n];
    let mut i = 0usize;
    while i < q {
        let mut msg = [0u8; 40];
        let mut k = 0usize;
        while k < 32 {
            msg[k] = seed[k];
            k += 1;
        }
        msg[32] = role as u8;
        let ib = (i as u32).to_le_bytes();
        msg[33] = ib[0];
        msg[34] = ib[1];
        msg[35] = ib[2];
        msg[36] = ib[3];
        msg[37] = 1;
        let d_a = blake3_hash_32(&msg);
        msg[37] = 2;
        let d_b = blake3_hash_32(&msg);
        let a_cand = digest_to_ext2(&d_a);
        let b_cand = digest_to_ext2(&d_b);
        let a = if a_cand == Fp61Ext2::ZERO {
            Fp61Ext2::ONE
        } else {
            a_cand
        };
        let b = if b_cand == Fp61Ext2::ZERO {
            Fp61Ext2::ONE
        } else {
            b_cand
        };
        let ab_inv = a.mul(b).inv()?;
        let rhs_neg = a.mul_base(CCS_C1).add(b.mul_base(CCS_C2)).neg();
        let c = rhs_neg.mul(ab_inv);
        z[i] = a;
        z[q + i] = b;
        z[2 * q + i] = c;
        z[3 * q + i] = a.add(b);
        i += 1;
    }
    let witness = CcsWitness { z };
    check_ccs_satisfied(nu, &witness)?;
    let commitment = commit_witness_digest(role, epoch, &witness.z);
    let public_io = [witness.z[0], witness.z[q], witness.z[2 * q], witness.z[3 * q]];
    let inst = CcsInstance {
        role,
        nu,
        epoch,
        interval,
        commitment,
        public_io,
    };
    Ok((inst, witness))
}
