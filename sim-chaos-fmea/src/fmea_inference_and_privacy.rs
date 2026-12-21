use std::collections::BTreeSet;

use pm_eagle_disagg::disaggregated_pool_router::{
    DisaggregatedMeshRouter, PoolNode, PoolRole, SessionPhase,
};
use pm_eagle_disagg::eagle3_tree_verifier::{
    EAGLE3_ALPHA_Q24, EAGLE3_BRANCHES_M, EAGLE3_COST_C_Q24, EAGLE3_GAMMA,
    EAGLE3_TARGET_SPEEDUP_X100, Q24_ONE as EAGLE_Q24_ONE, evaluate_eagle3_speedup,
    sample_m4_tree_step, verify_m4_residual_conservation,
};
use pm_eagle_disagg::{EagleDisaggError, SAB_CL19_I32_WORDS, SabCl19Telemetry};
use pm_mla_latent::mla_q2_compressor::{
    DEFAULT_MODEL_LAYERS, MLA_BLOCK_BYTES, MLA_Q2_BYTES_PER_TOKEN_LAYER,
    MLA_TOTAL_VALUES_PER_TOKEN_LAYER, MlaQ2TokenLatent, TOKENS_1M, compress_mla_token_q2,
    compute_context_budget, decompress_mla_token_q2, mla_q2_rotated_dot, quantize_q2_scalar,
    rotate_mla_vector_wht8, verify_28_44x_exact_ratio,
};
use pm_mla_latent::ring_torus_2d_overlap::compute_overlap_schedule;
use pm_mla_latent::sub1bit_e8p_codec::{
    E8P_WEIGHTS_PER_CODE, MOE_1200B_ACTIVE_PARAMS, MOE_1200B_REQUIRED_TABS,
    MOE_1200B_TOTAL_PARAMS, TAB_VRAM_BUDGET_BYTES, decode_e8p_code, encode_e8p_block,
    gemv_e8p_row, is_e8_even_sum, pack_e8p_u32, plan_moe_swarm, unpack_e8p_u32,
};
use pm_mla_latent::{MlaLatentError, SAB_CL17_I32_WORDS, SabCl17Telemetry};
use pm_mpc_fss::dcf_comparison_tree::{
    DCF_DOMAIN_SIZE, Fp61Ext2, P61 as FSS_P61, dcf_eval, dcf_eval_authenticated, dcf_gen,
    dcf_gen_authenticated, fp61_add as fss_fp61_add,
};
use pm_mpc_fss::nonlinear_spline_1rtt::{
    SplineSpec, eval_spline_1rtt_local, generate_spline_1rtt_keys, verify_and_open_spdz,
};
use pm_mpc_fss::{MpcFssError, SAB_CL20_I32_WORDS, SabCl20Telemetry};
use pm_pq_sig_mixnet::loopix_poisson_mix::{
    LOOPIX_FIXED_FRAME_BYTES, LoopixCellMeta, LoopixMixNode, LoopixMixRatesQ24, LoopixPacketKind,
    Q24_ONE as LOOPIX_Q24_ONE, decode_loopix_wire_frame, detect_trickle_attack,
    encode_loopix_wire_frame, sample_exponential_delay_ms,
};
use pm_pq_sig_mixnet::pq_consensus_sig::{
    ConsensusSignatureSuite, ConsensusVoteQuorum, MLDSA65_PK_BYTES, MLDSA65_Q, MLDSA65_SIG_BYTES,
    MLDSA65_ZETA, SLHDSA128S_SIG_BYTES, fragment_pq_signature_to_wire,
    reassemble_pq_signature_from_wire, verify_mldsa65_ntt_parameters,
};
use pm_pq_sig_mixnet::{
    IPV6_MIN_MTU_BYTES, PqSigMixnetError, SAB_CL21_I32_WORDS, SabCl21Telemetry,
    WIRE_MAX_FRAME_BYTES,
};
use pm_rln_dht::pq_kademlia_table::{KAD_ALPHA, KAD_K, KadPeerEntry, NodeId256, PqKademliaTable};
use pm_rln_dht::wire_dht_rln::{
    DHT_RLN_MAX_BODY_BYTES, DhtRlnMsgType, DhtRlnWireEnvelope, encode_dht_rln_wire_frame,
};
use pm_rln_dht::zk_rln_nullifier::{
    P61 as RLN_P61, RlnEpochVerifier, RlnVerifyOutcome, generate_rln_signal,
    recover_secret_from_double_signal, rln_identity_commitment,
};
use pm_rln_dht::{RlnDhtError, SAB_CL22_I32_WORDS, SabCl22Telemetry};
use pm_webgpu_prover::fp61_u32_limbs::{
    Fp61Ext2Limb32, Fp61Limb32, LIMB_HI_MASK, LIMB_LO_MASK, P61_U64,
};
use pm_webgpu_prover::gpu_ntt_sumcheck_plan::{
    NttDispatchPlan, SumCheckDeg4Plan, ntt_fp61_ext2_inplace, sumcheck_deg4_fold_table,
    sumcheck_deg4_lagrange_eval, sumcheck_deg4_round_eval,
};
use pm_webgpu_prover::{SAB_CL18_I32_WORDS, SabCl18Telemetry, WebGpuProverError};

fn synth_ext2(seed: u64) -> Fp61Ext2Limb32 {
    let x0 = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x1234_5678_9ABC_DEF0;
    let x1 = seed.wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ 0x0FED_CBA9_8765_4321;
    Fp61Ext2Limb32 {
        c0: Fp61Limb32::from_u64_mod(x0),
        c1: Fp61Limb32::from_u64_mod(x1),
    }
}

