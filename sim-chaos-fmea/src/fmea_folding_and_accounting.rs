use pm_abi::sab_ext_cl17_cl24::{
    CL17_24_CHECKSUM_WORD_IDX, CL25_CL31_FREE_BYTES, CL25_CL31_FREE_START,
    FLIGHT_RECORDER_BYTE_START, SAB_CL17_CL24_VERSION, SAB_CL17_MAGIC, SAB_CL18_MAGIC,
    SAB_CL19_MAGIC, SAB_CL20_MAGIC, SAB_CL21_MAGIC, SAB_CL22_MAGIC, SAB_CL23_MAGIC, SAB_CL24_MAGIC,
    SAB_TOTAL_WORDS, SabCl17To24Line, SabExt17Error, cl17_24_expected_magic, cl17_24_word_index,
    cl17_24_word_offset, fnv1a_words, read_cl17_24_line, verify_cl17_cl24_geometry,
    write_cl17_24_line,
};
use pm_eagle_disagg::disaggregated_pool_router::{DisaggregatedMeshRouter, PoolNode, PoolRole};
use pm_eagle_disagg::eagle3_tree_verifier::{
    EAGLE3_ALPHA_Q24, EAGLE3_BRANCHES_M, EAGLE3_COST_C_Q24, EAGLE3_GAMMA, evaluate_eagle3_speedup,
};
use pm_eagle_disagg::{SAB_CL19_I32_BASE, SabCl19Telemetry};
use pm_lattice_pcd::ajtai_ring_commit::{
    AjtaiMatrix, AjtaiWitness, RingPoly, check_norm_bound, commit, mod_q_u32,
    recompose_coeff_base_b, witness_linf_norm, zero_witness,
};
use pm_lattice_pcd::latticefold_16ary::{
    LatticeDagInterval, LatticeFoldInstance, fold_16ary_commitments, gain_factor_vs_4ary,
    leaves_16ary, verify_16ary_fold,
};
use pm_lattice_pcd::wire_lattice_pcd::{
    LATTICE_PCD_MAX_BODY_BYTES, LatticePcdMsgType, LatticePcdWireEnvelope,
    encode_lattice_pcd_wire_frame,
};
use pm_lattice_pcd::{
    AJTAI_COLS, AJTAI_ROWS, FOLD_ARITY_16, GAIN_VS_4ARY_D4, LEAVES_DEPTH_4, LatticePcdError,
    RING_N, RING_Q, SAB_CL23_I32_BASE, SAB_CL23_I32_WORDS, SabCl23Telemetry,
};
use pm_lora_pir_rag::lora_mpc_adapter::{
    LoraAdapterState, LoraMpcConfig, SecretSharedGradQ824, aggregate_and_apply_mpc_epoch,
    byzantine_clip_l2_q824, compute_l2_norm_sq_q824, forward_frozen_ternary_plus_lora,
};
use pm_lora_pir_rag::opfs_dpf_pir_rag::{
    OpfsRagShard, combine_pir_responses, confidential_rag_dot_score, eval_dpf_point_share,
    eval_opfs_pir_shard_bank, generate_dpf_pir_query,
};
use pm_lora_pir_rag::{
    LORA_RANK, LoraPirError, PIR_MAX_SHARDS, PIR_VECTOR_DIM, Q824_ONE, SAB_CL24_I32_BASE,
    SAB_CL24_I32_WORDS, SabCl24Telemetry,
};
use pm_mla_latent::mla_q2_compressor::{
    MLA_BLOCK_BYTES, MLA_Q2_BYTES_PER_TOKEN_LAYER, MLA_TOTAL_VALUES_PER_TOKEN_LAYER,
    compress_mla_token_q2, verify_28_44x_exact_ratio,
};
use pm_mla_latent::sub1bit_e8p_codec::MOE_1200B_REQUIRED_TABS;
use pm_mla_latent::{SAB_CL17_I32_BASE, SabCl17Telemetry};
use pm_mpc_fss::dcf_comparison_tree::{
    DCF_DOMAIN_SIZE, Fp61Ext2, P61 as FSS_P61, fp61_add as fss_fp61_add,
};
use pm_mpc_fss::nonlinear_spline_1rtt::{
    SplineSpec, eval_spline_1rtt_local, generate_spline_1rtt_keys, verify_and_open_spdz,
};
use pm_mpc_fss::{SAB_CL20_I32_BASE, SabCl20Telemetry};
use pm_opfs_dag::blake3_arity64_dag::blake3_hash_256;
use pm_pq_sig_mixnet::loopix_poisson_mix::{
    LOOPIX_FIXED_FRAME_BYTES, LoopixCellMeta, LoopixMixNode, LoopixPacketKind,
    Q24_ONE as LOOPIX_Q24_ONE, encode_loopix_wire_frame,
};
use pm_pq_sig_mixnet::pq_consensus_sig::{
    ConsensusSignatureSuite, ConsensusVoteQuorum, MLDSA65_PK_BYTES, MLDSA65_Q, MLDSA65_SIG_BYTES,
    MLDSA65_ZETA, SLHDSA128S_SIG_BYTES,
};
use pm_pq_sig_mixnet::{SAB_CL21_I32_BASE, SabCl21Telemetry};
use pm_rln_dht::pq_kademlia_table::{KAD_ALPHA, KAD_K, KadPeerEntry, NodeId256, PqKademliaTable};
use pm_rln_dht::zk_rln_nullifier::{
    P61 as RLN_P61, RlnEpochVerifier, RlnVerifyOutcome, generate_rln_signal,
    rln_identity_commitment,
};
use pm_rln_dht::{SAB_CL22_I32_BASE, SabCl22Telemetry};
use pm_scheduler::tit_for_tat_accounting::{
    BPS_SCALE, Q16_ONE, TFT_MAX_PEERS, TitForTatConfig, TitForTatError, TitForTatLedger,
};
use pm_ternary_kv::TernaryKvError;
use pm_ternary_kv::megakernel_specializer::{
    COOP_TILE_K, COOP_TILE_M, COOP_TILE_N, FUSED_DISPATCH_COUNT, FUSED_PIPELINE_STAGES,
    GpuCoopMatrixCaps, LAUNCH_REDUCTION_BPS, MEGAKERNEL_MAX_SHMEM_BYTES, MEGAKERNEL_WG_SIZE,
    MegakernelBackend, MegakernelTilePlan, XOR_SWIZZLE_BANKS, plan_megakernel_tiling,
    specialize_coop_megakernel_wgsl, xor_swizzle_col,
};
use pm_ternary_kv::ternary_5trit_codec::Trit;
use pm_verify_adversarial::FiatShamirTranscript;
use pm_webgpu_prover::fp61_u32_limbs::{Fp61Ext2Limb32, Fp61Limb32, P61_U64};
use pm_webgpu_prover::gpu_ntt_sumcheck_plan::{
    sumcheck_deg4_fold_table, sumcheck_deg4_lagrange_eval, sumcheck_deg4_round_eval,
};
use pm_webgpu_prover::{SAB_CL18_I32_BASE, SabCl18Telemetry};

const FLIGHT_CAPACITY: usize = 16_384;
const EVENT_WORDS: usize = 16;

struct AjtaiFoldFixtures {
    matrix: AjtaiMatrix,
    intervals: [LatticeDagInterval; FOLD_ARITY_16],
    children: [LatticeFoldInstance; FOLD_ARITY_16],
    witnesses: Vec<AjtaiWitness>,
}

fn build_ajtai_children(epoch_id: u64) -> Result<AjtaiFoldFixtures, LatticePcdError> {
    let matrix = AjtaiMatrix::expand_from_seed(&[0x46u8; 32]);
    let step = 4_096u64;
    let mut iv_vec = Vec::with_capacity(FOLD_ARITY_16);
    let mut ch_vec = Vec::with_capacity(FOLD_ARITY_16);
    let mut wits = Vec::with_capacity(FOLD_ARITY_16);
    let mut i = 0usize;
    while i < FOLD_ARITY_16 {
        let s = (i as u64) * step;
        let e = s + step;
        iv_vec.push(LatticeDagInterval {
            child_index: i as u8,
            start_leaf: s,
            end_leaf: e,
        });
        let mut polys = Vec::with_capacity(AJTAI_COLS);
        let mut c = 0usize;
        while c < AJTAI_COLS {
            let mut coeffs = [0u16; RING_N];
            coeffs[0] = mod_q_u32((i as u32) * 11 + (c as u32) * 3 + 1);
            coeffs[1] = mod_q_u32((i as u32) * 7 + (c as u32) + 2);
            polys.push(RingPoly::from_coeffs(coeffs)?);
            c += 1;
        }
        let w = AjtaiWitness::new(polys)?;
        let com = commit(&matrix, &w)?;
        ch_vec.push(LatticeFoldInstance::new(3, epoch_id, s, e, com, 16)?);
        wits.push(w);
        i += 1;
    }
    let intervals: [LatticeDagInterval; FOLD_ARITY_16] = iv_vec
        .try_into()
        .map_err(|_| LatticePcdError::InvalidChildCount)?;
    let children: [LatticeFoldInstance; FOLD_ARITY_16] = ch_vec
        .try_into()
        .map_err(|_| LatticePcdError::InvalidChildCount)?;
    Ok(AjtaiFoldFixtures {
        matrix,
        intervals,
        children,
        witnesses: wits,
    })
}

