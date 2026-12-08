use alloc::vec;
use alloc::vec::Vec;

use crate::field_ntt::{
    eq_point_eval, eq_table, eval_mle_4, eval_mle_full, Fp61Ext2,
};
use crate::fri_whir::{
    build_final_poly, build_layer0, build_layer1, build_layer2, finalize_fri4_queries,
    verify_fri4_queries, Fri4LayerState, Fri4WhirProof,
};
use crate::transcript_merkle::{
    blake3_hash_256, blake3_hash_512, compute_cap_root, fold_64bytes_to_ext2, IvcTranscript,
};
use crate::{IvcError, IVC_MAGIC, IVC_VERSION, MAX_TREE_DEPTH, NU_VARS, WITNESS_LEN};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct EpochIvcHeader {
    pub magic: u32,
    pub version: u16,
    pub tree_depth: u16,
    pub start_epoch: u64,
    pub end_epoch: u64,
    pub mid_epoch: u64,
    pub genesis_root: [u8; 32],
    pub start_state_root: [u8; 32],
    pub end_state_root: [u8; 32],
    pub dag_quorum_root: [u8; 32],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FoldBindingSummary {
    pub left_commit_root: [u8; 32],
    pub right_commit_root: [u8; 32],
    pub mid_state_root: [u8; 32],
    pub left_eval_point: [Fp61Ext2; NU_VARS],
    pub right_eval_point: [Fp61Ext2; NU_VARS],
    pub left_claimed_eval: Fp61Ext2,
    pub right_claimed_eval: Fp61Ext2,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RunningAccumulatorClaim {
    pub eval_point: [Fp61Ext2; NU_VARS],
    pub claimed_eval: Fp61Ext2,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FoldSumCheckProof {
    pub rounds: [(Fp61Ext2, Fp61Ext2); NU_VARS],
    pub final_left_eval: Fp61Ext2,
    pub final_right_eval: Fp61Ext2,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpochIvcProof {
    pub header: EpochIvcHeader,
    pub fold_binding: FoldBindingSummary,
    pub running_claim: RunningAccumulatorClaim,
    pub sumcheck: FoldSumCheckProof,
    pub fri_whir: Fri4WhirProof,
}

impl EpochIvcProof {
    pub fn commit_root(&self) -> Result<[u8; 32], IvcError> {
        compute_cap_root(&self.fri_whir.layer0_cap)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LeafEpochInput {
    pub epoch_index: u64,
    pub genesis_root: [u8; 32],
    pub start_state_root: [u8; 32],
    pub end_state_root: [u8; 32],
    pub dag_quorum_root: [u8; 32],
    pub trace_digest: [u8; 32],
}

pub fn merge_dag_quorum_roots(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut buf = [0u8; 20 + 64];
    buf[0..20].copy_from_slice(b"pm:ivc:dag-merge:v1!");
    buf[20..52].copy_from_slice(left);
    buf[52..84].copy_from_slice(right);
    blake3_hash_256(&buf)
}

pub fn derive_leaf_witness(input: &LeafEpochInput) -> Vec<Fp61Ext2> {
    let mut seed_buf = [0u8; 20 + 8 + 160];
    seed_buf[0..20].copy_from_slice(b"pm:ivc:leaf-wit:v1!!");
    seed_buf[20..28].copy_from_slice(&input.epoch_index.to_le_bytes());
    seed_buf[28..60].copy_from_slice(&input.genesis_root);
    seed_buf[60..92].copy_from_slice(&input.start_state_root);
    seed_buf[92..124].copy_from_slice(&input.end_state_root);
    seed_buf[124..156].copy_from_slice(&input.dag_quorum_root);
    seed_buf[156..188].copy_from_slice(&input.trace_digest);
    let seed = blake3_hash_256(&seed_buf);

    let mut witness = Vec::with_capacity(WITNESS_LEN);
    let mut block_in = [0u8; 40];
    block_in[0..32].copy_from_slice(&seed);
    for i in 0..WITNESS_LEN {
        block_in[32..40].copy_from_slice(&(i as u64).to_le_bytes());
        let out = blake3_hash_512(&block_in);
        witness.push(fold_64bytes_to_ext2(&out));
    }
    witness
}

pub fn derive_leaf_eval_point(header: &EpochIvcHeader) -> [Fp61Ext2; NU_VARS] {
    let mut tr = IvcTranscript::new(b"pm:ivc:leaf-point:v1");
    tr.absorb_u64(header.start_epoch);
    tr.absorb_bytes(&header.genesis_root);
    tr.absorb_bytes(&header.start_state_root);
    tr.absorb_bytes(&header.end_state_root);
    tr.absorb_bytes(&header.dag_quorum_root);
    let mut pt = [Fp61Ext2::ZERO; NU_VARS];
    for slot in &mut pt {
        *slot = tr.squeeze_ext2();
    }
    pt
}

fn init_ivc_transcript(header: &EpochIvcHeader, binding: &FoldBindingSummary) -> IvcTranscript {
    let mut tr = IvcTranscript::new(b"pm:ivc:epoch-fold:v1");
    tr.absorb_u16(header.tree_depth);
    tr.absorb_u64(header.start_epoch);
    tr.absorb_u64(header.end_epoch);
    tr.absorb_u64(header.mid_epoch);
    tr.absorb_bytes(&header.genesis_root);
    tr.absorb_bytes(&header.start_state_root);
    tr.absorb_bytes(&header.end_state_root);
    tr.absorb_bytes(&header.dag_quorum_root);
    tr.absorb_bytes(&binding.left_commit_root);
    tr.absorb_bytes(&binding.right_commit_root);
    tr.absorb_bytes(&binding.mid_state_root);
    for &p in &binding.left_eval_point {
        tr.absorb_ext2(p);
    }
    for &p in &binding.right_eval_point {
        tr.absorb_ext2(p);
    }
    tr.absorb_ext2(binding.left_claimed_eval);
    tr.absorb_ext2(binding.right_claimed_eval);
    tr
}

fn sumcheck_round_step(
    e_l: &mut Vec<Fp61Ext2>,
    f_l: &mut Vec<Fp61Ext2>,
    e_r: &mut Vec<Fp61Ext2>,
    f_r: &mut Vec<Fp61Ext2>,
    alpha: Fp61Ext2,
    transcript: &mut IvcTranscript,
) -> ((Fp61Ext2, Fp61Ext2), Fp61Ext2) {
    let half = f_l.len() / 2;
    let mut c0 = Fp61Ext2::ZERO;
    let mut c2 = Fp61Ext2::ZERO;
    for m in 0..half {
        let i0 = 2 * m;
        let i1 = i0 + 1;
        c0 = c0.add(e_l[i0].mul(f_l[i0]));
        let dl_e = e_l[i1].sub(e_l[i0]);
        let dl_f = f_l[i1].sub(f_l[i0]);
        c2 = c2.add(dl_e.mul(dl_f));

        if !alpha.is_zero() {
            c0 = c0.add(alpha.mul(e_r[i0].mul(f_r[i0])));
            let dr_e = e_r[i1].sub(e_r[i0]);
            let dr_f = f_r[i1].sub(f_r[i0]);
            c2 = c2.add(alpha.mul(dr_e.mul(dr_f)));
        }
    }
    transcript.absorb_ext2(c0);
    transcript.absorb_ext2(c2);
    let rk = transcript.squeeze_ext2();

    let mut next_el = Vec::with_capacity(half);
    let mut next_fl = Vec::with_capacity(half);
    let mut next_er = Vec::with_capacity(half);
    let mut next_fr = Vec::with_capacity(half);
    for m in 0..half {
        let i0 = 2 * m;
        let i1 = i0 + 1;
        next_el.push(e_l[i0].add(rk.mul(e_l[i1].sub(e_l[i0]))));
        next_fl.push(f_l[i0].add(rk.mul(f_l[i1].sub(f_l[i0]))));
        next_er.push(e_r[i0].add(rk.mul(e_r[i1].sub(e_r[i0]))));
        next_fr.push(f_r[i0].add(rk.mul(f_r[i1].sub(f_r[i0]))));
    }
    *e_l = next_el;
    *f_l = next_fl;
    *e_r = next_er;
    *f_r = next_fr;

    ((c0, c2), rk)
}

fn prove_interleaved_node(
    header: EpochIvcHeader,
    fold_binding: FoldBindingSummary,
    f_l_init: &[Fp61Ext2],
    f_r_init: &[Fp61Ext2],
) -> Result<(EpochIvcProof, Vec<Fp61Ext2>), IvcError> {
    if f_l_init.len() != WITNESS_LEN || f_r_init.len() != WITNESS_LEN {
        return Err(IvcError::InvalidWitnessLength);
    }

    let mut transcript = init_ivc_transcript(&header, &fold_binding);
    let alpha = if header.tree_depth == 0 {
        Fp61Ext2::ZERO
    } else {
        transcript.squeeze_ext2()
    };

    let mut f_p = Vec::with_capacity(WITNESS_LEN);
    for i in 0..WITNESS_LEN {
        f_p.push(f_l_init[i].add(alpha.mul(f_r_init[i])));
    }

    let (cosets0, tree0) = build_layer0(&f_p)?;
    transcript.absorb_cap(tree0.cap());

    let mut e_l = eq_table(&fold_binding.left_eval_point);
    let mut f_l = f_l_init.to_vec();
    let mut e_r = eq_table(&fold_binding.right_eval_point);
    let mut f_r = f_r_init.to_vec();

    let mut rounds = [(Fp61Ext2::ZERO, Fp61Ext2::ZERO); NU_VARS];
    let mut r_p = [Fp61Ext2::ZERO; NU_VARS];

    let (rd0, rk0) = sumcheck_round_step(&mut e_l, &mut f_l, &mut e_r, &mut f_r, alpha, &mut transcript);
    rounds[0] = rd0;
    r_p[0] = rk0;
    let (rd1, rk1) = sumcheck_round_step(&mut e_l, &mut f_l, &mut e_r, &mut f_r, alpha, &mut transcript);
    rounds[1] = rd1;
    r_p[1] = rk1;

    let (c1, cosets1, tree1) = build_layer1(&f_p, r_p[0], r_p[1])?;
    transcript.absorb_cap(tree1.cap());

    let (rd2, rk2) = sumcheck_round_step(&mut e_l, &mut f_l, &mut e_r, &mut f_r, alpha, &mut transcript);
    rounds[2] = rd2;
    r_p[2] = rk2;
    let (rd3, rk3) = sumcheck_round_step(&mut e_l, &mut f_l, &mut e_r, &mut f_r, alpha, &mut transcript);
    rounds[3] = rd3;
    r_p[3] = rk3;

    let (c2, cosets2, tree2) = build_layer2(&c1, r_p[2], r_p[3])?;
    transcript.absorb_cap(tree2.cap());

    let (rd4, rk4) = sumcheck_round_step(&mut e_l, &mut f_l, &mut e_r, &mut f_r, alpha, &mut transcript);
    rounds[4] = rd4;
    r_p[4] = rk4;
    let (rd5, rk5) = sumcheck_round_step(&mut e_l, &mut f_l, &mut e_r, &mut f_r, alpha, &mut transcript);
    rounds[5] = rd5;
    r_p[5] = rk5;

    let final_poly = build_final_poly(&c2, r_p[4], r_p[5])?;
    for &coeff in &final_poly {
        transcript.absorb_ext2(coeff);
    }

    let (rd6, rk6) = sumcheck_round_step(&mut e_l, &mut f_l, &mut e_r, &mut f_r, alpha, &mut transcript);
    rounds[6] = rd6;
    r_p[6] = rk6;
    let (rd7, rk7) = sumcheck_round_step(&mut e_l, &mut f_l, &mut e_r, &mut f_r, alpha, &mut transcript);
    rounds[7] = rd7;
    r_p[7] = rk7;

    let final_left_eval = f_l[0];
    let final_right_eval = if header.tree_depth == 0 {
        Fp61Ext2::ZERO
    } else {
        f_r[0]
    };
    transcript.absorb_ext2(final_left_eval);
    transcript.absorb_ext2(final_right_eval);

    let claimed_eval = eval_mle_4(&final_poly, r_p[6], r_p[7]);
    let layers = Fri4LayerState {
        cosets0,
        tree0,
        cosets1,
        tree1,
        cosets2,
        tree2,
        final_poly,
    };
    let fri_whir = finalize_fri4_queries(&layers, &mut transcript)?;

    let proof = EpochIvcProof {
        header,
        fold_binding,
        running_claim: RunningAccumulatorClaim {
            eval_point: r_p,
            claimed_eval,
        },
        sumcheck: FoldSumCheckProof {
            rounds,
            final_left_eval,
            final_right_eval,
        },
        fri_whir,
    };
    Ok((proof, f_p))
}

pub fn prove_leaf_epoch(input: &LeafEpochInput) -> Result<(EpochIvcProof, Vec<Fp61Ext2>), IvcError> {
    let header = EpochIvcHeader {
        magic: IVC_MAGIC,
        version: IVC_VERSION,
        tree_depth: 0,
        start_epoch: input.epoch_index,
        end_epoch: input.epoch_index,
        mid_epoch: input.epoch_index,
        genesis_root: input.genesis_root,
        start_state_root: input.start_state_root,
        end_state_root: input.end_state_root,
        dag_quorum_root: input.dag_quorum_root,
    };
    let witness = derive_leaf_witness(input);
    let left_eval_point = derive_leaf_eval_point(&header);
    let left_claimed_eval = eval_mle_full(&witness, &left_eval_point);
    let zero_witness = vec![Fp61Ext2::ZERO; WITNESS_LEN];

    let fold_binding = FoldBindingSummary {
        left_commit_root: [0u8; 32],
        right_commit_root: [0u8; 32],
        mid_state_root: input.end_state_root,
        left_eval_point,
        right_eval_point: [Fp61Ext2::ZERO; NU_VARS],
        left_claimed_eval,
        right_claimed_eval: Fp61Ext2::ZERO,
    };

    prove_interleaved_node(header, fold_binding, &witness, &zero_witness)
}

pub fn fold_epoch_pair(
    left_proof: &EpochIvcProof,
    left_witness: &[Fp61Ext2],
    right_proof: &EpochIvcProof,
    right_witness: &[Fp61Ext2],
) -> Result<(EpochIvcProof, Vec<Fp61Ext2>), IvcError> {
    verify_ivc_proof(left_proof)?;
    verify_ivc_proof(right_proof)?;

    if left_proof.header.genesis_root != right_proof.header.genesis_root {
        return Err(IvcError::GenesisRootMismatch);
    }
    let expected_next = left_proof
        .header
        .end_epoch
        .checked_add(1)
        .ok_or(IvcError::InvalidEpochInterval)?;
    if right_proof.header.start_epoch != expected_next {
        return Err(IvcError::EpochDiscontinuity);
    }
    if left_proof.header.end_state_root != right_proof.header.start_state_root {
        return Err(IvcError::StateChainMismatch);
    }

    let max_child_depth = left_proof
        .header
        .tree_depth
        .max(right_proof.header.tree_depth);
    let parent_depth = max_child_depth
        .checked_add(1)
        .ok_or(IvcError::TreeDepthExceeded)?;
    if parent_depth > MAX_TREE_DEPTH {
        return Err(IvcError::TreeDepthExceeded);
    }

    let left_commit_root = left_proof.commit_root()?;
    let right_commit_root = right_proof.commit_root()?;
    let header = EpochIvcHeader {
        magic: IVC_MAGIC,
        version: IVC_VERSION,
        tree_depth: parent_depth,
        start_epoch: left_proof.header.start_epoch,
        end_epoch: right_proof.header.end_epoch,
        mid_epoch: left_proof.header.end_epoch,
        genesis_root: left_proof.header.genesis_root,
        start_state_root: left_proof.header.start_state_root,
        end_state_root: right_proof.header.end_state_root,
        dag_quorum_root: merge_dag_quorum_roots(
            &left_proof.header.dag_quorum_root,
            &right_proof.header.dag_quorum_root,
        ),
    };

    let fold_binding = FoldBindingSummary {
        left_commit_root,
        right_commit_root,
        mid_state_root: left_proof.header.end_state_root,
        left_eval_point: left_proof.running_claim.eval_point,
        right_eval_point: right_proof.running_claim.eval_point,
        left_claimed_eval: left_proof.running_claim.claimed_eval,
        right_claimed_eval: right_proof.running_claim.claimed_eval,
    };

    prove_interleaved_node(header, fold_binding, left_witness, right_witness)
}

const fn eval_quad_from_claim(
    claim: Fp61Ext2,
    c0: Fp61Ext2,
    c2: Fp61Ext2,
    r: Fp61Ext2,
) -> Fp61Ext2 {
    let two_c0 = c0.add(c0);
    let c1 = claim.sub(two_c0).sub(c2);
    c0.add(c1.mul(r)).add(c2.mul(r.sqr()))
}

pub fn verify_ivc_proof(proof: &EpochIvcProof) -> Result<(), IvcError> {
    let h = &proof.header;
    let b = &proof.fold_binding;

    if h.magic != IVC_MAGIC {
        return Err(IvcError::InvalidMagic);
    }
    if h.version != IVC_VERSION {
        return Err(IvcError::UnsupportedVersion);
    }
    if h.start_epoch > h.end_epoch {
        return Err(IvcError::InvalidEpochInterval);
    }
    if h.tree_depth > MAX_TREE_DEPTH {
        return Err(IvcError::TreeDepthExceeded);
    }

    if h.tree_depth == 0 {
        if h.start_epoch != h.end_epoch || h.mid_epoch != h.start_epoch {
            return Err(IvcError::InvalidLeafBinding);
        }
        if b.mid_state_root != h.end_state_root
            || b.left_commit_root != [0u8; 32]
            || b.right_commit_root != [0u8; 32]
            || !b.right_claimed_eval.is_zero()
            || !proof.sumcheck.final_right_eval.is_zero()
        {
            return Err(IvcError::InvalidLeafBinding);
        }
        let expected_leaf_pt = derive_leaf_eval_point(h);
        if b.left_eval_point != expected_leaf_pt {
            return Err(IvcError::InvalidLeafBinding);
        }
    } else {
        if h.mid_epoch < h.start_epoch || h.mid_epoch >= h.end_epoch {
            return Err(IvcError::InvalidFoldBinding);
        }
        if b.left_commit_root == [0u8; 32] || b.right_commit_root == [0u8; 32] {
            return Err(IvcError::InvalidFoldBinding);
        }
    }

    let mut transcript = init_ivc_transcript(h, b);
    let alpha = if h.tree_depth == 0 {
        Fp61Ext2::ZERO
    } else {
        transcript.squeeze_ext2()
    };

    let mut cur_claim = b.left_claimed_eval.add(alpha.mul(b.right_claimed_eval));
    let mut r_p = [Fp61Ext2::ZERO; NU_VARS];

    transcript.absorb_cap(&proof.fri_whir.layer0_cap);
    for k in 0..2 {
        let (c0, c2) = proof.sumcheck.rounds[k];
        transcript.absorb_ext2(c0);
        transcript.absorb_ext2(c2);
        let rk = transcript.squeeze_ext2();
        r_p[k] = rk;
        cur_claim = eval_quad_from_claim(cur_claim, c0, c2, rk);
    }

    transcript.absorb_cap(&proof.fri_whir.layer1_cap);
    for k in 2..4 {
        let (c0, c2) = proof.sumcheck.rounds[k];
        transcript.absorb_ext2(c0);
        transcript.absorb_ext2(c2);
        let rk = transcript.squeeze_ext2();
        r_p[k] = rk;
        cur_claim = eval_quad_from_claim(cur_claim, c0, c2, rk);
    }

    transcript.absorb_cap(&proof.fri_whir.layer2_cap);
    for k in 4..6 {
        let (c0, c2) = proof.sumcheck.rounds[k];
        transcript.absorb_ext2(c0);
        transcript.absorb_ext2(c2);
        let rk = transcript.squeeze_ext2();
        r_p[k] = rk;
        cur_claim = eval_quad_from_claim(cur_claim, c0, c2, rk);
    }

    for &coeff in &proof.fri_whir.final_poly {
        transcript.absorb_ext2(coeff);
    }
    for k in 6..8 {
        let (c0, c2) = proof.sumcheck.rounds[k];
        transcript.absorb_ext2(c0);
        transcript.absorb_ext2(c2);
        let rk = transcript.squeeze_ext2();
        r_p[k] = rk;
        cur_claim = eval_quad_from_claim(cur_claim, c0, c2, rk);
    }

    let e_l = eq_point_eval(&b.left_eval_point, &r_p);
    let e_r = eq_point_eval(&b.right_eval_point, &r_p);
    let expected_sc = e_l
        .mul(proof.sumcheck.final_left_eval)
        .add(alpha.mul(e_r.mul(proof.sumcheck.final_right_eval)));
    if cur_claim != expected_sc {
        return Err(IvcError::SumCheckVerificationFailed);
    }

    let v_p = eval_mle_4(&proof.fri_whir.final_poly, r_p[6], r_p[7]);
    let folded_eval = proof
        .sumcheck
        .final_left_eval
        .add(alpha.mul(proof.sumcheck.final_right_eval));
    if v_p != folded_eval {
        return Err(IvcError::BaseFoldEvalMismatch);
    }

    if proof.running_claim.eval_point != r_p || proof.running_claim.claimed_eval != v_p {
        return Err(IvcError::RunningClaimMismatch);
    }

    transcript.absorb_ext2(proof.sumcheck.final_left_eval);
    transcript.absorb_ext2(proof.sumcheck.final_right_eval);

    verify_fri4_queries(&proof.fri_whir, &r_p, &mut transcript)
}

pub fn verify_genesis_to_epoch(
    proof: &EpochIvcProof,
    expected_genesis_root: &[u8; 32],
    expected_end_epoch: u64,
) -> Result<(), IvcError> {
    if proof.header.start_epoch != 0 || proof.header.end_epoch != expected_end_epoch {
        return Err(IvcError::InvalidEpochInterval);
    }
    if &proof.header.genesis_root != expected_genesis_root {
        return Err(IvcError::GenesisRootMismatch);
    }
    if &proof.header.start_state_root != expected_genesis_root {
        return Err(IvcError::StateChainMismatch);
    }
    verify_ivc_proof(proof)
}