pub fn fmea_p9_mla_latent_q2_dequant_fault() -> Result<(), &'static str> {
    if !verify_28_44x_exact_ratio() {
        return Err("mla 28.44x ratio invalid");
    }
    let budget_1m = compute_context_budget(TOKENS_1M, DEFAULT_MODEL_LAYERS)
        .map_err(|_| "context budget failed")?;
    if budget_1m.mla_gib_x100 != 1_125 {
        return Err("mla 1m budget mismatch");
    }
    if compute_context_budget(u64::MAX, 2) != Err(MlaLatentError::Overflow) {
        return Err("overflow context budget not rejected");
    }
    if quantize_q2_scalar(16, 0) != Err(MlaLatentError::InvalidStepScale) {
        return Err("zero q2 step accepted");
    }
    if quantize_q2_scalar(16, -3) != Err(MlaLatentError::InvalidStepScale) {
        return Err("negative q2 step accepted");
    }
    if compute_overlap_schedule(MLA_BLOCK_BYTES, 0, 25_000, 1_099_511)
        != Err(MlaLatentError::ZeroBandwidth)
    {
        return Err("zero bandwidth schedule accepted");
    }

    let mut token = [0i32; MLA_TOTAL_VALUES_PER_TOKEN_LAYER];
    let mut i = 0usize;
    while i < token.len() {
        let sign = if i.is_multiple_of(2) { 12 } else { -12 };
        token[i] = sign * ((i % 4) as i32 + 1);
        i += 1;
    }
    let step = 32i32;
    if compress_mla_token_q2(&token, 0) != Err(MlaLatentError::InvalidStepScale) {
        return Err("compress zero step accepted");
    }
    let latent = compress_mla_token_q2(&token, step).map_err(|_| "compress failed")?;
    if decompress_mla_token_q2(&latent, 0) != Err(MlaLatentError::InvalidStepScale) {
        return Err("decompress zero step accepted");
    }
    let words = latent.to_u32_words();
    if MlaQ2TokenLatent::from_u32_words(&words) != latent {
        return Err("latent u32 roundtrip mismatch");
    }

    let q_rot = rotate_mla_vector_wht8(&token);
    let clean_score = mla_q2_rotated_dot(&q_rot, &latent);

    let mut corrupted = latent;
    corrupted.packed[0] ^= 0xFF;
    corrupted.packed[MLA_Q2_BYTES_PER_TOKEN_LAYER / 2] ^= 0xAA;
    corrupted.packed[MLA_Q2_BYTES_PER_TOKEN_LAYER - 1] = 0xFF;
    let decomp_corrupt = decompress_mla_token_q2(&corrupted, step).map_err(|_| "decomp corrupt")?;
    let max_abs_bound = 3 * step;
    for &val in &decomp_corrupt {
        if val < -max_abs_bound || val > max_abs_bound {
            return Err("q2 dequant exceeded bound");
        }
    }
    let corrupt_score = mla_q2_rotated_dot(&q_rot, &corrupted);
    if corrupt_score == clean_score {
        return Err("corrupted latent dot matched clean latent");
    }

    let tele = SabCl17Telemetry {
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
    let mut cl17 = [0i32; SAB_CL17_I32_WORDS];
    tele.encode_to_cl17(&mut cl17).map_err(|_| "cl17 encode")?;
    if SabCl17Telemetry::decode_from_cl17(&cl17).map_err(|_| "cl17 decode")? != tele {
        return Err("cl17 roundtrip mismatch");
    }
    cl17[5] ^= 1;
    if SabCl17Telemetry::decode_from_cl17(&cl17) != Err(MlaLatentError::TelemetryChecksumMismatch) {
        return Err("cl17 corrupted payload accepted");
    }
    cl17[5] ^= 1;
    cl17[0] ^= 1;
    if SabCl17Telemetry::decode_from_cl17(&cl17) != Err(MlaLatentError::TelemetryMagicMismatch) {
        return Err("cl17 corrupted magic accepted");
    }
    Ok(())
}

pub fn fmea_p9_e8p_codebook_bitflip_recovery() -> Result<(), &'static str> {
    let mut seen = [[0i8; E8P_WEIGHTS_PER_CODE]; 256];
    let mut c = 0u16;
    while c < 256 {
        let code = c as u8;
        let vec_w = decode_e8p_code(code);
        if !is_e8_even_sum(vec_w) {
            return Err("e8p code failed even sum");
        }
        let mut norm_sq = 0i32;
        for &w in &vec_w {
            if !(-2..=2).contains(&w) {
                return Err("e8p coord out of range");
            }
            norm_sq += i32::from(w) * i32::from(w);
        }
        if norm_sq != 0 && norm_sq != 4 && norm_sq != 8 {
            return Err("e8p norm squared invalid");
        }
        let scaled = [
            i32::from(vec_w[0]) * 16,
            i32::from(vec_w[1]) * 16,
            i32::from(vec_w[2]) * 16,
            i32::from(vec_w[3]) * 16,
            i32::from(vec_w[4]) * 16,
            i32::from(vec_w[5]) * 16,
            i32::from(vec_w[6]) * 16,
            i32::from(vec_w[7]) * 16,
        ];
        if encode_e8p_block(&scaled, 16).map_err(|_| "e8p encode")? != code {
            return Err("e8p encode roundtrip mismatch");
        }
        seen[usize::from(code)] = vec_w;
        c += 1;
    }
    let mut a = 0usize;
    while a < 256 {
        let mut b = a + 1;
        while b < 256 {
            if seen[a] == seen[b] {
                return Err("e8p codebook collision");
            }
            b += 1;
        }
        a += 1;
    }

    if encode_e8p_block(&[0i32; 8], 0) != Err(MlaLatentError::InvalidStepScale) {
        return Err("e8p zero scale accepted");
    }
    if gemv_e8p_row(&[0u32], &[1i32; 16]) != Err(MlaLatentError::InvalidDimension) {
        return Err("e8p short activation accepted");
    }

    let orig_codes = [0x2Au8, 0x85u8, 0xF0u8, 0xF5u8];
    let orig_word = pack_e8p_u32(orig_codes);
    let mut acts = [0i32; 32];
    let mut idx = 0usize;
    while idx < acts.len() {
        acts[idx] = ((idx as i32) * (idx as i32) * 7 + (idx as i32) * 19 + 5)
            * if idx.is_multiple_of(3) { -1 } else { 1 };
        idx += 1;
    }
    let orig_dot = gemv_e8p_row(&[orig_word], &acts).map_err(|_| "orig gemv")?;

    let mut bit = 0u32;
    while bit < 32 {
        let flip_mask = 1u32 << bit;
        let flipped_word = orig_word ^ flip_mask;
        let flipped_codes = unpack_e8p_u32(flipped_word);
        let mut decoded_changed = false;
        for (lane, &fc) in flipped_codes.iter().enumerate() {
            let fv = decode_e8p_code(fc);
            if !is_e8_even_sum(fv) {
                return Err("bitflipped e8p code broke lattice constraint");
            }
            if fv != decode_e8p_code(orig_codes[lane]) {
                decoded_changed = true;
            }
        }
        if !decoded_changed {
            return Err("e8p bitflip did not alter decoded lattice vector");
        }
        let flipped_dot = gemv_e8p_row(&[flipped_word], &acts).map_err(|_| "flip gemv")?;
        if flipped_dot == orig_dot {
            return Err("e8p bitflip went undetected in gemv");
        }
        let recovered_word = flipped_word ^ flip_mask;
        if unpack_e8p_u32(recovered_word) != orig_codes {
            return Err("e8p bitflip code recovery failed");
        }
        let recovered_dot = gemv_e8p_row(&[recovered_word], &acts).map_err(|_| "rec gemv")?;
        if recovered_dot != orig_dot {
            return Err("e8p bitflip gemv recovery failed");
        }
        bit += 1;
    }

    let plan = plan_moe_swarm(
        MOE_1200B_TOTAL_PARAMS,
        MOE_1200B_ACTIVE_PARAMS,
        TAB_VRAM_BUDGET_BYTES,
    )
    .map_err(|_| "moe plan failed")?;
    if plan.required_tabs != MOE_1200B_REQUIRED_TABS {
        return Err("moe 1200b tab count mismatch");
    }
    if plan_moe_swarm(MOE_1200B_TOTAL_PARAMS, MOE_1200B_ACTIVE_PARAMS, 0)
        != Err(MlaLatentError::InvalidDimension)
    {
        return Err("zero tab budget accepted");
    }
    Ok(())
}