fn build_lora_state() -> Result<LoraAdapterState, LoraPirError> {
    let in_dim = 16usize;
    let out_dim = 8usize;
    let cap = (2 * (Q824_ONE as u128)).pow(2);
    let cfg = LoraMpcConfig {
        in_dim,
        out_dim,
        rank: LORA_RANK,
        scale_q824: Q824_ONE / 2,
        learning_rate_q824: Q824_ONE / 4,
        max_l2_norm_sq_q824: cap,
    };
    let mut base_trits = Vec::with_capacity(out_dim * in_dim);
    let mut i = 0usize;
    while i < out_dim * in_dim {
        base_trits.push(Trit::from_digit((i % 3) as u8).map_err(|_| LoraPirError::TernaryKvFailure)?);
        i += 1;
    }
    let mut init_a = Vec::with_capacity(LORA_RANK * in_dim);
    let mut ai = 0usize;
    while ai < LORA_RANK * in_dim {
        init_a.push(((ai % 7) as i64 - 3) * (Q824_ONE / 16));
        ai += 1;
    }
    let mut init_b = Vec::with_capacity(out_dim * LORA_RANK);
    let mut bi = 0usize;
    while bi < out_dim * LORA_RANK {
        init_b.push(((bi % 5) as i64 - 2) * (Q824_ONE / 8));
        bi += 1;
    }
    LoraAdapterState::new(cfg, &base_trits, init_a, init_b)
}

fn build_pir_bank(count: usize) -> Result<Vec<OpfsRagShard>, LoraPirError> {
    let mut bank = Vec::with_capacity(count);
    let mut i = 0usize;
    while i < count {
        let mut vals = [0u64; PIR_VECTOR_DIM];
        let mut d = 0usize;
        while d < PIR_VECTOR_DIM {
            vals[d] = ((i as u64) * 1_009 + (d as u64) * 31 + 7) % FSS_P61;
            d += 1;
        }
        bank.push(OpfsRagShard::new(10_000 + i as u32, vals)?);
        i += 1;
    }
    Ok(bank)
}

fn ct_select_u64(mask_bit: u64, a: u64, b: u64) -> u64 {
    let mask = 0u64.wrapping_sub(mask_bit & 1);
    (a & mask) | (b & !mask)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RefinementEntry {
    fn_id: u32,
    src_blake3: [u8; 32],
    spec_blake3: [u8; 32],
    fnv1a_tag: u32,
    secret_branch_count: u32,
    secret_mem_index_count: u32,
    secret_var_div_count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LockdownReason {
    RefinementDigestMismatch,
    Fnv1aTagMismatch,
    ConstantTimeTaintViolation,
}

fn verify_refinement_and_ct_gate(
    expected: &RefinementEntry,
    observed: &RefinementEntry,
    expected_commit: [u8; 32],
) -> Result<(), LockdownReason> {
    if observed.secret_branch_count != 0
        || observed.secret_mem_index_count != 0
        || observed.secret_var_div_count != 0
    {
        return Err(LockdownReason::ConstantTimeTaintViolation);
    }
    if observed.src_blake3 != expected.src_blake3 || observed.spec_blake3 != expected.spec_blake3 {
        return Err(LockdownReason::RefinementDigestMismatch);
    }
    if observed.fnv1a_tag != expected.fnv1a_tag {
        return Err(LockdownReason::Fnv1aTagMismatch);
    }
    let mut tx = FiatShamirTranscript::new(b"PM-CT-REFINE-V1");
    tx.append_u64(b"fn_id", u64::from(observed.fn_id));
    tx.append_message(b"src_blake3", &observed.src_blake3);
    tx.append_message(b"spec_blake3", &observed.spec_blake3);
    tx.append_u64(b"fnv1a_tag", u64::from(observed.fnv1a_tag));
    let digest = tx.challenge_bytes(b"commit");
    if digest != expected_commit {
        return Err(LockdownReason::RefinementDigestMismatch);
    }
    Ok(())
}

pub fn fmea_p10_megakernel_shmem_tiling_overflow() -> Result<(), &'static str> {
    let plan = plan_megakernel_tiling(128, COOP_TILE_M, COOP_TILE_N, COOP_TILE_K)
        .map_err(|_| "valid tile plan failed")?;
    if plan.fused_stages != FUSED_PIPELINE_STAGES
        || plan.dispatch_count != FUSED_DISPATCH_COUNT
        || plan.launch_reduction_bps != LAUNCH_REDUCTION_BPS
        || plan.shmem_bytes > MEGAKERNEL_MAX_SHMEM_BYTES
    {
        return Err("megakernel plan bounds invalid");
    }

    if plan_megakernel_tiling(256, 32, 32, 64) != Err(TernaryKvError::InvalidDimension) {
        return Err("shmem overflow tiling accepted");
    }
    if plan_megakernel_tiling(128, 16, 16, 24) != Err(TernaryKvError::InvalidDimension) {
        return Err("invalid tile_k accepted");
    }
    if plan_megakernel_tiling(0, 16, 16, 32) != Err(TernaryKvError::InvalidDimension) {
        return Err("zero head_dim accepted");
    }
    if plan_megakernel_tiling(272, 16, 16, 32) != Err(TernaryKvError::InvalidDimension) {
        return Err("oversized head_dim accepted");
    }

    let oversized = MegakernelTilePlan {
        head_dim: 128,
        tile_m: 32,
        tile_n: 32,
        tile_k: 64,
        workgroup_size: MEGAKERNEL_WG_SIZE,
        fused_stages: FUSED_PIPELINE_STAGES,
        dispatch_count: FUSED_DISPATCH_COUNT,
        launch_reduction_bps: LAUNCH_REDUCTION_BPS,
        shmem_bytes: MEGAKERNEL_MAX_SHMEM_BYTES + 1,
        xor_swizzle_banks: XOR_SWIZZLE_BANKS,
    };
    let portable_caps = GpuCoopMatrixCaps {
        supports_coop_matrix: false,
        supports_subgroups: false,
        subgroup_size: 0,
        max_shmem_bytes: MEGAKERNEL_MAX_SHMEM_BYTES,
    };
    if specialize_coop_megakernel_wgsl(portable_caps, oversized)
        != Err(TernaryKvError::InvalidDimension)
    {
        return Err("oversized shmem plan specialized");
    }
    let bad_wg = MegakernelTilePlan {
        workgroup_size: 512,
        ..plan
    };
    if specialize_coop_megakernel_wgsl(portable_caps, bad_wg)
        != Err(TernaryKvError::InvalidDimension)
    {
        return Err("oversized workgroup accepted");
    }
    let low_shmem_caps = GpuCoopMatrixCaps {
        supports_coop_matrix: true,
        supports_subgroups: false,
        subgroup_size: 0,
        max_shmem_bytes: MEGAKERNEL_MAX_SHMEM_BYTES - 256,
    };
    let fallback =
        specialize_coop_megakernel_wgsl(low_shmem_caps, plan).map_err(|_| "fallback spec")?;
    if fallback.backend != MegakernelBackend::PortableXorSwizzle {
        return Err("did not fall back when shmem cap below coop requirement");
    }
    let coop = specialize_coop_megakernel_wgsl(
        GpuCoopMatrixCaps {
            supports_coop_matrix: true,
            supports_subgroups: true,
            subgroup_size: 32,
            max_shmem_bytes: MEGAKERNEL_MAX_SHMEM_BYTES,
        },
        plan,
    )
    .map_err(|_| "coop spec")?;
    if coop.backend != MegakernelBackend::CoopMatrixNative {
        return Err("coop backend not selected");
    }
    let sg = specialize_coop_megakernel_wgsl(
        GpuCoopMatrixCaps {
            supports_coop_matrix: false,
            supports_subgroups: true,
            subgroup_size: 32,
            max_shmem_bytes: MEGAKERNEL_MAX_SHMEM_BYTES,
        },
        plan,
    )
    .map_err(|_| "sg spec")?;
    if sg.backend != MegakernelBackend::SubgroupsFused {
        return Err("subgroups backend not selected");
    }

    for tile_k in [16u32, 32u32, 64u32] {
        for row in 0..8u32 {
            for col in 0..tile_k {
                let s = xor_swizzle_col(row, col, tile_k);
                if xor_swizzle_col(row, s, tile_k) != col || s >= tile_k {
                    return Err("xor swizzle involution failed");
                }
            }
        }
    }
    Ok(())
}

pub fn fmea_p10_latticefold16_ajtai_norm_reject() -> Result<(), &'static str> {
    if leaves_16ary(4).map_err(|_| "leaves4")? != LEAVES_DEPTH_4
        || gain_factor_vs_4ary(4).map_err(|_| "gain4")? != GAIN_VS_4ARY_D4
        || leaves_16ary(16) != Err(LatticePcdError::InvalidDepth)
    {
        return Err("16ary geometry invalid");
    }

    let mut max_centered_w = zero_witness();
    max_centered_w.polys[0].coeffs[0] = (RING_Q / 2) as u16;
    if witness_linf_norm(&max_centered_w).map_err(|_| "norm")? != 1_664 {
        return Err("centered norm boundary mismatch");
    }
    check_norm_bound(&max_centered_w, 1_664).map_err(|_| "bound 1664")?;
    if check_norm_bound(&max_centered_w, 1_663) != Err(LatticePcdError::NormBoundExceeded) {
        return Err("norm > 1663 not rejected");
    }
    let mut unreduced_w = zero_witness();
    unreduced_w.polys[0].coeffs[0] = 1_665;
    if unreduced_w.polys[0].coeffs[0] <= 1_664 {
        return Err("raw norm test setup invalid");
    }
    if RingPoly::from_coeffs([RING_Q as u16; RING_N]) != Err(LatticePcdError::NonCanonicalCoeff) {
        return Err("non-canonical coeff q accepted");
    }
    if recompose_coeff_base_b([15, 15, 15]) != Err(LatticePcdError::NonCanonicalCoeff) {
        return Err("overflow base16 recomposition accepted");
    }
    let mut raw_over_q = zero_witness();
    raw_over_q.polys[0].coeffs[0] = RING_Q as u16;
    if check_norm_bound(&raw_over_q, 1_664) != Err(LatticePcdError::NonCanonicalCoeff) {
        return Err("raw coeff >= q passed norm check");
    }

    let AjtaiFoldFixtures {
        matrix,
        intervals,
        children,
        witnesses: wits,
    } = build_ajtai_children(46).map_err(|_| "build children")?;
    let proof = fold_16ary_commitments(46, 4, &intervals, &children).map_err(|_| "fold 16")?;
    verify_16ary_fold(&intervals, &children, &proof).map_err(|_| "verify 16")?;

    let mut combined_w = zero_witness();
    let mut i = 0usize;
    while i < FOLD_ARITY_16 {
        combined_w = AjtaiWitness::linear_comb(1, &combined_w, proof.challenges[i], &wits[i])
            .map_err(|_| "comb")?;
        i += 1;
    }
    if commit(&matrix, &combined_w).map_err(|_| "commit comb")? != proof.folded_commitment {
        return Err("ajtai linear homomorphism broken");
    }

    let mut bad_com = proof.clone();
    bad_com.folded_commitment.polys[0].coeffs[0] =
        mod_q_u32(u32::from(bad_com.folded_commitment.polys[0].coeffs[0]) + 1);
    if verify_16ary_fold(&intervals, &children, &bad_com)
        != Err(LatticePcdError::FoldCommitmentMismatch)
    {
        return Err("tampered folded commitment accepted");
    }

    let mut bad_norm = proof.clone();
    bad_norm.folded_norm = bad_norm.folded_norm.wrapping_add(1);
    if verify_16ary_fold(&intervals, &children, &bad_norm) != Err(LatticePcdError::FoldProofInvalid)
    {
        return Err("tampered folded norm accepted");
    }

    let mut bad_th = proof.clone();
    bad_th.transcript_hash[0] ^= 0xFF;
    if verify_16ary_fold(&intervals, &children, &bad_th) != Err(LatticePcdError::FoldProofInvalid) {
        return Err("tampered transcript hash accepted");
    }

    let mut bad_iv = intervals;
    bad_iv[2].start_leaf += 1;
    if verify_16ary_fold(&bad_iv, &children, &proof) != Err(LatticePcdError::InvalidDagInterval) {
        return Err("tampered dag interval accepted");
    }

    let big_body = vec![0u8; LATTICE_PCD_MAX_BODY_BYTES + 1];
    let env = LatticePcdWireEnvelope {
        msg_type: LatticePcdMsgType::FoldProofFragment,
        depth: 4,
        epoch_id: 46,
        start_leaf: 0,
        end_leaf: LEAVES_DEPTH_4,
        commitment_digest: proof.transcript_hash,
        fold_arity: FOLD_ARITY_16 as u32,
        folded_norm: proof.folded_norm,
        body_len: big_body.len() as u16,
    };
    if encode_lattice_pcd_wire_frame(1, 1, env, &big_body) != Err(LatticePcdError::PayloadExceedsMtu)
    {
        return Err("oversized lattice pcd wire frame accepted");
    }

    let tele = SabCl23Telemetry {
        fused_pipeline_stages: FUSED_PIPELINE_STAGES,
        fused_dispatch_count: FUSED_DISPATCH_COUNT,
        launch_reduction_bps: LAUNCH_REDUCTION_BPS,
        megakernel_shmem_bytes: 6_468,
        megakernel_wg_size: MEGAKERNEL_WG_SIZE,
        coop_tile_m: COOP_TILE_M,
        coop_tile_n: COOP_TILE_N,
        coop_tile_k: COOP_TILE_K,
        xor_swizzle_banks: XOR_SWIZZLE_BANKS,
        ring_q: RING_Q,
        ring_n: RING_N as u32,
        ajtai_rows: AJTAI_ROWS as u32,
        ajtai_cols: AJTAI_COLS as u32,
        fold_arity: FOLD_ARITY_16 as u32,
        leaves_depth_4: LEAVES_DEPTH_4 as u32,
        gain_vs_4ary_d4: GAIN_VS_4ARY_D4 as u32,
        last_wire_frame_bytes: 168,
        wire_kind: 10,
        wire_subkind: 5,
        epoch_id: 46,
    };
    let mut cl23 = [0i32; SAB_CL23_I32_WORDS];
    tele.encode_to_cl23(&mut cl23).map_err(|_| "cl23 encode")?;
    if SabCl23Telemetry::decode_from_cl23(&cl23).map_err(|_| "cl23 decode")? != tele {
        return Err("cl23 roundtrip mismatch");
    }
    Ok(())
}