pub fn fmea_p9_webgpu_prover_sumcheck_forgery() -> Result<(), &'static str> {
    let ntt_plan = NttDispatchPlan::build(16_384).map_err(|_| "ntt plan")?;
    if ntt_plan.workgroups_x != 128 {
        return Err("ntt workgroups mismatch");
    }
    if NttDispatchPlan::build(15_000) != Err(WebGpuProverError::InvalidPowerOfTwo) {
        return Err("non-pow2 ntt accepted");
    }
    if NttDispatchPlan::build(32_768) != Err(WebGpuProverError::UnsupportedNttSize) {
        return Err("oversized ntt accepted");
    }
    let sc_plan = SumCheckDeg4Plan::build(16_384).map_err(|_| "sc plan")?;
    if sc_plan.rounds != 14 {
        return Err("sumcheck rounds mismatch");
    }
    if SumCheckDeg4Plan::build(6) != Err(WebGpuProverError::InvalidPowerOfTwo) {
        return Err("non-pow2 sumcheck accepted");
    }
    if Fp61Limb32::from_u64_checked(P61_U64) != Err(WebGpuProverError::NonCanonicalLimb) {
        return Err("non-canonical u64 limb accepted");
    }
    if Fp61Limb32::from_u32_pair([LIMB_LO_MASK, LIMB_HI_MASK])
        != Err(WebGpuProverError::NonCanonicalLimb)
    {
        return Err("modulus limb pair accepted");
    }

    let n = 32usize;
    let a: Vec<Fp61Ext2Limb32> = (1..=n).map(|i| synth_ext2(i as u64)).collect();
    let b: Vec<Fp61Ext2Limb32> = (1..=n).map(|i| synth_ext2((i + 100) as u64)).collect();
    let c: Vec<Fp61Ext2Limb32> = (1..=n).map(|i| synth_ext2((i + 200) as u64)).collect();
    let d: Vec<Fp61Ext2Limb32> = (1..=n).map(|i| synth_ext2((i + 300) as u64)).collect();

    let mut claim = Fp61Ext2Limb32::zero();
    let mut i = 0usize;
    while i < n {
        claim = claim.add(a[i].mul(b[i]).mul(c[i].mul(d[i])));
        i += 1;
    }
    let evals = sumcheck_deg4_round_eval(&a, &b, &c, &d).map_err(|_| "sc eval")?;
    if evals[0].add(evals[1]) != claim {
        return Err("honest sumcheck claim mismatch");
    }

    let challenge = synth_ext2(7_777);
    let expected_next = sumcheck_deg4_lagrange_eval(&evals, challenge);
    let af = sumcheck_deg4_fold_table(&a, challenge).map_err(|_| "fold a")?;
    let bf = sumcheck_deg4_fold_table(&b, challenge).map_err(|_| "fold b")?;
    let cf = sumcheck_deg4_fold_table(&c, challenge).map_err(|_| "fold c")?;
    let df = sumcheck_deg4_fold_table(&d, challenge).map_err(|_| "fold d")?;
    let mut folded_sum = Fp61Ext2Limb32::zero();
    let mut j = 0usize;
    while j < n / 2 {
        folded_sum = folded_sum.add(af[j].mul(bf[j]).mul(cf[j].mul(df[j])));
        j += 1;
    }
    if expected_next != folded_sum {
        return Err("honest sumcheck fold mismatch");
    }

    let mut forged_claim = evals;
    forged_claim[0] = forged_claim[0].add(Fp61Ext2Limb32::one());
    if forged_claim[0].add(forged_claim[1]) == claim {
        return Err("additive sumcheck forgery passed claim check");
    }

    let mut forged_comp = evals;
    forged_comp[0] = forged_comp[0].add(Fp61Ext2Limb32::one());
    forged_comp[1] = forged_comp[1].sub(Fp61Ext2Limb32::one());
    if forged_comp[0].add(forged_comp[1]) != claim {
        return Err("compensated forgery test setup invalid");
    }
    if sumcheck_deg4_lagrange_eval(&forged_comp, challenge) == folded_sum {
        return Err("compensated sumcheck forgery bypassed lagrange binding");
    }

    let mut forged_hi = evals;
    forged_hi[3] = forged_hi[3].add(Fp61Ext2Limb32::omega_14());
    if sumcheck_deg4_lagrange_eval(&forged_hi, challenge) == folded_sum {
        return Err("high-degree sumcheck forgery bypassed lagrange binding");
    }

    let orig_ntt: Vec<Fp61Ext2Limb32> = (0u64..64u64).map(synth_ext2).collect();
    let mut buf = orig_ntt.clone();
    ntt_fp61_ext2_inplace(&mut buf, false).map_err(|_| "ntt fwd")?;
    buf[7] = buf[7].add(Fp61Ext2Limb32::one());
    ntt_fp61_ext2_inplace(&mut buf, true).map_err(|_| "ntt inv")?;
    if buf == orig_ntt {
        return Err("corrupted ntt coefficient went undetected");
    }

    let tele = SabCl18Telemetry {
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
        last_ntt_us: 140,
        last_sumcheck_us: 80,
        last_merkle_us: 40,
        root_word0: 0x1122_3344,
        root_word1: 0x5566_7788,
        root_word2: 0x99AA_BBCC,
        root_word3: 0xDDEE_FF00,
        epoch_id: 40,
    };
    let mut cl18 = [0i32; SAB_CL18_I32_WORDS];
    tele.encode_to_cl18(&mut cl18).map_err(|_| "cl18 encode")?;
    if SabCl18Telemetry::decode_from_cl18(&cl18).map_err(|_| "cl18 decode")? != tele {
        return Err("cl18 roundtrip mismatch");
    }
    cl18[22] ^= 1;
    if SabCl18Telemetry::decode_from_cl18(&cl18) != Err(WebGpuProverError::TelemetryChecksumMismatch)
    {
        return Err("cl18 corrupted checksum accepted");
    }
    Ok(())
}

pub fn fmea_p9_eagle3_draft_rollback_integrity() -> Result<(), &'static str> {
    let m4 = evaluate_eagle3_speedup(
        EAGLE3_BRANCHES_M,
        EAGLE3_GAMMA,
        EAGLE3_ALPHA_Q24,
        EAGLE3_COST_C_Q24,
    )
    .map_err(|_| "eagle3 eval")?;
    if m4.speedup_x100 != EAGLE3_TARGET_SPEEDUP_X100 {
        return Err("eagle3 speedup mismatch");
    }
    if evaluate_eagle3_speedup(0, EAGLE3_GAMMA, EAGLE3_ALPHA_Q24, EAGLE3_COST_C_Q24)
        != Err(EagleDisaggError::InvalidBranchCount)
    {
        return Err("zero branches accepted");
    }
    if evaluate_eagle3_speedup(
        EAGLE3_BRANCHES_M,
        EAGLE3_GAMMA,
        EAGLE_Q24_ONE + 1,
        EAGLE3_COST_C_Q24,
    ) != Err(EagleDisaggError::InvalidFixedPointProbability)
    {
        return Err("alpha > 1 accepted");
    }

    let target_p: [u32; 4] = [
        10_000_000,
        3_000_000,
        2_000_000,
        EAGLE_Q24_ONE - 15_000_000,
    ];
    let bad_draft: [u32; 4] = [
        500_000,
        5_000_000,
        6_000_000,
        EAGLE_Q24_ONE - 11_500_000,
    ];
    let bad_drafts: [&[u32]; 4] = [&bad_draft, &bad_draft, &bad_draft, &bad_draft];

    let report =
        verify_m4_residual_conservation(&target_p, &bad_drafts).map_err(|_| "conservation")?;
    if report.max_token_lsb_error != 0
        || report.accepted_mass_sum + report.residual_sum != u64::from(EAGLE_Q24_ONE)
    {
        return Err("eagle3 residual conservation violated");
    }

    let unnorm: [u32; 4] = [1, 1, 1, 1];
    let unnorm_drafts: [&[u32]; 4] = [&unnorm, &bad_draft, &bad_draft, &bad_draft];
    if verify_m4_residual_conservation(&target_p, &unnorm_drafts)
        != Err(EagleDisaggError::DistributionNotNormalized)
    {
        return Err("unnormalized draft accepted");
    }
    let short_draft: [u32; 3] = [EAGLE_Q24_ONE, 0, 0];
    let short_drafts: [&[u32]; 4] = [&short_draft, &bad_draft, &bad_draft, &bad_draft];
    if verify_m4_residual_conservation(&target_p, &short_drafts)
        != Err(EagleDisaggError::InvalidDistributionLength)
    {
        return Err("mismatched vocab draft accepted");
    }
    if sample_m4_tree_step(&target_p, &bad_drafts, [4, 0, 0, 0], [0; 4], 0)
        != Err(EagleDisaggError::InvalidProposalIndex)
    {
        return Err("oob proposal accepted");
    }

    let rollback = sample_m4_tree_step(
        &target_p,
        &bad_drafts,
        [2, 2, 2, 2],
        [EAGLE_Q24_ONE - 1; 4],
        10,
    )
    .map_err(|_| "rollback step")?;
    if rollback.accepted_branch.is_some()
        || rollback.emitted_token != 0
        || rollback.residual_total_mass == 0
    {
        return Err("draft mismatch did not roll back to residual target token");
    }

    let good_draft: [u32; 4] = [
        10_000_000,
        3_000_000,
        2_000_000,
        EAGLE_Q24_ONE - 15_000_000,
    ];
    let good_drafts: [&[u32]; 4] = [&good_draft, &good_draft, &good_draft, &good_draft];
    let accepted = sample_m4_tree_step(&target_p, &good_drafts, [0, 1, 2, 3], [0; 4], 0)
        .map_err(|_| "accepted step")?;
    if accepted.accepted_branch != Some(0) || accepted.emitted_token != 0 {
        return Err("matching draft was not accepted");
    }

    let tele = SabCl19Telemetry {
        eagle3_branches_m: EAGLE3_BRANCHES_M as u32,
        eagle3_gamma: EAGLE3_GAMMA as u32,
        eagle3_alpha_q24: EAGLE3_ALPHA_Q24,
        eagle3_p_eff_q24: m4.p_eff_q24,
        eagle3_e_tree_q24: m4.e_tree_q24 as u32,
        eagle3_speedup_x100: m4.speedup_x100,
        residual_max_lsb_error: report.max_token_lsb_error,
        prefill_nodes_alive: 2,
        decode_nodes_alive: 2,
        active_prefill_sessions: 1,
        active_handoff_sessions: 0,
        active_decode_sessions: 1,
        total_kv_pages_transferred: 64,
        total_kv_pages_lost: 0,
        total_orphan_sessions: 0,
        handoff_reroutes: 1,
        last_handoff_frames: 8,
        max_wire_frame_bytes: 1_056,
        invariant_check_passed: 1,
        epoch_id: 41,
    };
    let mut cl19 = [0i32; SAB_CL19_I32_WORDS];
    tele.encode_to_cl19(&mut cl19).map_err(|_| "cl19 encode")?;
    if SabCl19Telemetry::decode_from_cl19(&cl19).map_err(|_| "cl19 decode")? != tele {
        return Err("cl19 roundtrip mismatch");
    }
    cl19[1] = 9;
    if SabCl19Telemetry::decode_from_cl19(&cl19) != Err(EagleDisaggError::TelemetryMagicMismatch) {
        return Err("cl19 bad version accepted");
    }
    Ok(())
}