pub fn fmea_p10_federated_lora_byzantine_clip() -> Result<(), &'static str> {
    let mut state = build_lora_state().map_err(|_| "build lora")?;
    let digest_before = state.frozen_base_digest;
    let param_len = state.total_lora_params();

    let x = vec![Q824_ONE / 8; state.config.in_dim];
    let _fwd = forward_frozen_ternary_plus_lora(&state, &x).map_err(|_| "lora fwd")?;

    let honest0 = vec![Q824_ONE / 16; param_len];
    let mut honest1 = vec![0i64; param_len];
    honest1[0] = Q824_ONE / 8;

    let mut byz_explode = vec![0i64; param_len];
    byz_explode[0] = Q824_ONE * 1_000;
    byz_explode[1] = -Q824_ONE * 800;

    let mut byz_extreme = vec![0i64; param_len];
    byz_extreme[0] = i64::MIN;
    byz_extreme[2] = Q824_ONE * 200;

    let pair0 = SecretSharedGradQ824::split_secret_q824(&honest0, 0, [1, 2, 3, 4]);
    let pair1 = SecretSharedGradQ824::split_secret_q824(&honest1, 0, [5, 6, 7, 8]);
    let pair2 = SecretSharedGradQ824::split_secret_q824(&byz_explode, 0, [9, 10, 11, 12]);
    let pair3 = SecretSharedGradQ824::split_secret_q824(&byz_extreme, 0, [13, 14, 15, 16]);

    if pair0.0.values == honest0 || pair0.1.values == honest0 {
        return Err("lora share failed hiding");
    }
    if pair0.0.reconstruct_q824(&pair0.0) != Err(LoraPirError::InvalidPartyId) {
        return Err("duplicate lora party accepted");
    }
    let mut wrong_ep = pair0.1.clone();
    wrong_ep.epoch = 99;
    if pair0.0.reconstruct_q824(&wrong_ep) != Err(LoraPirError::EpochMismatch) {
        return Err("mismatched lora share epoch accepted");
    }

    let mut probe = vec![Q824_ONE; 4];
    if byzantine_clip_l2_q824(&mut probe, 0) != Err(LoraPirError::ZeroMaxNorm) {
        return Err("zero norm cap accepted");
    }

    let mut direct_byz = [i64::MIN, Q824_ONE * 50];
    if !byzantine_clip_l2_q824(&mut direct_byz, state.config.max_l2_norm_sq_q824)
        .map_err(|_| "direct clip")?
    {
        return Err("byzantine outlier was not clipped");
    }
    if compute_l2_norm_sq_q824(&direct_byz).map_err(|_| "norm sq")?
        > state.config.max_l2_norm_sq_q824
    {
        return Err("clipped outlier still exceeded cap");
    }

    let report = aggregate_and_apply_mpc_epoch(&mut state, &[pair0, pair1, pair2, pair3])
        .map_err(|_| "agg epoch")?;
    if report.peers_aggregated != 4
        || report.peers_clipped != 2
        || !report.frozen_base_digest_preserved
        || report.post_update_l2_norm_sq_q824 > state.config.max_l2_norm_sq_q824
        || state.frozen_base_digest != digest_before
        || state.epoch != 1
    {
        return Err("lora mpc epoch report invalid");
    }

    state.frozen_base_lut[0] ^= 1;
    if state.verify_base_integrity() != Err(LoraPirError::BaseWeightDigestMismatch) {
        return Err("tampered frozen base escaped integrity check");
    }
    if forward_frozen_ternary_plus_lora(&state, &x) != Err(LoraPirError::BaseWeightDigestMismatch) {
        return Err("forward executed on tampered frozen base");
    }

    let tele = SabCl24Telemetry {
        lora_rank: LORA_RANK as u32,
        lora_in_dim: state.config.in_dim as u32,
        lora_out_dim: state.config.out_dim as u32,
        lora_epoch: state.epoch as u32,
        frozen_base_digest_w0: u32::from_le_bytes([
            digest_before[0],
            digest_before[1],
            digest_before[2],
            digest_before[3],
        ]),
        frozen_base_digest_w1: u32::from_le_bytes([
            digest_before[4],
            digest_before[5],
            digest_before[6],
            digest_before[7],
        ]),
        frozen_base_invariant_flag: 1,
        mpc_peer_count: report.peers_aggregated,
        mpc_byzantine_clipped: report.peers_clipped,
        mpc_norm_cap_q824_hi: 4,
        pir_shard_count: PIR_MAX_SHARDS as u32,
        pir_vector_dim: PIR_VECTOR_DIM as u32,
        pir_shards_scanned_last: PIR_MAX_SHARDS as u32,
        pir_index_blind_flag: 1,
        last_wire_frame_bytes: 160,
        wire_kind: 14,
        wire_subkind: 0x0A,
        invariant_check_passed: 1,
        rag_dot_score_lo: 0,
        epoch_id: 47,
    };
    let mut cl24 = [0i32; SAB_CL24_I32_WORDS];
    tele.encode_to_cl24(&mut cl24).map_err(|_| "cl24 encode")?;
    if SabCl24Telemetry::decode_from_cl24(&cl24).map_err(|_| "cl24 decode")? != tele {
        return Err("cl24 roundtrip mismatch");
    }
    Ok(())
}