pub fn fmea_p9_disagg_prefill_decode_kv_reroute() -> Result<(), &'static str> {
    let mut router = DisaggregatedMeshRouter::new();
    router.register_node(PoolNode {
        node_id: 1,
        role: PoolRole::PrefillFiber,
        alive: true,
        used_pages: 0,
        max_pages: 16,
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
        rtt_ms: 24,
    });
    router.register_node(PoolNode {
        node_id: 12,
        role: PoolRole::DecodeEdge,
        alive: true,
        used_pages: 0,
        max_pages: 8,
        bw_mbps: 50,
        rtt_ms: 30,
    });

    let p_id = router.start_prefill(501, 4).map_err(|_| "start 501")?;
    if p_id != 1 {
        return Err("unexpected prefill node");
    }
    for _ in 0..4 {
        router
            .record_prefill_page(501)
            .map_err(|_| "prefill page 501")?;
    }
    let d1 = router.begin_handoff(501).map_err(|_| "handoff 501")?;
    if d1 != 10 {
        return Err("unexpected primary decode node");
    }
    router.send_kv_chunk(501).map_err(|_| "send 1")?;
    router.ack_kv_chunk(501).map_err(|_| "ack 1")?;
    router.send_kv_chunk(501).map_err(|_| "send 2")?;
    router.ack_kv_chunk(501).map_err(|_| "ack 2")?;
    router.send_kv_chunk(501).map_err(|_| "send 3 timeout")?;

    router.mark_node_failed(10).map_err(|_| "fail 10")?;
    if router.send_kv_chunk(501) != Err(EagleDisaggError::InvalidSessionTransition) {
        return Err("sent chunk to failed decode node");
    }
    if router.commit_handoff(501) != Err(EagleDisaggError::InvalidSessionTransition) {
        return Err("committed handoff on failed decode node");
    }

    let d2 = router
        .reroute_failed_decode_handoff(501)
        .map_err(|_| "reroute 501")?;
    if d2 != 11 || router.total_reroutes != 1 || !router.check_all_pool_invariants() {
        return Err("reroute to backup decode node failed");
    }
    for _ in 0..4 {
        router.send_kv_chunk(501).map_err(|_| "resend chunk")?;
        router.ack_kv_chunk(501).map_err(|_| "reack chunk")?;
    }
    router.commit_handoff(501).map_err(|_| "commit 501")?;
    let s501 = router.session_state(501).ok_or("missing 501")?;
    if s501.phase != SessionPhase::Decoding || s501.decode_pages != 4 || s501.prefill_pages != 0 {
        return Err("501 post-commit state invalid");
    }
    router.finish_decode(501).map_err(|_| "finish 501")?;
    router.recycle_session(501).map_err(|_| "recycle 501")?;

    router.start_prefill(502, 2).map_err(|_| "start 502")?;
    router
        .record_prefill_page(502)
        .map_err(|_| "prefill page 502")?;
    router.mark_node_failed(1).map_err(|_| "fail prefill")?;
    router
        .abort_failed_session(502)
        .map_err(|_| "abort 502")?;
    if !router.check_all_pool_invariants() {
        return Err("abort violated pool invariants");
    }
    router.recover_node(1).map_err(|_| "recover prefill")?;

    router.start_prefill(503, 2).map_err(|_| "start 503")?;
    router.record_prefill_page(503).map_err(|_| "p503 1")?;
    router.record_prefill_page(503).map_err(|_| "p503 2")?;
    let d3 = router.begin_handoff(503).map_err(|_| "handoff 503")?;
    router.mark_node_failed(d3).map_err(|_| "fail d3")?;
    router.mark_node_failed(12).map_err(|_| "fail 12")?;
    if router.reroute_failed_decode_handoff(503) != Err(EagleDisaggError::NodeUnavailable) {
        return Err("reroute succeeded with all decode nodes dead");
    }
    router.recover_node(12).map_err(|_| "recover 12")?;
    let d4 = router
        .reroute_failed_decode_handoff(503)
        .map_err(|_| "reroute to recovered 12")?;
    if d4 != 12 {
        return Err("did not select recovered node 12");
    }
    for _ in 0..2 {
        router.send_kv_chunk(503).map_err(|_| "s503")?;
        router.ack_kv_chunk(503).map_err(|_| "a503")?;
    }
    router.commit_handoff(503).map_err(|_| "commit 503")?;
    router.finish_decode(503).map_err(|_| "finish 503")?;
    if !router.check_all_pool_invariants() {
        return Err("final disagg invariants failed");
    }
    Ok(())
}

pub fn fmea_p9_mpc_fss_dpf_dcf_share_corruption() -> Result<(), &'static str> {
    let seed0 = [0x0123_4567, 0x89AB_CDEF, 0x1122_3344, 0x5566_7788];
    let seed1 = [0xFEDC_BA98, 0x7654_3210, 0x99AA_BBCC, 0xDDEE_FF00];
    let mac_key = Fp61Ext2::new(0x0A1B_2C3D_4E5F_6071, 0x1928_3746_5564_7382);
    let beta = 0x0555_1234_5678_9ABC % FSS_P61;

    if dcf_gen(DCF_DOMAIN_SIZE, beta, seed0, seed1) != Err(MpcFssError::DomainOutOfRange) {
        return Err("dcf oob alpha accepted");
    }
    if dcf_gen(12, FSS_P61, seed0, seed1) != Err(MpcFssError::NonCanonicalFieldElement) {
        return Err("dcf non-canonical beta accepted");
    }

    let alpha = 4_097u16;
    let (k0, k1) =
        dcf_gen_authenticated(alpha, beta, mac_key, seed0, seed1).map_err(|_| "dcf gen")?;
    if dcf_eval(&k0.val_key, DCF_DOMAIN_SIZE) != Err(MpcFssError::DomainOutOfRange) {
        return Err("dcf oob eval accepted");
    }
    let (v0, m0) = dcf_eval_authenticated(&k0, 1_024).map_err(|_| "eval k0")?;
    let (v1, m1) = dcf_eval_authenticated(&k1, 1_024).map_err(|_| "eval k1")?;
    if fss_fp61_add(v0, v1) != beta || m0.add(m1) != mac_key.scale_fp(beta) {
        return Err("honest dcf reconstruction failed");
    }

    let mut bad_cw = k1;
    bad_cw.val_key.cws[0].v_cw = fss_fp61_add(bad_cw.val_key.cws[0].v_cw, 1);
    let (bv1, bm1) = dcf_eval_authenticated(&bad_cw, 1_024).map_err(|_| "eval bad cw")?;
    let bad_val = fss_fp61_add(v0, bv1);
    if m0.add(bm1) == mac_key.scale_fp(bad_val) {
        return Err("corrupted dcf cw bypassed spdz mac");
    }

    let mut bad_mac_cw = k1;
    bad_mac_cw.mac_c0_key.cws[0].v_cw = fss_fp61_add(bad_mac_cw.mac_c0_key.cws[0].v_cw, 7);
    let (mv1, mm1) = dcf_eval_authenticated(&bad_mac_cw, 1_024).map_err(|_| "eval bad mac cw")?;
    let mval = fss_fp61_add(v0, mv1);
    if m0.add(mm1) == mac_key.scale_fp(mval) {
        return Err("corrupted dcf mac share bypassed spdz check");
    }

    let mut bad_party = k0;
    bad_party.val_key.party = 2;
    if dcf_eval_authenticated(&bad_party, 1_024) != Err(MpcFssError::InvalidPartyId) {
        return Err("invalid party id accepted");
    }

    let preset = SplineSpec::silu_preset();
    let (sk0, sk1) =
        generate_spline_1rtt_keys(&preset, 1_234, mac_key, seed0, seed1).map_err(|_| "spline")?;
    let x = 8_192u16;
    let x0 = x / 2;
    let x1 = x - x0;
    let xhat0 = (x0 + sk0.r_mask_share) & (DCF_DOMAIN_SIZE - 1);
    let xhat1 = (x1 + sk1.r_mask_share) & (DCF_DOMAIN_SIZE - 1);
    let pub_x = (xhat0 + xhat1) & (DCF_DOMAIN_SIZE - 1);
    let sh0 = eval_spline_1rtt_local(&sk0, pub_x).map_err(|_| "spline eval 0")?;
    let sh1 = eval_spline_1rtt_local(&sk1, pub_x).map_err(|_| "spline eval 1")?;
    let opened = verify_and_open_spdz(sh0, sh1, mac_key).map_err(|_| "spdz open")?;
    if opened != preset.eval_clear(x).map_err(|_| "spline clear")? {
        return Err("spline eval mismatch");
    }

    let mut forged_val = sh1;
    forged_val.value_share = fss_fp61_add(forged_val.value_share, 1);
    if verify_and_open_spdz(sh0, forged_val, mac_key)
        != Err(MpcFssError::SpdzMacVerificationFailed)
    {
        return Err("forged spline value share accepted");
    }
    let mut forged_mac = sh1;
    forged_mac.mac_share.c1 = fss_fp61_add(forged_mac.mac_share.c1, 1);
    if verify_and_open_spdz(sh0, forged_mac, mac_key)
        != Err(MpcFssError::SpdzMacVerificationFailed)
    {
        return Err("forged spline mac share accepted");
    }

    let tele = SabCl20Telemetry {
        dcf_depth: 14,
        dcf_domain_size: u32::from(DCF_DOMAIN_SIZE),
        online_rtt_count: 1,
        rtt_reduction_factor: 16,
        silu_evals: 64,
        rsqrt_evals: 32,
        exp_evals: 64,
        topk_evals: 16,
        spdz_mac_checks_passed: 176,
        spdz_mac_failures: 2,
        silent_ot_base_count: 128,
        silent_ot_expanded_count: 4_096,
        dealerless_audit_passed: 1,
        dealer_trusted_flag: 0,
        last_wire_frame_bytes: 208,
        audit_digest_w0: 0xAA11_BB22,
        audit_digest_w1: 0xCC33_DD44,
        audit_digest_w2: 0xEE55_FF66,
        audit_digest_w3: 0x7788_9900,
        epoch_id: 42,
    };
    let mut cl20 = [0i32; SAB_CL20_I32_WORDS];
    tele.encode_to_cl20(&mut cl20).map_err(|_| "cl20 encode")?;
    if SabCl20Telemetry::decode_from_cl20(&cl20).map_err(|_| "cl20 decode")? != tele {
        return Err("cl20 roundtrip mismatch");
    }
    cl20[22] ^= 0x55;
    if SabCl20Telemetry::decode_from_cl20(&cl20) != Err(MpcFssError::TelemetryChecksumMismatch) {
        return Err("cl20 corrupted checksum accepted");
    }
    Ok(())
}