pub fn fmea_p10_opfs_pir_dpf_oob_privacy_pad() -> Result<(), &'static str> {
    let s0 = [0x0102_0304, 0x0506_0708, 0x090A_0B0C, 0x0D0E_0F10];
    let s1 = [0xF1E2_D3C4, 0xB5A6_9788, 0x796A_5B4C, 0x3D2E_1F00];
    let num_shards = PIR_MAX_SHARDS as u16;
    let bank = build_pir_bank(PIR_MAX_SHARDS).map_err(|_| "pir bank")?;

    if generate_dpf_pir_query(0, 0, s0, s1) != Err(LoraPirError::InvalidShardCount) {
        return Err("zero shard pir query accepted");
    }
    if generate_dpf_pir_query(0, num_shards + 1, s0, s1) != Err(LoraPirError::InvalidShardCount) {
        return Err("oversized shard pir query accepted");
    }
    if generate_dpf_pir_query(num_shards, num_shards, s0, s1)
        != Err(LoraPirError::ShardIndexOutOfBounds)
    {
        return Err("oob pir target accepted");
    }
    if OpfsRagShard::new(1, [FSS_P61; PIR_VECTOR_DIM])
        != Err(LoraPirError::NonCanonicalFieldElement)
    {
        return Err("non-canonical pir shard accepted");
    }

    let mut q_vec = [0u64; PIR_VECTOR_DIM];
    let mut d = 0usize;
    while d < PIR_VECTOR_DIM {
        q_vec[d] = (d as u64) * 17 + 5;
        d += 1;
    }

    for &target in &[0u16, 29u16, 63u16] {
        let pair = generate_dpf_pir_query(target, num_shards, s0, s1).map_err(|_| "gen pir")?;
        if eval_dpf_point_share(&pair.key0, num_shards) != Err(LoraPirError::ShardIndexOutOfBounds)
        {
            return Err("oob dpf point eval accepted");
        }
        let short_bank = build_pir_bank(8).map_err(|_| "short bank")?;
        if eval_opfs_pir_shard_bank(&pair.key0, &short_bank) != Err(LoraPirError::InvalidShardCount)
        {
            return Err("mismatched bank size accepted");
        }

        let mut x = 0u16;
        while x < num_shards {
            let p0 = eval_dpf_point_share(&pair.key0, x).map_err(|_| "pt 0")?;
            let p1 = eval_dpf_point_share(&pair.key1, x).map_err(|_| "pt 1")?;
            let recon = fss_fp61_add(p0, p1);
            let want = if x == target { 1 } else { 0 };
            if recon != want {
                return Err("dpf point share mismatch");
            }
            if x == target && (p0 == 0 || p0 == 1 || p1 == 0 || p1 == 1) {
                return Err("dpf target share leaked index");
            }
            x += 1;
        }

        let r0 = eval_opfs_pir_shard_bank(&pair.key0, &bank).map_err(|_| "scan 0")?;
        let r1 = eval_opfs_pir_shard_bank(&pair.key1, &bank).map_err(|_| "scan 1")?;
        if r0.num_shards_scanned != u32::from(num_shards)
            || r1.num_shards_scanned != u32::from(num_shards)
        {
            return Err("pir scan skipped shards and leaked access pattern");
        }
        let recovered = combine_pir_responses(&r0, &r1).map_err(|_| "combine pir")?;
        if recovered != bank[usize::from(target)] {
            return Err("pir recovery mismatch");
        }
        let direct = confidential_rag_dot_score(&q_vec, &recovered.values).map_err(|_| "dot")?;
        let d0 = confidential_rag_dot_score(&q_vec, &r0.vector_acc).map_err(|_| "dot0")?;
        let d1 = confidential_rag_dot_score(&q_vec, &r1.vector_acc).map_err(|_| "dot1")?;
        if fss_fp61_add(d0, d1) != direct {
            return Err("pir rag dot homomorphism broken");
        }
    }

    let pair = generate_dpf_pir_query(11, num_shards, s0, s1).map_err(|_| "gen tamper")?;
    let r0 = eval_opfs_pir_shard_bank(&pair.key0, &bank).map_err(|_| "tamper r0")?;
    let mut r1 = eval_opfs_pir_shard_bank(&pair.key1, &bank).map_err(|_| "tamper r1")?;
    r1.vector_acc[0] = fss_fp61_add(r1.vector_acc[0], 1);
    if combine_pir_responses(&r0, &r1) != Err(LoraPirError::VerificationFailed) {
        return Err("tampered pir response bypassed digest check");
    }
    Ok(())
}

pub fn fmea_p10_ct_taint_refinement_lockdown() -> Result<(), &'static str> {
    let a = P61_U64 - 1;
    let b = 0x1234_5678_9ABC_DEF0 % P61_U64;
    if ct_select_u64(1, a, b) != a || ct_select_u64(0, a, b) != b {
        return Err("ct_select_u64 functional mismatch");
    }

    let src_bytes = b"fn exec_ct_select_u64(m: u64, a: u64, b: u64) -> u64 { let k = 0u64.wrapping_sub(m & 1); (a & k) | (b & !k) }";
    let spec_bytes = b"def spec_ct_select (m a b : Nat) : Nat := if m % 2 = 1 then a else b";
    let src_digest = blake3_hash_256(src_bytes);
    let spec_digest = blake3_hash_256(spec_bytes);
    let tag_words = [
        i32::from_le_bytes([src_digest[0], src_digest[1], src_digest[2], src_digest[3]]),
        i32::from_le_bytes([
            spec_digest[0],
            spec_digest[1],
            spec_digest[2],
            spec_digest[3],
        ]),
        ct_select_u64(1, a, b) as i32,
        ct_select_u64(0, a, b) as i32,
    ];
    let fnv_tag = fnv1a_words(&tag_words);
    let baseline = RefinementEntry {
        fn_id: 20,
        src_blake3: src_digest,
        spec_blake3: spec_digest,
        fnv1a_tag: fnv_tag,
        secret_branch_count: 0,
        secret_mem_index_count: 0,
        secret_var_div_count: 0,
    };

    let mut tx = FiatShamirTranscript::new(b"PM-CT-REFINE-V1");
    tx.append_u64(b"fn_id", u64::from(baseline.fn_id));
    tx.append_message(b"src_blake3", &baseline.src_blake3);
    tx.append_message(b"spec_blake3", &baseline.spec_blake3);
    tx.append_u64(b"fnv1a_tag", u64::from(baseline.fnv1a_tag));
    let commit_digest = tx.challenge_bytes(b"commit");

    verify_refinement_and_ct_gate(&baseline, &baseline, commit_digest)
        .map_err(|_| "clean ct refinement rejected")?;

    let mut bad_src = baseline;
    bad_src.src_blake3[0] ^= 1;
    if verify_refinement_and_ct_gate(&baseline, &bad_src, commit_digest)
        != Err(LockdownReason::RefinementDigestMismatch)
    {
        return Err("drifted source digest bypassed lockdown");
    }

    let mut bad_spec = baseline;
    bad_spec.spec_blake3[31] ^= 0x80;
    if verify_refinement_and_ct_gate(&baseline, &bad_spec, commit_digest)
        != Err(LockdownReason::RefinementDigestMismatch)
    {
        return Err("tampered spec digest bypassed lockdown");
    }

    let mut bad_tag = baseline;
    bad_tag.fnv1a_tag ^= 1;
    if verify_refinement_and_ct_gate(&baseline, &bad_tag, commit_digest)
        != Err(LockdownReason::Fnv1aTagMismatch)
    {
        return Err("tampered fnv1a tag bypassed lockdown");
    }

    let mut bad_commit = commit_digest;
    bad_commit[0] ^= 1;
    if verify_refinement_and_ct_gate(&baseline, &baseline, bad_commit)
        != Err(LockdownReason::RefinementDigestMismatch)
    {
        return Err("mismatched transcript commit bypassed lockdown");
    }

    let mut bad_branch = baseline;
    bad_branch.secret_branch_count = 1;
    if verify_refinement_and_ct_gate(&baseline, &bad_branch, commit_digest)
        != Err(LockdownReason::ConstantTimeTaintViolation)
    {
        return Err("secret branch taint bypassed lockdown");
    }
    let mut bad_mem = baseline;
    bad_mem.secret_mem_index_count = 1;
    if verify_refinement_and_ct_gate(&baseline, &bad_mem, commit_digest)
        != Err(LockdownReason::ConstantTimeTaintViolation)
    {
        return Err("secret memory index taint bypassed lockdown");
    }
    let mut bad_div = baseline;
    bad_div.secret_var_div_count = 1;
    if verify_refinement_and_ct_gate(&baseline, &bad_div, commit_digest)
        != Err(LockdownReason::ConstantTimeTaintViolation)
    {
        return Err("secret var-time div taint bypassed lockdown");
    }
    Ok(())
}

pub fn fmea_p10_tit_for_tat_freerider_isolation() -> Result<(), &'static str> {
    let cfg = TitForTatConfig {
        max_credit_window: 1_000,
        max_debt_cap: 200,
        decay_bps: 1_000,
        min_reciprocity_bps: 8_000,
        throttle_floor_bps: 1_000,
    };
    if TitForTatLedger::new(TitForTatConfig {
        decay_bps: 10_001,
        ..cfg
    }) != Err(TitForTatError::InvalidConfig)
    {
        return Err("invalid decay config accepted");
    }
    if TitForTatLedger::new(TitForTatConfig {
        max_credit_window: 0,
        ..cfg
    }) != Err(TitForTatError::InvalidConfig)
    {
        return Err("zero credit window accepted");
    }

    let mut ledger = TitForTatLedger::new(cfg).map_err(|_| "tft new")?;
    ledger.register_peer(1).map_err(|_| "reg 1")?;
    ledger.register_peer(2).map_err(|_| "reg 2")?;
    ledger.register_peer(3).map_err(|_| "reg 3")?;
    if ledger.register_peer(1) != Err(TitForTatError::DuplicatePeer) {
        return Err("duplicate peer accepted");
    }
    if ledger.record_verified_contribution(1, 0) != Err(TitForTatError::ZeroWorkUnits) {
        return Err("zero contribution accepted");
    }

    let added = ledger
        .record_verified_contribution(1, 1_500)
        .map_err(|_| "contrib 1")?;
    if added != 1_000
        || ledger.total_credits_capped != 500
        || ledger.throttle_bps(1).map_err(|_| "thr 1")? != BPS_SCALE
    {
        return Err("honest contributor accounting mismatch");
    }
    let _ = ledger
        .record_verified_contribution(2, 500)
        .map_err(|_| "contrib 2")?;
    let _ = ledger
        .request_compute_consumption(2, 500)
        .map_err(|_| "consume 2")?;
    if ledger.reciprocity_q16(2).map_err(|_| "rec 2")? != Q16_ONE {
        return Err("balanced peer reciprocity mismatch");
    }

    let _ = ledger
        .request_compute_consumption(3, 200)
        .map_err(|_| "freerider initial debt")?;
    if ledger.throttle_bps(3).map_err(|_| "thr 3")? != cfg.throttle_floor_bps {
        return Err("free-rider was not throttled to floor");
    }
    for _ in 0..50 {
        if ledger.request_compute_consumption(3, 10) != Err(TitForTatError::DebtCapExceeded) {
            return Err("free-rider bypassed debt cap");
        }
    }
    let freerider = ledger.account(3).map_err(|_| "acct 3")?;
    if freerider.debt_balance != 200 || freerider.throttled_requests != 50 {
        return Err("free-rider isolation counters invalid");
    }

    let mut sybil_id = 100u64;
    while sybil_id < 116 {
        ledger.register_peer(sybil_id).map_err(|_| "reg sybil")?;
        let _ = ledger
            .request_compute_consumption(sybil_id, 200)
            .map_err(|_| "sybil debt")?;
        if ledger.request_compute_consumption(sybil_id, 1) != Err(TitForTatError::DebtCapExceeded) {
            return Err("sybil exceeded debt cap");
        }
        if ledger.throttle_bps(sybil_id).map_err(|_| "sybil thr")? != cfg.throttle_floor_bps {
            return Err("sybil not isolated at floor");
        }
        sybil_id += 1;
    }

    for _ in 0..10 {
        let _ = ledger.apply_epoch_decay().map_err(|_| "decay")?;
        if !ledger.check_conservation_invariant() {
            return Err("conservation violated during decay");
        }
    }

    let _ = ledger
        .record_verified_contribution(3, 100)
        .map_err(|_| "repay 3")?;
    let acct3 = ledger.account(3).map_err(|_| "acct 3 post")?;
    let thr3 = ledger.throttle_bps(3).map_err(|_| "thr 3 post")?;
    if acct3.debt_balance != 100 || thr3 <= cfg.throttle_floor_bps || thr3 >= BPS_SCALE {
        return Err("free-rider recovery ramp invalid");
    }
    if !ledger.check_conservation_invariant() {
        return Err("final conservation invariant failed");
    }

    let mut sat = TitForTatLedger::new(cfg).map_err(|_| "sat new")?;
    sat.register_peer(7).map_err(|_| "sat reg 7")?;
    sat.register_peer(8).map_err(|_| "sat reg 8")?;
    let sat_added = sat
        .record_verified_contribution(7, u64::MAX)
        .map_err(|_| "sat max")?;
    let after_max = sat
        .record_verified_contribution(8, 500)
        .map_err(|_| "sat post max")?;
    if sat_added != 1_000 || after_max != 0 || !sat.check_conservation_invariant() {
        return Err("u64::MAX saturation broke invariant");
    }

    let mut full = TitForTatLedger::new(cfg).map_err(|_| "full new")?;
    let mut pid = 0u64;
    while pid < TFT_MAX_PEERS as u64 {
        full.register_peer(pid).map_err(|_| "full reg")?;
        pid += 1;
    }
    if full.register_peer(9_999) != Err(TitForTatError::CapacityExceeded) {
        return Err("tft peer capacity cap bypassed");
    }
    Ok(())
}