pub fn fmea_p9_pq_sig_and_loopix_replay_drop() -> Result<(), &'static str> {
    if !verify_mldsa65_ntt_parameters() {
        return Err("mldsa65 ntt params invalid");
    }
    let mut quorum = ConsensusVoteQuorum::try_new(43, 4).map_err(|_| "quorum")?;
    let mldsa_sig = vec![0x3Cu8; MLDSA65_SIG_BYTES];
    let bad_mldsa_sig = vec![0x3Cu8; MLDSA65_SIG_BYTES - 1];
    if quorum.record_verified_vote(1, ConsensusSignatureSuite::MlDsa65FastDag, &bad_mldsa_sig)
        != Err(PqSigMixnetError::InvalidSignatureLength)
    {
        return Err("truncated mldsa signature accepted");
    }
    let bad_slh_sig = vec![0x11u8; SLHDSA128S_SIG_BYTES + 1];
    if quorum.record_verified_vote(1, ConsensusSignatureSuite::SlhDsa128sAnchor, &bad_slh_sig)
        != Err(PqSigMixnetError::InvalidSignatureLength)
    {
        return Err("oversized slh signature accepted");
    }
    if quorum
        .record_verified_vote(1, ConsensusSignatureSuite::MlDsa65FastDag, &mldsa_sig)
        .map_err(|_| "vote 1")?
    {
        return Err("premature quorum on vote 1");
    }
    if quorum
        .record_verified_vote(2, ConsensusSignatureSuite::MlDsa65FastDag, &mldsa_sig)
        .map_err(|_| "vote 2")?
    {
        return Err("premature quorum on vote 2");
    }
    if !quorum
        .record_verified_vote(3, ConsensusSignatureSuite::MlDsa65FastDag, &mldsa_sig)
        .map_err(|_| "vote 3")?
    {
        return Err("quorum not reached on vote 3");
    }
    if quorum.record_verified_vote(3, ConsensusSignatureSuite::MlDsa65FastDag, &mldsa_sig)
        != Err(PqSigMixnetError::DuplicateValidatorVote)
    {
        return Err("replayed validator vote accepted");
    }

    let slh_sig: Vec<u8> = (0..SLHDSA128S_SIG_BYTES).map(|i| (i & 0xFF) as u8).collect();
    let frags = fragment_pq_signature_to_wire(
        0xD5A0_0043,
        10,
        7,
        ConsensusSignatureSuite::SlhDsa128sAnchor,
        &slh_sig,
    )
    .map_err(|_| "frag")?;
    for f in &frags {
        if f.len() > WIRE_MAX_FRAME_BYTES || f.len() >= IPV6_MIN_MTU_BYTES {
            return Err("pq sig fragment exceeded mtu");
        }
    }
    let rebuilt = reassemble_pq_signature_from_wire(
        &frags,
        0xD5A0_0043,
        7,
        ConsensusSignatureSuite::SlhDsa128sAnchor,
    )
    .map_err(|_| "reassemble")?;
    if rebuilt != slh_sig {
        return Err("slh signature reassembly mismatch");
    }

    let mut bad_crc = frags.clone();
    bad_crc[0][24] ^= 0xFF;
    if reassemble_pq_signature_from_wire(
        &bad_crc,
        0xD5A0_0043,
        7,
        ConsensusSignatureSuite::SlhDsa128sAnchor,
    ) != Err(PqSigMixnetError::InvalidWireHeader)
    {
        return Err("tampered frag crc accepted");
    }
    let mut reordered = frags.clone();
    reordered.swap(0, 1);
    if reassemble_pq_signature_from_wire(
        &reordered,
        0xD5A0_0043,
        7,
        ConsensusSignatureSuite::SlhDsa128sAnchor,
    ) != Err(PqSigMixnetError::FragmentSequenceMismatch)
    {
        return Err("reordered frag accepted");
    }
    if reassemble_pq_signature_from_wire(
        &frags,
        0xD5A0_9999,
        7,
        ConsensusSignatureSuite::SlhDsa128sAnchor,
    ) != Err(PqSigMixnetError::InvalidWireHeader)
    {
        return Err("cross-session frag accepted");
    }

    let rates = LoopixMixRatesQ24 {
        lambda_payload_q24: LOOPIX_Q24_ONE / 2,
        lambda_drop_q24: LOOPIX_Q24_ONE / 4,
        lambda_loop_q24: LOOPIX_Q24_ONE / 4,
        mu_mix_q24: LOOPIX_Q24_ONE * 20,
    };
    rates.validate().map_err(|_| "rates")?;
    if sample_exponential_delay_ms(0, rates.mu_mix_q24, 1, 500)
        != Err(PqSigMixnetError::InvalidUniformSample)
    {
        return Err("zero uniform delay sample accepted");
    }
    if sample_exponential_delay_ms(LOOPIX_Q24_ONE / 2, 0, 1, 500)
        != Err(PqSigMixnetError::InvalidPoissonRate)
    {
        return Err("zero poisson rate accepted");
    }

    let real = encode_loopix_wire_frame(
        0x43_0001,
        101,
        LoopixCellMeta {
            kind: LoopixPacketKind::RealPayload,
            hop_remaining: 3,
            delay_ms: 40,
            loop_probe_id: 0,
            body_len: 10,
        },
        b"consensus!",
        0xAAAA,
    )
    .map_err(|_| "real frame")?;
    let drop_c = encode_loopix_wire_frame(
        0x43_0001,
        102,
        LoopixCellMeta {
            kind: LoopixPacketKind::DropCover,
            hop_remaining: 1,
            delay_ms: 10,
            loop_probe_id: 0,
            body_len: 0,
        },
        &[],
        0xBBBB,
    )
    .map_err(|_| "drop frame")?;
    let loop_c = encode_loopix_wire_frame(
        0x43_0001,
        103,
        LoopixCellMeta {
            kind: LoopixPacketKind::LoopCover,
            hop_remaining: 3,
            delay_ms: 20,
            loop_probe_id: 777,
            body_len: 4,
        },
        b"loop",
        0xCCCC,
    )
    .map_err(|_| "loop frame")?;
    if real.len() != LOOPIX_FIXED_FRAME_BYTES
        || drop_c.len() != LOOPIX_FIXED_FRAME_BYTES
        || loop_c.len() != LOOPIX_FIXED_FRAME_BYTES
    {
        return Err("loopix frame length leaked packet kind");
    }

    let mut mix = LoopixMixNode::with_capacity(3);
    let mut seen_seqs: BTreeSet<(u64, u64)> = BTreeSet::new();
    let mut dropped_replays = 0u32;

    for frame in [real.clone(), real.clone(), drop_c, loop_c] {
        let (sid, seq, _meta, _body) = decode_loopix_wire_frame(&frame).map_err(|_| "decode")?;
        if !seen_seqs.insert((sid, seq)) {
            dropped_replays += 1;
            continue;
        }
        mix.ingress_cell(1_000, frame).map_err(|_| "ingress")?;
    }
    if dropped_replays != 1 {
        return Err("loopix replay packet was not dropped");
    }

    let mut tampered = real;
    tampered[26] ^= 1;
    let extra = encode_loopix_wire_frame(
        0x43_0001,
        104,
        LoopixCellMeta {
            kind: LoopixPacketKind::DropCover,
            hop_remaining: 1,
            delay_ms: 10,
            loop_probe_id: 0,
            body_len: 0,
        },
        &[],
        0xDDDD,
    )
    .map_err(|_| "extra frame")?;
    if mix.ingress_cell(1_000, extra) != Err(PqSigMixnetError::MixBufferFull) {
        return Err("mix buffer overflow accepted");
    }
    let released = mix.release_ready(1_100);
    if mix.dropped_cover_count != 1 || released.len() != 2 {
        return Err("loopix mix release mismatch");
    }
    if mix.ingress_cell(1_100, tampered) != Err(PqSigMixnetError::InvalidWireHeader) {
        return Err("tampered loopix frame accepted");
    }
    if !detect_trickle_attack(20, 8, 80) || detect_trickle_attack(20, 19, 80) {
        return Err("trickle attack detector misclassified");
    }

    let tele = SabCl21Telemetry {
        mldsa65_verified_count: 3,
        slhdsa128s_verified_count: 1,
        dual_pq_quorum_commits: 1,
        sig_verify_failures: 2,
        loopix_real_emitted: 1,
        loopix_drop_chaff_emitted: 1,
        loopix_loop_chaff_emitted: 1,
        loopix_loops_returned: 1,
        loopix_mix_queue_depth: 0,
        loopix_mean_delay_ms: 23,
        loopix_lambda_total_q24: rates.aggregate_lambda_q24() as u32,
        loopix_mu_mix_q24: rates.mu_mix_q24,
        loopix_trickle_alarm: 1,
        fixed_wire_frame_bytes: LOOPIX_FIXED_FRAME_BYTES as u32,
        mldsa_q_modulus: MLDSA65_Q as u32,
        mldsa_zeta_root: MLDSA65_ZETA as u32,
        slhdsa_sig_bytes: SLHDSA128S_SIG_BYTES as u32,
        active_validators: 4,
        quorum_threshold: 3,
        epoch_id: 43,
    };
    let mut cl21 = [0i32; SAB_CL21_I32_WORDS];
    tele.encode_to_cl21(&mut cl21).map_err(|_| "cl21 encode")?;
    if SabCl21Telemetry::decode_from_cl21(&cl21).map_err(|_| "cl21 decode")? != tele {
        return Err("cl21 roundtrip mismatch");
    }
    Ok(())
}