pub fn fmea_p10_sab_cl17_cl24_torn_write_guard() -> Result<(), &'static str> {
    if !verify_cl17_cl24_geometry() || CL25_CL31_FREE_BYTES != 896 {
        return Err("sab cl17..cl24 geometry invalid");
    }
    let expected_offsets = [
        (17u32, 544usize, SAB_CL17_MAGIC),
        (18u32, 576usize, SAB_CL18_MAGIC),
        (19u32, 608usize, SAB_CL19_MAGIC),
        (20u32, 640usize, SAB_CL20_MAGIC),
        (21u32, 672usize, SAB_CL21_MAGIC),
        (22u32, 704usize, SAB_CL22_MAGIC),
        (23u32, 736usize, SAB_CL23_MAGIC),
        (24u32, 768usize, SAB_CL24_MAGIC),
    ];

    let mut sab = vec![0i32; 800];
    let mut short_buf = [0i32; 575];

    for &(cl_id, off, magic) in &expected_offsets {
        if cl17_24_word_offset(cl_id).map_err(|_| "offset")? != off
            || cl17_24_expected_magic(cl_id).map_err(|_| "magic")? != magic
        {
            return Err("sab constant mismatch");
        }
        let mut payload = [0i32; 20];
        let mut p = 0usize;
        while p < 20 {
            payload[p] = (cl_id as i32) * 1_000 + (p as i32) * 3;
            p += 1;
        }
        let line = SabCl17To24Line::new_with_checksum(magic, SAB_CL17_CL24_VERSION, payload);
        write_cl17_24_line(&mut sab, cl_id, &line).map_err(|_| "write line")?;
        if read_cl17_24_line(&sab, cl_id).map_err(|_| "read line")? != line {
            return Err("sab line roundtrip mismatch");
        }

        let m_idx = cl17_24_word_index(cl_id, 0).map_err(|_| "m_idx")?;
        let v_idx = cl17_24_word_index(cl_id, 1).map_err(|_| "v_idx")?;
        let p_idx = cl17_24_word_index(cl_id, 7).map_err(|_| "p_idx")?;
        let c_idx = cl17_24_word_index(cl_id, CL17_24_CHECKSUM_WORD_IDX).map_err(|_| "c_idx")?;

        sab[m_idx] ^= 1;
        if read_cl17_24_line(&sab, cl_id) != Err(SabExt17Error::InvalidMagicOrVersion) {
            return Err("corrupted magic accepted");
        }
        sab[m_idx] ^= 1;

        sab[v_idx] = 2;
        if read_cl17_24_line(&sab, cl_id) != Err(SabExt17Error::InvalidMagicOrVersion) {
            return Err("corrupted version accepted");
        }
        sab[v_idx] = SAB_CL17_CL24_VERSION as i32;

        sab[p_idx] ^= 0x00FF;
        if read_cl17_24_line(&sab, cl_id) != Err(SabExt17Error::ChecksumMismatch) {
            return Err("torn-write payload accepted");
        }
        sab[p_idx] ^= 0x00FF;

        sab[c_idx] ^= 0x8000;
        if read_cl17_24_line(&sab, cl_id) != Err(SabExt17Error::ChecksumMismatch) {
            return Err("torn-write checksum accepted");
        }
        sab[c_idx] ^= 0x8000;

        if read_cl17_24_line(&sab, cl_id).map_err(|_| "recover")? != line {
            return Err("recovered line mismatch");
        }
    }

    let wrong_magic =
        SabCl17To24Line::new_with_checksum(SAB_CL18_MAGIC, SAB_CL17_CL24_VERSION, [0i32; 20]);
    if write_cl17_24_line(&mut sab, 17, &wrong_magic) != Err(SabExt17Error::InvalidMagicOrVersion) {
        return Err("cross-line magic write accepted");
    }
    if write_cl17_24_line(&mut short_buf, 17, &SabCl17To24Line::new_with_checksum(
        SAB_CL17_MAGIC,
        SAB_CL17_CL24_VERSION,
        [0i32; 20],
    )) != Err(SabExt17Error::BufferTooSmall)
    {
        return Err("short buffer write accepted");
    }
    if cl17_24_word_offset(16) != Err(SabExt17Error::InvalidCacheLineId)
        || cl17_24_word_offset(25) != Err(SabExt17Error::InvalidCacheLineId)
        || cl17_24_word_index(17, 32) != Err(SabExt17Error::FieldIndexOutOfBounds)
    {
        return Err("oob cl_id or field_idx accepted");
    }
    Ok(())
}