pub fn fmea_p9_zk_rln_double_signal_slashing() -> Result<(), &'static str> {
    let local_pk = vec![0x11u8; MLDSA65_PK_BYTES];
    let local_id = NodeId256::from_mldsa65_pk(&local_pk).map_err(|_| "local id")?;
    if NodeId256::from_mldsa65_pk(&[0u8; 32]) != Err(RlnDhtError::InvalidPublicKeyLength) {
        return Err("short mldsa pk accepted");
    }
    let mut dht = PqKademliaTable::new(local_id);
    let mut verifier = RlnEpochVerifier::new();

    let honest_a0 = 0x0A1B_2C3D_4E5F_6071 % RLN_P61;
    let spammer_a0 = 0x1928_3746_5564_7382 % RLN_P61;
    let honest_com = rln_identity_commitment(honest_a0).map_err(|_| "honest com")?;
    let spammer_com = rln_identity_commitment(spammer_a0).map_err(|_| "spammer com")?;

    if dht.insert_or_touch(KadPeerEntry {
        node_id: local_id,
        rln_identity_commitment: honest_com,
        last_seen_epoch: 1,
        endpoint_hash: 0,
    }) != Err(RlnDhtError::SelfPeerNotAllowed)
    {
        return Err("self peer accepted");
    }

    let mut h_bytes = local_id.0;
    h_bytes[0] ^= 0x80;
    let mut s_bytes = local_id.0;
    s_bytes[0] ^= 0x40;
    dht.insert_or_touch(KadPeerEntry {
        node_id: NodeId256(h_bytes),
        rln_identity_commitment: honest_com,
        last_seen_epoch: 1,
        endpoint_hash: 1,
    })
    .map_err(|_| "insert honest")?;
    dht.insert_or_touch(KadPeerEntry {
        node_id: NodeId256(s_bytes),
        rln_identity_commitment: spammer_com,
        last_seen_epoch: 1,
        endpoint_hash: 2,
    })
    .map_err(|_| "insert spammer")?;

    let h1 = generate_rln_signal(honest_a0, 1, b"honest-ep1").map_err(|_| "h1")?;
    let h2 = generate_rln_signal(honest_a0, 2, b"honest-ep2").map_err(|_| "h2")?;
    if verifier.submit_signal(h1, &mut dht).map_err(|_| "sub h1")?
        != RlnVerifyOutcome::AcceptedAnonymous
    {
        return Err("honest signal rejected");
    }
    if verifier.submit_signal(h1, &mut dht).map_err(|_| "replay h1")?
        != RlnVerifyOutcome::DuplicateReplayIgnored
    {
        return Err("exact replay falsely slashed honest peer");
    }
    if verifier.submit_signal(h2, &mut dht).map_err(|_| "sub h2")?
        != RlnVerifyOutcome::AcceptedAnonymous
    {
        return Err("honest next epoch rejected");
    }

    let sp1 = generate_rln_signal(spammer_a0, 1, b"sybil-alpha").map_err(|_| "sp1")?;
    let sp2 = generate_rln_signal(spammer_a0, 1, b"sybil-beta").map_err(|_| "sp2")?;
    if recover_secret_from_double_signal(sp1, sp1) != Err(RlnDhtError::IdenticalSignalNotSlashable)
    {
        return Err("identical signal slashed");
    }
    if recover_secret_from_double_signal(h1, h2) != Err(RlnDhtError::EpochMismatch) {
        return Err("cross-epoch slash succeeded");
    }
    let mut bad_x = sp2;
    bad_x.x_signal = RLN_P61;
    if recover_secret_from_double_signal(sp1, bad_x) != Err(RlnDhtError::NonCanonicalFieldElement) {
        return Err("non-canonical rln x accepted");
    }

    verifier.submit_signal(sp1, &mut dht).map_err(|_| "sub sp1")?;
    let outcome = verifier.submit_signal(sp2, &mut dht).map_err(|_| "sub sp2")?;
    match outcome {
        RlnVerifyOutcome::SlashedSpammer(receipt) => {
            if receipt.recovered_a0 != spammer_a0 || receipt.verified_commitment != spammer_com {
                return Err("recovered rln secret mismatch");
            }
        }
        RlnVerifyOutcome::AcceptedAnonymous | RlnVerifyOutcome::DuplicateReplayIgnored => {
            return Err("sybil double-signal escaped slashing");
        }
    }
    if !dht.is_slashed(spammer_com) || dht.total_peers() != 1 || !dht.verify_bucket_invariants() {
        return Err("dht quarantine failed after slashing");
    }
    let mut rejoin_bytes = local_id.0;
    rejoin_bytes[0] ^= 0x20;
    if dht.insert_or_touch(KadPeerEntry {
        node_id: NodeId256(rejoin_bytes),
        rln_identity_commitment: spammer_com,
        last_seen_epoch: 2,
        endpoint_hash: 9,
    }) != Err(RlnDhtError::PeerSlashed)
    {
        return Err("slashed sybil rejoined dht");
    }

    let oversized = vec![0u8; DHT_RLN_MAX_BODY_BYTES + 1];
    let env = DhtRlnWireEnvelope {
        msg_type: DhtRlnMsgType::SybilSlashProof,
        target_id: NodeId256(s_bytes),
        signal: sp2,
        body_len: oversized.len() as u16,
    };
    if encode_dht_rln_wire_frame(1, 1, env, &oversized) != Err(RlnDhtError::PayloadExceedsMtu) {
        return Err("oversized rln frame accepted");
    }

    let tele = SabCl22Telemetry {
        kad_k_bucket_size: KAD_K as u32,
        kad_alpha_parallel: KAD_ALPHA as u32,
        kad_active_peers: dht.total_peers() as u32,
        kad_non_empty_buckets: dht.non_empty_buckets() as u32,
        kad_lookup_hops_last: 2,
        kad_spof_rendezvous_bypassed: 1,
        rln_current_epoch: 2,
        rln_signals_accepted: 3,
        rln_replays_ignored: 1,
        rln_sybils_slashed: 1,
        rln_secrets_recovered: 1,
        rln_pruned_bucket_entries: 1,
        rln_banlist_size: 1,
        last_wire_frame_bytes: 128,
        wire_kind: 10,
        wire_subkind: 6,
        invariant_check_passed: 1,
        mldsa_id_bound_flag: 1,
        active_slashed_flag: 1,
        epoch_id: 44,
    };
    let mut cl22 = [0i32; SAB_CL22_I32_WORDS];
    tele.encode_to_cl22(&mut cl22).map_err(|_| "cl22 encode")?;
    if SabCl22Telemetry::decode_from_cl22(&cl22).map_err(|_| "cl22 decode")? != tele {
        return Err("cl22 roundtrip mismatch");
    }
    cl22[22] ^= 1;
    if SabCl22Telemetry::decode_from_cl22(&cl22) != Err(RlnDhtError::TelemetryChecksumMismatch) {
        return Err("cl22 corrupted checksum accepted");
    }
    Ok(())
}