pub fn fmea_p10_cascade_forensic_replay() -> Result<(), &'static str> {
    if !verify_cl17_cl24_geometry() {
        return Err("sab geometry invalid");
    }
    let mut sab = vec![0i32; SAB_TOTAL_WORDS];

    if !verify_28_44x_exact_ratio() {
        return Err("mla ratio invalid");
    }
    let mut tok = [0i32; MLA_TOTAL_VALUES_PER_TOKEN_LAYER];
    tok[0] = 64;
    let _latent = compress_mla_token_q2(&tok, 32).map_err(|_| "mla compress")?;
    let c17 = SabCl17Telemetry {
        active_context_k_tokens: 1_024,
        mla_latent_dim: 512,
        mla_rope_dim: 64,
        compressed_bytes_per_token_layer: MLA_Q2_BYTES_PER_TOKEN_LAYER as u32,
        compression_ratio_num: 256,
        compression_ratio_den: 9,
        e8p_bits_per_weight_x100: 100,
        e8p_ratio_vs_fp16: 16,
        moe_total_params_b: 1_200,
        moe_active_params_b: 48,
        moe_required_512mib_tabs: MOE_1200B_REQUIRED_TABS as u32,
        block_tokens: 4_096,
        block_bytes: MLA_BLOCK_BYTES as u32,
        t_comm_us: 119_372,
        t_comp_us: 1_099_511,
        overlap_headroom_x100: 921,
        overlap_hidden_flag: 1,
        torus_rows: 16,
        torus_cols: 18,
        packets_in_flight: 586,
    };
    c17.encode_to_cl17(&mut sab[544..576]).map_err(|_| "enc17")?;

    let va = [Fp61Ext2Limb32::from_fp61(Fp61Limb32::from_u32_small(2)); 8];
    let vb = [Fp61Ext2Limb32::from_fp61(Fp61Limb32::from_u32_small(3)); 8];
    let vc = [Fp61Ext2Limb32::from_fp61(Fp61Limb32::from_u32_small(5)); 8];
    let vd = [Fp61Ext2Limb32::from_fp61(Fp61Limb32::from_u32_small(7)); 8];
    let sc_ev = sumcheck_deg4_round_eval(&va, &vb, &vc, &vd).map_err(|_| "sc")?;
    let r_ch = Fp61Ext2Limb32::from_fp61(Fp61Limb32::from_u32_small(11));
    let next_sc = sumcheck_deg4_lagrange_eval(&sc_ev, r_ch);
    let af = sumcheck_deg4_fold_table(&va, r_ch).map_err(|_| "af")?;
    let bf = sumcheck_deg4_fold_table(&vb, r_ch).map_err(|_| "bf")?;
    let cf = sumcheck_deg4_fold_table(&vc, r_ch).map_err(|_| "cf")?;
    let df = sumcheck_deg4_fold_table(&vd, r_ch).map_err(|_| "df")?;
    let mut f_sum = Fp61Ext2Limb32::zero();
    for j in 0..4 {
        f_sum = f_sum.add(af[j].mul(bf[j]).mul(cf[j].mul(df[j])));
    }
    if next_sc != f_sum {
        return Err("cascade sumcheck mismatch");
    }
    let c18 = SabCl18Telemetry {
        ntt_size: 16_384,
        ntt_stages: 14,
        ntt_workgroups: 128,
        sumcheck_rounds: 14,
        sumcheck_workgroups: 128,
        merkle_leaves: 16_384,
        merkle_levels: 14,
        merkle_workgroups: 128,
        staging_kib: 1_024,
        limbs_per_fp61: 2,
        gpu_prover_pass_count: 1,
        zero_diff_verified: 1,
        last_ntt_us: 145,
        last_sumcheck_us: 82,
        last_merkle_us: 41,
        root_word0: 0x97B3_00CA,
        root_word1: 0xABAC_17C9,
        root_word2: 0x1122_3344,
        root_word3: 0x5566_7788,
        epoch_id: 50,
    };
    c18.encode_to_cl18(&mut sab[576..608]).map_err(|_| "enc18")?;

    let m4 = evaluate_eagle3_speedup(
        EAGLE3_BRANCHES_M,
        EAGLE3_GAMMA,
        EAGLE3_ALPHA_Q24,
        EAGLE3_COST_C_Q24,
    )
    .map_err(|_| "e3")?;
    let mut router = DisaggregatedMeshRouter::new();
    router.register_node(PoolNode {
        node_id: 1,
        role: PoolRole::PrefillFiber,
        alive: true,
        used_pages: 0,
        max_pages: 8,
        bw_mbps: 1_000,
        rtt_ms: 4,
    });
    router.register_node(PoolNode {
        node_id: 10,
        role: PoolRole::DecodeEdge,
        alive: true,
        used_pages: 0,
        max_pages: 8,
        bw_mbps: 50,
        rtt_ms: 20,
    });
    router.register_node(PoolNode {
        node_id: 11,
        role: PoolRole::DecodeEdge,
        alive: true,
        used_pages: 0,
        max_pages: 8,
        bw_mbps: 50,
        rtt_ms: 25,
    });
    router.start_prefill(1, 2).map_err(|_| "sp1")?;
    router.record_prefill_page(1).map_err(|_| "rp1")?;
    router.record_prefill_page(1).map_err(|_| "rp2")?;
    let d1 = router.begin_handoff(1).map_err(|_| "bh1")?;
    router.mark_node_failed(d1).map_err(|_| "fail d1")?;
    let _d2 = router
        .reroute_failed_decode_handoff(1)
        .map_err(|_| "reroute1")?;
    for _ in 0..2 {
        router.send_kv_chunk(1).map_err(|_| "skv")?;
        router.ack_kv_chunk(1).map_err(|_| "akv")?;
    }
    router.commit_handoff(1).map_err(|_| "ch1")?;
    router.finish_decode(1).map_err(|_| "fd1")?;
    let c19 = SabCl19Telemetry {
        eagle3_branches_m: EAGLE3_BRANCHES_M as u32,
        eagle3_gamma: EAGLE3_GAMMA as u32,
        eagle3_alpha_q24: EAGLE3_ALPHA_Q24,
        eagle3_p_eff_q24: m4.p_eff_q24,
        eagle3_e_tree_q24: m4.e_tree_q24 as u32,
        eagle3_speedup_x100: m4.speedup_x100,
        residual_max_lsb_error: 0,
        prefill_nodes_alive: 1,
        decode_nodes_alive: 1,
        active_prefill_sessions: 0,
        active_handoff_sessions: 0,
        active_decode_sessions: 0,
        total_kv_pages_transferred: router.total_pages_transferred as u32,
        total_kv_pages_lost: 0,
        total_orphan_sessions: 0,
        handoff_reroutes: router.total_reroutes as u32,
        last_handoff_frames: 2,
        max_wire_frame_bytes: 1_056,
        invariant_check_passed: u32::from(router.check_all_pool_invariants()),
        epoch_id: 50,
    };
    c19.encode_to_cl19(&mut sab[608..640]).map_err(|_| "enc19")?;

    let mac_key = Fp61Ext2::new(0x1122_3344_5566_7788, 0x0987_6543_21FE_DCBA);
    let preset = SplineSpec::silu_preset();
    let (sk0, sk1) =
        generate_spline_1rtt_keys(&preset, 100, mac_key, [1; 4], [2; 4]).map_err(|_| "sk")?;
    let x = 4_096u16;
    let pub_x = (x + sk0.r_mask_share + sk1.r_mask_share) & (DCF_DOMAIN_SIZE - 1);
    let sh0 = eval_spline_1rtt_local(&sk0, pub_x).map_err(|_| "sh0")?;
    let sh1 = eval_spline_1rtt_local(&sk1, pub_x).map_err(|_| "sh1")?;
    let _ = verify_and_open_spdz(sh0, sh1, mac_key).map_err(|_| "open spdz")?;
    let mut bad_sh = sh1;
    bad_sh.value_share = fss_fp61_add(bad_sh.value_share, 1);
    let spdz_fail = u32::from(verify_and_open_spdz(sh0, bad_sh, mac_key).is_err());
    let c20 = SabCl20Telemetry {
        dcf_depth: 14,
        dcf_domain_size: u32::from(DCF_DOMAIN_SIZE),
        online_rtt_count: 1,
        rtt_reduction_factor: 16,
        silu_evals: 1,
        rsqrt_evals: 0,
        exp_evals: 0,
        topk_evals: 0,
        spdz_mac_checks_passed: 1,
        spdz_mac_failures: spdz_fail,
        silent_ot_base_count: 128,
        silent_ot_expanded_count: 4_096,
        dealerless_audit_passed: 1,
        dealer_trusted_flag: 0,
        last_wire_frame_bytes: 208,
        audit_digest_w0: 0xAA11_BB22,
        audit_digest_w1: 0xCC33_DD44,
        audit_digest_w2: 0xEE55_FF66,
        audit_digest_w3: 0x7788_9900,
        epoch_id: 50,
    };
    c20.encode_to_cl20(&mut sab[640..672]).map_err(|_| "enc20")?;

    let mut quorum = ConsensusVoteQuorum::try_new(50, 4).map_err(|_| "q50")?;
    let msig = vec![0x22u8; MLDSA65_SIG_BYTES];
    let _ = quorum
        .record_verified_vote(1, ConsensusSignatureSuite::MlDsa65FastDag, &msig)
        .map_err(|_| "qv1")?;
    let _ = quorum
        .record_verified_vote(2, ConsensusSignatureSuite::MlDsa65FastDag, &msig)
        .map_err(|_| "qv2")?;
    let committed = quorum
        .record_verified_vote(3, ConsensusSignatureSuite::MlDsa65FastDag, &msig)
        .map_err(|_| "qv3")?;
    let mut mix = LoopixMixNode::with_capacity(4);
    let cell = encode_loopix_wire_frame(
        50,
        1,
        LoopixCellMeta {
            kind: LoopixPacketKind::RealPayload,
            hop_remaining: 3,
            delay_ms: 15,
            loop_probe_id: 0,
            body_len: 3,
        },
        b"s50",
        0x50,
    )
    .map_err(|_| "lcell")?;
    mix.ingress_cell(0, cell).map_err(|_| "ming")?;
    let _ = mix.release_ready(50);
    let c21 = SabCl21Telemetry {
        mldsa65_verified_count: 3,
        slhdsa128s_verified_count: 0,
        dual_pq_quorum_commits: u32::from(committed),
        sig_verify_failures: 0,
        loopix_real_emitted: mix.forwarded_real_count as u32,
        loopix_drop_chaff_emitted: 0,
        loopix_loop_chaff_emitted: 0,
        loopix_loops_returned: 0,
        loopix_mix_queue_depth: mix.queued_len() as u32,
        loopix_mean_delay_ms: 15,
        loopix_lambda_total_q24: LOOPIX_Q24_ONE,
        loopix_mu_mix_q24: LOOPIX_Q24_ONE * 20,
        loopix_trickle_alarm: 0,
        fixed_wire_frame_bytes: LOOPIX_FIXED_FRAME_BYTES as u32,
        mldsa_q_modulus: MLDSA65_Q as u32,
        mldsa_zeta_root: MLDSA65_ZETA as u32,
        slhdsa_sig_bytes: SLHDSA128S_SIG_BYTES as u32,
        active_validators: 4,
        quorum_threshold: 3,
        epoch_id: 50,
    };
    c21.encode_to_cl21(&mut sab[672..704]).map_err(|_| "enc21")?;

    let local_id =
        NodeId256::from_mldsa65_pk(&vec![0x11u8; MLDSA65_PK_BYTES]).map_err(|_| "lid")?;
    let mut dht = PqKademliaTable::new(local_id);
    let mut rln_ver = RlnEpochVerifier::new();
    let sp_a0 = 0x1928_3746_5564_7382 % RLN_P61;
    let sp_com = rln_identity_commitment(sp_a0).map_err(|_| "spcom")?;
    let mut sp_id = local_id.0;
    sp_id[0] ^= 0x80;
    dht.insert_or_touch(KadPeerEntry {
        node_id: NodeId256(sp_id),
        rln_identity_commitment: sp_com,
        last_seen_epoch: 50,
        endpoint_hash: 1,
    })
    .map_err(|_| "sp_ins")?;
    let s1 = generate_rln_signal(sp_a0, 50, b"m1").map_err(|_| "rs1")?;
    let s2 = generate_rln_signal(sp_a0, 50, b"m2").map_err(|_| "rs2")?;
    rln_ver.submit_signal(s1, &mut dht).map_err(|_| "sub1")?;
    let slashed = matches!(
        rln_ver.submit_signal(s2, &mut dht).map_err(|_| "sub2")?,
        RlnVerifyOutcome::SlashedSpammer(_)
    );
    let c22 = SabCl22Telemetry {
        kad_k_bucket_size: KAD_K as u32,
        kad_alpha_parallel: KAD_ALPHA as u32,
        kad_active_peers: dht.total_peers() as u32,
        kad_non_empty_buckets: dht.non_empty_buckets() as u32,
        kad_lookup_hops_last: 1,
        kad_spof_rendezvous_bypassed: 1,
        rln_current_epoch: 50,
        rln_signals_accepted: 1,
        rln_replays_ignored: 0,
        rln_sybils_slashed: u32::from(slashed),
        rln_secrets_recovered: u32::from(slashed),
        rln_pruned_bucket_entries: u32::from(slashed),
        rln_banlist_size: u32::from(slashed),
        last_wire_frame_bytes: 128,
        wire_kind: 10,
        wire_subkind: 6,
        invariant_check_passed: u32::from(dht.verify_bucket_invariants()),
        mldsa_id_bound_flag: 1,
        active_slashed_flag: u32::from(slashed),
        epoch_id: 50,
    };
    c22.encode_to_cl22(&mut sab[704..736]).map_err(|_| "enc22")?;

    let mk_plan =
        plan_megakernel_tiling(128, COOP_TILE_M, COOP_TILE_N, COOP_TILE_K).map_err(|_| "mk")?;
    let AjtaiFoldFixtures {
        intervals: ivs,
        children: chs,
        ..
    } = build_ajtai_children(50).map_err(|_| "aj")?;
    let lf_proof = fold_16ary_commitments(50, 4, &ivs, &chs).map_err(|_| "lf")?;
    verify_16ary_fold(&ivs, &chs, &lf_proof).map_err(|_| "lfv")?;
    let c23 = SabCl23Telemetry {
        fused_pipeline_stages: mk_plan.fused_stages,
        fused_dispatch_count: mk_plan.dispatch_count,
        launch_reduction_bps: mk_plan.launch_reduction_bps,
        megakernel_shmem_bytes: mk_plan.shmem_bytes,
        megakernel_wg_size: mk_plan.workgroup_size,
        coop_tile_m: mk_plan.tile_m,
        coop_tile_n: mk_plan.tile_n,
        coop_tile_k: mk_plan.tile_k,
        xor_swizzle_banks: mk_plan.xor_swizzle_banks,
        ring_q: RING_Q,
        ring_n: RING_N as u32,
        ajtai_rows: AJTAI_ROWS as u32,
        ajtai_cols: AJTAI_COLS as u32,
        fold_arity: FOLD_ARITY_16 as u32,
        leaves_depth_4: LEAVES_DEPTH_4 as u32,
        gain_vs_4ary_d4: GAIN_VS_4ARY_D4 as u32,
        last_wire_frame_bytes: 168,
        wire_kind: 10,
        wire_subkind: 5,
        epoch_id: 50,
    };
    c23.encode_to_cl23(&mut sab[736..768]).map_err(|_| "enc23")?;

    let mut lora = build_lora_state().map_err(|_| "lora50")?;
    let plen = lora.total_lora_params();
    let p_ok = SecretSharedGradQ824::split_secret_q824(&vec![Q824_ONE / 16; plen], 0, [1; 4]);
    let mut byz = vec![0i64; plen];
    byz[0] = Q824_ONE * 400;
    let p_byz = SecretSharedGradQ824::split_secret_q824(&byz, 0, [2; 4]);
    let lrep = aggregate_and_apply_mpc_epoch(&mut lora, &[p_ok, p_byz]).map_err(|_| "lagg")?;
    let bank = build_pir_bank(PIR_MAX_SHARDS).map_err(|_| "bank50")?;
    let qp = generate_dpf_pir_query(7, PIR_MAX_SHARDS as u16, [3; 4], [4; 4]).map_err(|_| "qp")?;
    let pr0 = eval_opfs_pir_shard_bank(&qp.key0, &bank).map_err(|_| "pr0")?;
    let pr1 = eval_opfs_pir_shard_bank(&qp.key1, &bank).map_err(|_| "pr1")?;
    let rec_shard = combine_pir_responses(&pr0, &pr1).map_err(|_| "comb50")?;
    if rec_shard != bank[7] {
        return Err("cascade pir recovery mismatch");
    }
    let qv = [3u64; PIR_VECTOR_DIM];
    let rag_dot = confidential_rag_dot_score(&qv, &rec_shard.values).map_err(|_| "ragdot")?;
    let c24 = SabCl24Telemetry {
        lora_rank: LORA_RANK as u32,
        lora_in_dim: lora.config.in_dim as u32,
        lora_out_dim: lora.config.out_dim as u32,
        lora_epoch: lora.epoch as u32,
        frozen_base_digest_w0: u32::from_le_bytes([
            lora.frozen_base_digest[0],
            lora.frozen_base_digest[1],
            lora.frozen_base_digest[2],
            lora.frozen_base_digest[3],
        ]),
        frozen_base_digest_w1: u32::from_le_bytes([
            lora.frozen_base_digest[4],
            lora.frozen_base_digest[5],
            lora.frozen_base_digest[6],
            lora.frozen_base_digest[7],
        ]),
        frozen_base_invariant_flag: u32::from(lrep.frozen_base_digest_preserved),
        mpc_peer_count: lrep.peers_aggregated,
        mpc_byzantine_clipped: lrep.peers_clipped,
        mpc_norm_cap_q824_hi: 4,
        pir_shard_count: PIR_MAX_SHARDS as u32,
        pir_vector_dim: PIR_VECTOR_DIM as u32,
        pir_shards_scanned_last: pr0.num_shards_scanned,
        pir_index_blind_flag: 1,
        last_wire_frame_bytes: 160,
        wire_kind: 14,
        wire_subkind: 0x0A,
        invariant_check_passed: 1,
        rag_dot_score_lo: rag_dot as u32,
        epoch_id: 50,
    };
    c24.encode_to_cl24(&mut sab[768..800]).map_err(|_| "enc24")?;

    let mut tft = TitForTatLedger::new(TitForTatConfig {
        max_credit_window: 1_000,
        max_debt_cap: 200,
        decay_bps: 1_000,
        min_reciprocity_bps: 8_000,
        throttle_floor_bps: 1_000,
    })
    .map_err(|_| "tft50")?;
    tft.register_peer(1).map_err(|_| "t1")?;
    let _ = tft
        .request_compute_consumption(1, 200)
        .map_err(|_| "tc")?;
    if tft.request_compute_consumption(1, 1) != Err(TitForTatError::DebtCapExceeded)
        || !tft.check_conservation_invariant()
    {
        return Err("cascade tft isolation failed");
    }

    let flight_word_start = FLIGHT_RECORDER_BYTE_START / 4;
    let total_frames = 20_000usize;
    let incidents = [(17_100usize, 2i32, 19i32), (18_250, 3, 22), (19_500, 3, 23), (19_900, 2, 24)];
    let mut seq = 1usize;
    while seq <= total_frames {
        let slot = seq % FLIGHT_CAPACITY;
        let base = flight_word_start + slot * EVENT_WORDS;
        let mut severity = 1i32;
        let mut subsystem = 17i32;
        for &(inc_seq, inc_sev, inc_sub) in &incidents {
            if seq == inc_seq {
                severity = inc_sev;
                subsystem = inc_sub;
            }
        }
        sab[base] = seq as i32;
        sab[base + 3] = severity;
        sab[base + 4] = subsystem;
        sab[base + 10] = 240;
        sab[base + 11] = 10_000;
        sab[base + 15] = fnv1a_words(&sab[base..base + 15]) as i32;
        seq += 1;
    }

    for cl_id in 17u32..=24u32 {
        let _ = read_cl17_24_line(&sab, cl_id).map_err(|_| "cl17..24 torn after wrap")?;
    }
    if SabCl17Telemetry::decode_from_cl17(&sab[SAB_CL17_I32_BASE..SAB_CL17_I32_BASE + 32])
        .map_err(|_| "d17")?
        != c17
        || SabCl18Telemetry::decode_from_cl18(&sab[SAB_CL18_I32_BASE..SAB_CL18_I32_BASE + 32])
            .map_err(|_| "d18")?
            != c18
        || SabCl19Telemetry::decode_from_cl19(&sab[SAB_CL19_I32_BASE..SAB_CL19_I32_BASE + 32])
            .map_err(|_| "d19")?
            != c19
        || SabCl20Telemetry::decode_from_cl20(&sab[SAB_CL20_I32_BASE..SAB_CL20_I32_BASE + 32])
            .map_err(|_| "d20")?
            != c20
        || SabCl21Telemetry::decode_from_cl21(&sab[SAB_CL21_I32_BASE..SAB_CL21_I32_BASE + 32])
            .map_err(|_| "d21")?
            != c21
        || SabCl22Telemetry::decode_from_cl22(&sab[SAB_CL22_I32_BASE..SAB_CL22_I32_BASE + 32])
            .map_err(|_| "d22")?
            != c22
        || SabCl23Telemetry::decode_from_cl23(&sab[SAB_CL23_I32_BASE..SAB_CL23_I32_BASE + 32])
            .map_err(|_| "d23")?
            != c23
        || SabCl24Telemetry::decode_from_cl24(&sab[SAB_CL24_I32_BASE..SAB_CL24_I32_BASE + 32])
            .map_err(|_| "d24")?
            != c24
    {
        return Err("cl17..cl24 cross-decode mismatch after wraparound");
    }

    let free_word_start = CL25_CL31_FREE_START / 4;
    let free_word_end = free_word_start + (CL25_CL31_FREE_BYTES / 4);
    for &w in &sab[free_word_start..free_word_end] {
        if w != 0 {
            return Err("cl25..cl31 free region polluted");
        }
    }

    let head_slot = total_frames % FLIGHT_CAPACITY;
    let mut found = [false; 4];
    let mut saw_seq1 = false;
    let mut saw_head = false;
    let mut back = 0usize;
    while back < FLIGHT_CAPACITY {
        let slot = (head_slot + FLIGHT_CAPACITY - back) % FLIGHT_CAPACITY;
        let base = flight_word_start + slot * EVENT_WORDS;
        let csum = fnv1a_words(&sab[base..base + 15]) as i32;
        if sab[base + 15] != csum {
            return Err("forensic frame checksum corrupted");
        }
        let fseq = sab[base] as usize;
        if fseq == 1 {
            saw_seq1 = true;
        }
        if fseq == total_frames {
            saw_head = true;
        }
        for (idx, &(inc_seq, inc_sev, inc_sub)) in incidents.iter().enumerate() {
            if fseq == inc_seq && sab[base + 3] == inc_sev && sab[base + 4] == inc_sub {
                found[idx] = true;
            }
        }
        back += 1;
    }
    if saw_seq1 || !saw_head || !found.iter().all(|&ok| ok) {
        return Err("forensic wraparound replay failed to recover cascade incidents");
    }
    Ok(())
}
