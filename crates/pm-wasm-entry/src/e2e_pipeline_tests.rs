use pm_abi::sab_ext_cl5_cl8::FEAT_ALL_EXT_CL5_CL8;
use pm_abi::sab_ext_cl9_cl12::{
    CL9_IDX_EXT_MAGIC, CL9_IDX_EXT_VERSION, SAB_CL13_WORD_BASE, SAB_EXT_CL9_MAGIC,
    SAB_EXT_CL9_VERSION,
};
use pm_abi::sab_ext_cl17_cl24::{
    CACHE_LINE_WORDS, CL17_24_CHECKSUM_WORD_IDX, SAB_CL17_CL24_VERSION, SabCl17To24Line,
    SabExt17Error, cl17_24_expected_magic, cl17_24_word_offset, read_cl17_24_line,
    verify_cl17_cl24_geometry, write_cl17_24_line,
};
use pm_abi::{PacketKind, QosClass, SAB_ABI_VERSION, SAB_TOTAL_BYTES, WireHeader256};
use pm_eagle_disagg::disaggregated_pool_router::{DisaggregatedMeshRouter, PoolNode, PoolRole};
use pm_eagle_disagg::eagle3_tree_verifier::{
    EAGLE3_ALPHA_Q24, EAGLE3_BRANCHES_M, EAGLE3_COST_C_Q24, EAGLE3_GAMMA,
    EAGLE3_TARGET_SPEEDUP_X100, evaluate_eagle3_speedup,
};
use pm_lattice_pcd::ajtai_ring_commit::{
    AjtaiMatrix, AjtaiWitness, RingPoly, commit, decompose_coeff_base_b, linf_norm_centered,
    recompose_coeff_base_b,
};
use pm_lattice_pcd::{AJTAI_COLS, RING_N, RING_Q};
use pm_lora_pir_rag::lora_mpc_adapter::{
    LoraAdapterState, LoraMpcConfig, byzantine_clip_l2_q824, compute_l2_norm_sq_q824,
};
use pm_lora_pir_rag::opfs_dpf_pir_rag::{
    OpfsRagShard, combine_pir_responses, ct_eq_32 as pir_ct_eq_32, eval_opfs_pir_shard_bank,
    generate_dpf_pir_query,
};
use pm_lora_pir_rag::{LORA_RANK, LoraPirError, PIR_VECTOR_DIM, Q824_ONE};
use pm_mla_latent::mla_q2_compressor::{pack_q2_quad, unpack_q2_quad, verify_28_44x_exact_ratio};
use pm_mla_latent::sub1bit_e8p_codec::{
    decode_e8p_code, is_e8_even_sum, pack_e8p_u32, unpack_e8p_u32,
};
use pm_mpc_fss::MpcFssError;
use pm_mpc_fss::dcf_comparison_tree::{
    DCF_DOMAIN_SIZE, Fp61Ext2 as FssExt2, P61 as FSS_P61, ct_mask_u64, ct_select_seed4,
    ct_select_u8, ct_select_u32, ct_select_u64, dcf_eval, dcf_eval_authenticated, dcf_gen,
    dcf_gen_authenticated, fp61_add as fss_add, fp61_mul as fss_mul, fp61_neg as fss_neg,
    fp61_signed as fss_signed, fp61_sub as fss_sub,
};
use pm_mpc_fss::dealerless_silent_ot::{
    compute_kos_audit_digest, expand_dealerless_silent_ot, generate_base_cot_pair,
};
use pm_mpc_fss::nonlinear_spline_1rtt::{
    SplineSpec, eval_spline_1rtt_local, generate_spline_1rtt_keys, verify_and_open_spdz,
};
use pm_mpc_pcg::ggm_punctured_prf::{
    GgmPuncturedKey, eval_full_ggm_leaf, expand_full_ggm_block,
};
use pm_mpc_pcg::spdz_nparty_mac::{
    MacCheckOutcome, MacCommitment, MacOpening, SpdzPartyState, compute_mac_commitment,
    ct_eq_32 as pcg_ct_eq_32,
};
use pm_mpc_pcg::{Fp61 as PcgFp61, Fp61Ext2 as PcgExt2, PCG_BLOCK_SIZE};
use pm_mpc_rss::correlated_prg::{Blake3Prg, commit_coinflip_seed, commit_mac_discrepancy};
use pm_mpc_rss::field_fp61_ext2::{Fp61 as RssFp61, Fp61Ext2 as RssExt2};
use pm_mpc_rss::spdz_mac_check::{
    CoinFlipCommitMsg, CoinFlipOpenMsg, MacCheckCommitMsg, MacCheckOpenMsg,
    ct_eq_32 as rss_ct_eq_32, verify_coinflip_and_derive_seed, verify_spdz_mac_check,
};
use pm_mpc_rss::{MpcRssError, P61 as RSS_P61, PartyId};
use pm_numerics::encode_i64_residues;
use pm_opfs_dag::blake3_hash_leaf_chunk;
use pm_pq_onion::hybrid_kem_ratchet::{ForwardSecureRatchet, HybridKemInitFrame};
use pm_pq_onion::multipath_joint_fec::{
    FEC_K, FEC_N, decode_joint_fec_k64_n128, encode_joint_fec_k64_n128,
};
use pm_pq_onion::sphinx_3hop_onion::{
    SPHINX_MAX_BODY_BYTES, SphinxHopSecret, SphinxPacket, peel_sphinx_hop, wrap_sphinx_3hop,
};
use pm_pq_onion::{MAX_WIRE_PAYLOAD, MLKEM768_CT_BYTES, PqOnionError, ct_eq_bytes as onion_ct_eq};
use pm_pq_sig_mixnet::PqSigMixnetError;
use pm_pq_sig_mixnet::loopix_poisson_mix::{
    LOOPIX_FIXED_FRAME_BYTES, LoopixCellMeta, LoopixPacketKind, Q24_ONE, decode_loopix_wire_frame,
    encode_loopix_wire_frame,
};
use pm_pq_sig_mixnet::pq_consensus_sig::{
    ConsensusSignatureSuite, MLDSA65_Q, SLHDSA128S_SIG_BYTES, ct_eq_bytes as pq_sig_ct_eq,
    fragment_pq_signature_to_wire, reassemble_pq_signature_from_wire,
};
use pm_profiler::GOLDEN_OUTPUT_WORDS;
use pm_recursive_ivc::{IVC_MAGIC, IVC_PROOF_SERIALIZED_BYTES, IVC_VERSION};
use pm_rln_dht::pq_kademlia_table::{KadPeerEntry, NodeId256, PqKademliaTable};
use pm_rln_dht::zk_rln_nullifier::{
    P61 as RLN_P61, RlnEpochVerifier, RlnVerifyOutcome, fp61_add as rln_add, fp61_mul as rln_mul,
    fp61_neg as rln_neg, generate_rln_signal, recover_secret_from_double_signal,
    rln_identity_commitment,
};
use pm_rln_dht::RlnDhtError;
use pm_scheduler::tit_for_tat_accounting::{TitForTatConfig, TitForTatError, TitForTatLedger};
use pm_ternary_kv::megakernel_specializer::{plan_megakernel_tiling, xor_swizzle_col};
use pm_ternary_kv::ternary_5trit_codec::Trit;
use pm_webgpu_prover::fp61_u32_limbs::{Fp61Ext2Limb32, Fp61Limb32};
use pm_webgpu_prover::gpu_ntt_sumcheck_plan::{
    ntt_fp61_ext2_inplace, sumcheck_deg4_fold_table, sumcheck_deg4_lagrange_eval,
    sumcheck_deg4_round_eval,
};

use crate::inference_and_pcd_exports::{
    pm_fec_gf256_inv_and_cl13_magic, pm_mpc_ggm_path_bit, pm_mpc_pcg_params_check,
    pm_pcd_whir_next_coset, pm_sched_ring_overlap_check, pm_sched_tree_specdec_speedup_x100,
    pm_ternary_encode_5trits, pm_ternary_lut4_dot_4, pm_ternary_paged_kv_block_count,
};
use crate::mpc_and_routing_exports::{
    pm_indirect_queue_validate_task, pm_ivc_proof_size_budget_check, pm_moe_sinkhorn_cap_feasible,
    pm_moe_vivaldi_rtt_guarded_q824, pm_mpc_beaver_comm_savings, pm_mpc_rss_scalar_mul_check,
    pm_opfs_post_sample_16_of_70, pm_sab_cl9_cl12_validate_header,
};
use crate::protocol_and_accounting_exports::{
    pm_disagg_kv_handoff_validate, pm_e8p_code_verify, pm_eagle3_speedup_check,
    pm_latticefold_ajtai_digest, pm_loopix_delay_verify, pm_lora_byzantine_clip_check,
    pm_megakernel_tile_plan, pm_mla_q2_pack_verify, pm_mpc_fss_dcf_eval,
    pm_mpc_fss_dpf_point_eval, pm_pq_sig_envelope_verify, pm_prover_fp61_ext2_limb_step,
    pm_prover_sumcheck_round_eval, pm_rln_nullifier_check, pm_sab_cl17_cl24_probe,
    pm_tit_for_tat_credit_step,
};
use crate::worker_codec_crypto_entry::{
    pm_crypto_blake3_leaf_280kib, pm_crypto_garner_project_m61, pm_crypto_garner_reconstruct_i64,
    pm_crypto_record_audit_defcon, pm_crypto_verify_rlnc_hm_mac,
};
use crate::worker_compute_entry::{
    pm_compute_eval_vram_watermark, pm_compute_init, pm_compute_select_gemm_kernel,
    pm_compute_step_thermal, pm_compute_verify_golden_64vec,
};
use crate::worker_network_entry::{
    pm_net_dcsctp_can_send, pm_net_decode_wire_header, pm_net_rls_observe_owd,
    pm_net_weibull_probe_secs,
};
use crate::worker_render_entry::{
    pm_render_acquire_plane, pm_render_histogram_begin_frame, pm_render_histogram_resolve_map,
    pm_render_pack_oct_lat_lon, pm_render_step_frame_pid,
};
use crate::zk_and_transport_exports::{
    pm_dag_quorum_threshold, pm_jit_select_tile_k, pm_net_olia_select_path,
    pm_num_rns4_reconstruct_i64, pm_num_rns4_select_tier, pm_opfs_lrc_repair_reads,
    pm_sab_ext_init, pm_sab_ext_validate, pm_zk_bisection16_max_rounds, pm_zk_verify_sumcheck_wire,
};
use crate::{pm_abi_version, pm_sab_get_plane_state, pm_sab_init, pm_sab_total_bytes, pm_sab_validate};

fn ensure(cond: bool, msg: &'static str) -> Result<(), &'static str> {
    if cond { Ok(()) } else { Err(msg) }
}

struct AlignedSab {
    storage: Vec<u8>,
    offset: usize,
}

impl AlignedSab {
    fn new() -> Self {
        let storage = vec![0u8; SAB_TOTAL_BYTES + 4_096];
        let base_addr = storage.as_ptr().addr();
        let offset = (4_096 - (base_addr & 4_095)) & 4_095;
        Self { storage, offset }
    }

    fn as_ptr(&self) -> *const u8 {
        unsafe { self.storage.as_ptr().add(self.offset) }
    }

    fn as_mut_ptr(&mut self) -> *mut u8 {
        unsafe { self.storage.as_mut_ptr().add(self.offset) }
    }

    fn as_mut_slice(&mut self) -> &mut [u8] {
        let off = self.offset;
        &mut self.storage[off..off + SAB_TOTAL_BYTES]
    }

    fn write_word_i32(&mut self, word_idx: usize, value: i32) {
        let byte_off = word_idx * 4;
        self.as_mut_slice()[byte_off..byte_off + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn write_cl_line(&mut self, cl_id: u32, line: &SabCl17To24Line) -> Result<(), &'static str> {
        let base = cl17_24_word_offset(cl_id).map_err(|_| "cl word offset")?;
        for w in 0..CACHE_LINE_WORDS {
            self.write_word_i32(base + w, line.words[w]);
        }
        Ok(())
    }
}

fn synth_limb_elem(seed: u64) -> Fp61Ext2Limb32 {
    let x0 = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x1357_2468_ACE0_FDB9;
    let x1 = seed.wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ 0x2468_1357_9BDF_ECA0;
    Fp61Ext2Limb32 {
        c0: Fp61Limb32::from_u64_mod(x0),
        c1: Fp61Limb32::from_u64_mod(x1),
    }
}

fn sample_ajtai_witness(tag: u16) -> Result<AjtaiWitness, &'static str> {
    let mut polys = Vec::with_capacity(AJTAI_COLS);
    for c in 0..AJTAI_COLS {
        let mut coeffs = [0u16; RING_N];
        for (i, slot) in coeffs.iter_mut().enumerate() {
            *slot = (((c as u32) * 31 + (i as u32) * 17 + u32::from(tag) * 7) % RING_Q) as u16;
        }
        polys.push(RingPoly::from_coeffs(coeffs).map_err(|_| "ring poly")?);
    }
    AjtaiWitness::new(polys).map_err(|_| "ajtai witness")
}

#[test]
fn e2e_full_pipeline_rln_to_sab_cl17_cl24_roundtrip() -> Result<(), &'static str> {
    let mut dht = PqKademliaTable::new(NodeId256([0x10u8; 32]));
    let mut verifier = RlnEpochVerifier::new();
    let honest_a0 = 0x0A1B_2C3D_4E5F_6071u64 % RLN_P61;
    let spam_a0 = 0x1928_3746_5564_7382u64 % RLN_P61;
    let honest_com = rln_identity_commitment(honest_a0).map_err(|_| "honest com")?;
    let spam_com = rln_identity_commitment(spam_a0).map_err(|_| "spam com")?;
    dht.insert_or_touch(KadPeerEntry {
        node_id: NodeId256([0x21u8; 32]),
        rln_identity_commitment: honest_com,
        last_seen_epoch: 10,
        endpoint_hash: 101,
    })
    .map_err(|_| "insert honest")?;
    dht.insert_or_touch(KadPeerEntry {
        node_id: NodeId256([0x31u8; 32]),
        rln_identity_commitment: spam_com,
        last_seen_epoch: 10,
        endpoint_hash: 202,
    })
    .map_err(|_| "insert spam")?;
    let h_sig = generate_rln_signal(honest_a0, 10, b"mesh-admit-v1").map_err(|_| "h sig")?;
    ensure(
        verifier.submit_signal(h_sig, &mut dht).map_err(|_| "h submit")?
            == RlnVerifyOutcome::AcceptedAnonymous,
        "honest admitted",
    )?;
    let s1 = generate_rln_signal(spam_a0, 10, b"spam-1").map_err(|_| "s1")?;
    let s2 = generate_rln_signal(spam_a0, 10, b"spam-2").map_err(|_| "s2")?;
    let _ = verifier.submit_signal(s1, &mut dht).map_err(|_| "s1 submit")?;
    let slashed = verifier.submit_signal(s2, &mut dht).map_err(|_| "s2 submit")?;
    match slashed {
        RlnVerifyOutcome::SlashedSpammer(receipt) => {
            ensure(receipt.recovered_a0 == spam_a0, "spam a0 recovered")?;
            ensure(dht.is_slashed(spam_com), "spam slashed in dht")?;
        }
        _ => return Err("expected spammer slash"),
    }

    let mut share_payload = vec![0u8; SPHINX_MAX_BODY_BYTES];
    for (i, b) in share_payload.iter_mut().enumerate() {
        *b = ((i * 29 + 13) & 0xFF) as u8;
    }
    let hops = [
        SphinxHopSecret {
            next_hop_id: 11,
            flags: 1,
            shared_secret: [0x11u8; 32],
        },
        SphinxHopSecret {
            next_hop_id: 12,
            flags: 1,
            shared_secret: [0x22u8; 32],
        },
        SphinxHopSecret {
            next_hop_id: 13,
            flags: 0xFF,
            shared_secret: [0x33u8; 32],
        },
    ];
    let wrapped = wrap_sphinx_3hop(0xE2E0_0001, 10, [0x77u8; 32], &hops, &share_payload)
        .map_err(|_| "sphinx wrap")?;
    let mut wire = [0u8; MAX_WIRE_PAYLOAD];
    let wire_len = wrapped.encode_wire(&mut wire).map_err(|_| "sphinx enc")?;
    let mut rx_pkt = SphinxPacket::decode_wire(&wire[..wire_len]).map_err(|_| "sphinx dec")?;
    for hop in &hops {
        let _ = peel_sphinx_hop(&mut rx_pkt, &hop.shared_secret).map_err(|_| "sphinx peel")?;
    }
    ensure(rx_pkt.body == share_payload, "sphinx peeled body exact")?;

    let shard_len = SPHINX_MAX_BODY_BYTES / FEC_K;
    let data_shards: Vec<Vec<u8>> = rx_pkt.body.chunks(shard_len).map(|c| c.to_vec()).collect();
    let encoded_shards = encode_joint_fec_k64_n128(&data_shards).map_err(|_| "fec encode")?;
    let mut surviving = Vec::with_capacity(FEC_N - 39);
    for (idx, shard) in encoded_shards.iter().enumerate() {
        if !(8..47).contains(&idx) {
            surviving.push(shard.clone());
        }
    }
    ensure(surviving.len() == 89, "30pct drop leaves 89 shards")?;
    let recovered = decode_joint_fec_k64_n128(&surviving).map_err(|_| "fec decode")?;
    ensure(recovered == data_shards, "fec exact recovery")?;

    let eagle = evaluate_eagle3_speedup(
        EAGLE3_BRANCHES_M,
        EAGLE3_GAMMA,
        EAGLE3_ALPHA_Q24,
        EAGLE3_COST_C_Q24,
    )
    .map_err(|_| "eagle3 eval")?;
    ensure(eagle.speedup_x100 == EAGLE3_TARGET_SPEEDUP_X100, "eagle3 speedup")?;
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
        node_id: 2,
        role: PoolRole::DecodeEdge,
        alive: true,
        used_pages: 0,
        max_pages: 16,
        bw_mbps: 500,
        rtt_ms: 2,
    });
    router.start_prefill(1, 4).map_err(|_| "start prefill")?;
    for _ in 0..4 {
        router.record_prefill_page(1).map_err(|_| "record page")?;
    }
    router.begin_handoff(1).map_err(|_| "begin handoff")?;
    for _ in 0..4 {
        router.send_kv_chunk(1).map_err(|_| "send kv")?;
        router.ack_kv_chunk(1).map_err(|_| "ack kv")?;
    }
    router.commit_handoff(1).map_err(|_| "commit handoff")?;
    ensure(router.check_all_pool_invariants(), "disagg pool invariants")?;

    ensure(verify_28_44x_exact_ratio(), "mla 28.44x ratio")?;
    let q2_packed = pack_q2_quad(0, 2, 1, 3);
    ensure(unpack_q2_quad(q2_packed) == [0, 2, 1, 3], "mla q2 roundtrip")?;
    let e8_codes = [0u8, 64, 128, 241];
    for &c in &e8_codes {
        ensure(is_e8_even_sum(decode_e8p_code(c)), "e8p even sum")?;
    }
    let e8_packed = pack_e8p_u32(e8_codes);
    ensure(unpack_e8p_u32(e8_packed) == e8_codes, "e8p roundtrip")?;

    let tile_plan = plan_megakernel_tiling(128, 16, 16, 32).map_err(|_| "tile plan")?;
    ensure(
        tile_plan.fused_stages == 5
            && tile_plan.dispatch_count == 1
            && tile_plan.launch_reduction_bps == 8_000,
        "megakernel 5-to-1",
    )?;
    for row in 0..16u32 {
        for col in 0..8u32 {
            let swz = xor_swizzle_col(row, col, 32);
            ensure(xor_swizzle_col(row, swz, 32) == col, "xor swizzle involution")?;
        }
    }

    let orig_ntt: Vec<Fp61Ext2Limb32> = (0..16u64).map(synth_limb_elem).collect();
    let mut ntt_buf = orig_ntt.clone();
    ntt_fp61_ext2_inplace(&mut ntt_buf, false).map_err(|_| "ntt fwd")?;
    ntt_fp61_ext2_inplace(&mut ntt_buf, true).map_err(|_| "ntt inv")?;
    ensure(ntt_buf == orig_ntt, "ntt roundtrip")?;
    let a: Vec<Fp61Ext2Limb32> = (1..=8u64).map(synth_limb_elem).collect();
    let b: Vec<Fp61Ext2Limb32> = (101..=108u64).map(synth_limb_elem).collect();
    let c: Vec<Fp61Ext2Limb32> = (201..=208u64).map(synth_limb_elem).collect();
    let d: Vec<Fp61Ext2Limb32> = (301..=308u64).map(synth_limb_elem).collect();
    let evals = sumcheck_deg4_round_eval(&a, &b, &c, &d).map_err(|_| "sumcheck eval")?;
    let mut direct_sum = Fp61Ext2Limb32::zero();
    for i in 0..8 {
        direct_sum = direct_sum.add(a[i].mul(b[i]).mul(c[i].mul(d[i])));
    }
    ensure(evals[0].add(evals[1]) == direct_sum, "sumcheck claim")?;

    let mat = AjtaiMatrix::expand_from_seed(&[0x5Au8; 32]);
    let w = sample_ajtai_witness(3)?;
    let com = commit(&mat, &w).map_err(|_| "ajtai commit")?;
    ensure(com.is_canonical(), "ajtai canonical")?;
    for coeff in 0..(RING_Q as u16) {
        ensure(linf_norm_centered(coeff) <= 1_664, "ajtai centered norm bound")?;
        let digits = decompose_coeff_base_b(coeff).map_err(|_| "decomp")?;
        let rebuilt = recompose_coeff_base_b(digits).map_err(|_| "recomp")?;
        ensure(rebuilt == coeff, "ajtai base16 roundtrip")?;
    }

    let max_sq = (Q824_ONE as u128).pow(2);
    let mut grad = [Q824_ONE * 16, -Q824_ONE * 12, Q824_ONE * 8, 0];
    let clipped = byzantine_clip_l2_q824(&mut grad, max_sq).map_err(|_| "lora clip")?;
    ensure(clipped, "lora outlier clipped")?;
    ensure(compute_l2_norm_sq_q824(&grad).map_err(|_| "lora norm")? <= max_sq, "lora bound")?;

    let mut tft = TitForTatLedger::new(TitForTatConfig {
        max_credit_window: 1_000,
        max_debt_cap: 200,
        decay_bps: 500,
        min_reciprocity_bps: 8_000,
        throttle_floor_bps: 1_000,
    })
    .map_err(|_| "tft new")?;
    tft.register_peer(7).map_err(|_| "tft reg")?;
    let _ = tft.record_verified_contribution(7, 400).map_err(|_| "tft contrib")?;
    let _ = tft.request_compute_consumption(7, 500).map_err(|_| "tft consume")?;
    ensure(
        tft.request_compute_consumption(7, 200) == Err(TitForTatError::DebtCapExceeded),
        "tft debt cap enforced",
    )?;
    ensure(tft.check_conservation_invariant(), "tft conservation")?;

    let mut sab_words = vec![0i32; 800];
    for cl_id in 17..=24u32 {
        let magic = cl17_24_expected_magic(cl_id).map_err(|_| "cl magic")?;
        let line = SabCl17To24Line::new_with_checksum(magic, SAB_CL17_CL24_VERSION, [cl_id as i32; 20]);
        write_cl17_24_line(&mut sab_words, cl_id, &line).map_err(|_| "cl write")?;
        let read_back = read_cl17_24_line(&sab_words, cl_id).map_err(|_| "cl read")?;
        ensure(read_back == line, "cl readback match")?;
        let base = cl17_24_word_offset(cl_id).map_err(|_| "cl base")?;
        sab_words[base + CL17_24_CHECKSUM_WORD_IDX] ^= 1;
        ensure(
            read_cl17_24_line(&sab_words, cl_id) == Err(SabExt17Error::ChecksumMismatch),
            "cl torn read rejected",
        )?;
        sab_words[base + CL17_24_CHECKSUM_WORD_IDX] ^= 1;
    }
    Ok(())
}

#[test]
fn e2e_live_wasm_c_abi_sab_telemetry_loop_aligned_5115904() -> Result<(), &'static str> {
    let mut sab = AlignedSab::new();
    ensure(pm_abi_version() == SAB_ABI_VERSION, "abi version")?;
    ensure(pm_sab_total_bytes() == SAB_TOTAL_BYTES, "sab total bytes")?;
    ensure(verify_cl17_cl24_geometry(), "cl17..24 geometry")?;
    ensure(unsafe { pm_sab_init(sab.as_mut_ptr(), SAB_TOTAL_BYTES) } == 1, "pm_sab_init")?;
    ensure(unsafe { pm_sab_validate(sab.as_ptr(), SAB_TOTAL_BYTES) } == 1, "pm_sab_validate")?;
    ensure(
        unsafe { pm_sab_ext_init(sab.as_mut_ptr(), SAB_TOTAL_BYTES, FEAT_ALL_EXT_CL5_CL8) } == 0,
        "pm_sab_ext_init",
    )?;
    ensure(
        unsafe { pm_sab_ext_validate(sab.as_ptr(), SAB_TOTAL_BYTES) } == 0,
        "pm_sab_ext_validate",
    )?;
    let _plane_state = unsafe { pm_sab_get_plane_state(sab.as_ptr(), SAB_TOTAL_BYTES) };

    let mut magic_out = [0u8; 4];
    for cl_id in 17..=24u32 {
        let magic = cl17_24_expected_magic(cl_id).map_err(|_| "expected magic")?;
        let base = cl17_24_word_offset(cl_id).map_err(|_| "cl base")?;
        let line = SabCl17To24Line::new_with_checksum(magic, SAB_CL17_CL24_VERSION, [9i32; 20]);
        sab.write_cl_line(cl_id, &line)?;
        let idx = unsafe {
            pm_sab_cl17_cl24_probe(
                cl_id,
                3,
                sab.as_ptr(),
                SAB_TOTAL_BYTES,
                magic_out.as_mut_ptr(),
                4,
            )
        };
        ensure(idx == (base + 3) as i32, "probe word idx")?;
        ensure(u32::from_le_bytes(magic_out) == magic, "probe magic")?;

        sab.write_word_i32(base + CL17_24_CHECKSUM_WORD_IDX, line.words[CL17_24_CHECKSUM_WORD_IDX] ^ 0x55);
        ensure(
            unsafe {
                pm_sab_cl17_cl24_probe(
                    cl_id,
                    3,
                    sab.as_ptr(),
                    SAB_TOTAL_BYTES,
                    magic_out.as_mut_ptr(),
                    4,
                )
            } == -6,
            "torn checksum rejected",
        )?;
        sab.write_word_i32(base + CL17_24_CHECKSUM_WORD_IDX, line.words[CL17_24_CHECKSUM_WORD_IDX]);
    }
    Ok(())
}

#[test]
fn e2e_wasm_c_abi_full_major_exports_valid_and_adversarial() -> Result<(), &'static str> {
    let mut sab = AlignedSab::new();
    ensure(unsafe { pm_sab_init(sab.as_mut_ptr(), SAB_TOTAL_BYTES) } == 1, "sab init")?;

    {
        let _rguard = crate::RENDER_RT_TEST_GUARD.lock();
        crate::worker_render_entry::reset_render_rt_for_test();
        let mut epoch_out = 0u32;
        let plane = unsafe { pm_render_acquire_plane(sab.as_ptr(), SAB_TOTAL_BYTES, &mut epoch_out) };
        ensure(plane != u32::MAX, "render acquire plane")?;
        ensure(
            unsafe { pm_render_acquire_plane(core::ptr::null(), 0, core::ptr::null_mut()) } == u32::MAX,
            "render acquire null",
        )?;
        let mut dir = [0u32; 6];
        ensure(
            unsafe { pm_render_step_frame_pid(0, 220, 1_920, 1_080, 256, dir.as_mut_ptr()) } == 1,
            "render pid valid",
        )?;
        ensure(dir[0] == 1 && dir[1] == 300, "render pid budget")?;
        ensure(pm_render_pack_oct_lat_lon(-6.2088, 106.8456) != 0, "oct pack nonzero")?;
        let hist_tok = unsafe { pm_render_histogram_begin_frame(sab.as_ptr(), SAB_TOTAL_BYTES) };
        ensure(hist_tok != u32::MAX, "hist begin")?;
        let summary = [0u8; 256];
        let _ = unsafe { pm_render_histogram_resolve_map(sab.as_ptr(), SAB_TOTAL_BYTES, hist_tok & 1, summary.as_ptr()) };
        crate::worker_render_entry::reset_render_rt_for_test();
    }

    {
        let _guard = crate::COMPUTE_RT_TEST_GUARD.lock();
        ensure(pm_compute_init(8_000, 64 * 1024 * 1024) == 1, "compute init")?;
        let expected_golden = pm_profiler::compute_expected_golden_words();
        ensure(
            unsafe { pm_compute_verify_golden_64vec(expected_golden.as_ptr(), GOLDEN_OUTPUT_WORDS) } == 1,
            "golden restore before gemm",
        )?;
        ensure(unsafe { pm_compute_step_thermal(sab.as_mut_ptr(), SAB_TOTAL_BYTES, 7_500.0, 8_000.0) } > 0, "thermal step")?;
        ensure(pm_compute_select_gemm_kernel(512, 512, 4_096, 8.0, 1) != 0, "gemm select")?;
        let _ = pm_compute_eval_vram_watermark(16 * 1024 * 1024, 64 * 1024 * 1024);
        let golden = [0u32; GOLDEN_OUTPUT_WORDS];
        let _ = unsafe { pm_compute_verify_golden_64vec(golden.as_ptr(), GOLDEN_OUTPUT_WORDS) };
        ensure(unsafe { pm_compute_verify_golden_64vec(golden.as_ptr(), 1) } == 0, "golden short")?;
        ensure(
            unsafe { pm_compute_verify_golden_64vec(expected_golden.as_ptr(), GOLDEN_OUTPUT_WORDS) } == 1,
            "golden restore after negative",
        )?;
    }

    let hdr = WireHeader256::try_new(
        PacketKind::DhtGossip,
        0,
        QosClass::Standard,
        1,
        7,
        2,
        3,
        4,
        64,
        10,
        20,
    )
    .map_err(|_| "wire hdr")?;
    let hdr_bytes = hdr.encode_to_array().map_err(|_| "wire enc")?;
    let mut meta = [0u32; 4];
    ensure(
        unsafe { pm_net_decode_wire_header(hdr_bytes.as_ptr(), hdr_bytes.len(), meta.as_mut_ptr()) } == 1,
        "net decode valid",
    )?;
    ensure(pm_net_dcsctp_can_send(1_024, 65_536, 1_152) == 1, "dcsctp send ok")?;
    let mut qd = 0i64;
    let _ = unsafe { pm_net_rls_observe_owd(5_000, 12_000, &mut qd) };
    ensure(pm_net_weibull_probe_secs(60) > 0, "weibull probe")?;
    ensure(pm_net_olia_select_path(20_000, 1_000, 50_000, 3_000) >= 0, "olia path")?;

    let res = encode_i64_residues(-42_424_242i64);
    ensure(unsafe { pm_crypto_garner_reconstruct_i64(res.as_ptr()) } == -42_424_242i64, "garner i64")?;
    let _ = unsafe { pm_crypto_garner_project_m61(res.as_ptr()) };
    let key = [0u8; 32];
    let body = [0u8; MAX_WIRE_PAYLOAD];
    ensure(unsafe { pm_crypto_verify_rlnc_hm_mac(key.as_ptr(), 1, 2, body.as_ptr()) } == 1, "hm mac valid zero")?;
    let mut bad_body = body;
    bad_body[32] ^= 1;
    ensure(unsafe { pm_crypto_verify_rlnc_hm_mac(key.as_ptr(), 1, 2, bad_body.as_ptr()) } == 0, "hm mac reject flipped tag")?;
    let mut leaf_out = [0u8; 32];
    let data = [0xCDu8; 128];
    ensure(
        unsafe { pm_crypto_blake3_leaf_280kib(9, data.as_ptr(), data.len(), leaf_out.as_mut_ptr()) } == 1,
        "blake3 leaf ok",
    )?;
    ensure(leaf_out == blake3_hash_leaf_chunk(9, &data), "blake3 leaf exact")?;
    let _ = pm_crypto_record_audit_defcon(0);
    Ok(())
}

#[test]
fn e2e_wasm_c_abi_zk_mpc_routing_and_pcd_exports() -> Result<(), &'static str> {
    let mut proof = [0u8; 64];
    proof[0] = 1;
    ensure(unsafe { pm_zk_verify_sumcheck_wire(proof.as_ptr(), 64, 1) } == 0, "zk sumcheck wire")?;
    ensure(unsafe { pm_zk_verify_sumcheck_wire(proof.as_ptr(), 63, 1) } == -2, "zk sumcheck bad len")?;
    ensure(pm_zk_bisection16_max_rounds(65_536) == 4, "bisection rounds")?;
    ensure(pm_num_rns4_reconstruct_i64(0, 0, 0, 0) == 0, "rns4 zero")?;
    ensure(pm_num_rns4_select_tier(10, 10, 16) <= 3, "rns4 tier")?;
    let _ = pm_jit_select_tile_k(16_384, 32, 64, 0, 0, 256);
    ensure(pm_dag_quorum_threshold(4) == 3, "dag quorum")?;
    ensure(pm_opfs_lrc_repair_reads(0) == 2 && pm_opfs_lrc_repair_reads(6) == 4, "lrc reads")?;

    ensure(pm_mpc_rss_scalar_mul_check(1, 2, 3, 4, 5, 6, 7, 8, 0) == 1, "rss mul valid")?;
    ensure(pm_mpc_rss_scalar_mul_check(1, 2, 3, 4, 5, 6, 7, 8, 1) == 0, "rss mul forged")?;
    ensure(pm_mpc_beaver_comm_savings(16) == 32, "beaver savings")?;

    let mut ivc = vec![0u8; IVC_PROOF_SERIALIZED_BYTES];
    ivc[0..4].copy_from_slice(&IVC_MAGIC.to_le_bytes());
    ivc[4..6].copy_from_slice(&IVC_VERSION.to_le_bytes());
    ivc[6..8].copy_from_slice(&2u16.to_le_bytes());
    ivc[8..16].copy_from_slice(&1u64.to_le_bytes());
    ivc[16..24].copy_from_slice(&5u64.to_le_bytes());
    ensure(unsafe { pm_ivc_proof_size_budget_check(ivc.as_ptr(), ivc.len() as u32) } == 1, "ivc ok")?;
    ensure(pm_moe_vivaldi_rtt_guarded_q824(0, 0, 0, 0, 0, 0, 0, 0, 0) > 0, "vivaldi min height floor")?;
    ensure(pm_moe_vivaldi_rtt_guarded_q824(0, 0, 0, 0, 0, 0, 0, 0, 100_000) == -1, "vivaldi fiber speed guard")?;
    let caps = [8u32; 64];
    ensure(unsafe { pm_moe_sinkhorn_cap_feasible(4, caps.as_ptr()) } == 1, "sinkhorn feasible")?;
    ensure(pm_indirect_queue_validate_task(1, 1, 1, 1, 0, 64, 128, 8, 8, 8, 1024) == 1, "indirect ok")?;
    let seed = [0x11u8; 32];
    let root = [0x22u8; 32];
    let mut idxs = [0u8; 16];
    ensure(
        unsafe { pm_opfs_post_sample_16_of_70(1, 7, seed.as_ptr(), root.as_ptr(), idxs.as_mut_ptr()) } == 16,
        "post sample",
    )?;
    let mut ctrl = vec![0i32; SAB_CL13_WORD_BASE];
    ctrl[CL9_IDX_EXT_MAGIC] = SAB_EXT_CL9_MAGIC;
    ctrl[CL9_IDX_EXT_VERSION] = SAB_EXT_CL9_VERSION;
    ensure(
        unsafe { pm_sab_cl9_cl12_validate_header(ctrl.as_ptr(), ctrl.len() as u32) } == 1,
        "cl9..12 ok",
    )?;
    Ok(())
}

#[test]
fn e2e_wasm_c_abi_inference_and_protocol_exports() -> Result<(), &'static str> {
    let mut sb = 0u32;
    let mut eb = 0u32;
    ensure(unsafe { pm_mpc_pcg_params_check(&mut sb, &mut eb) } >= 192, "pcg params")?;
    ensure(unsafe { pm_mpc_ggm_path_bit(0, 0) } == 0, "ggm path bit")?;
    let mut slot = 0u32;
    ensure(unsafe { pm_pcd_whir_next_coset(0, 8, 4, &mut slot) } >= 0, "whir coset")?;
    ensure(unsafe { pm_ternary_encode_5trits(1, 0, -1, 1, 0) } >= 0, "5trit enc")?;
    ensure(unsafe { pm_ternary_lut4_dot_4(1, 2, 3, 4, 0) } != i32::MIN, "lut4 dot")?;
    let mut tc = 0u32;
    let mut tm = 0u32;
    ensure(unsafe { pm_sched_ring_overlap_check(1, &mut tc, &mut tm) } >= 0, "ring overlap")?;
    ensure(unsafe { pm_sched_tree_specdec_speedup_x100(14_000_000, 671_089) } > 0, "specdec speedup")?;
    let mut cl13 = 0u32;
    ensure(unsafe { pm_fec_gf256_inv_and_cl13_magic(3, &mut cl13) } > 0, "gf256 inv")?;
    ensure(unsafe { pm_ternary_paged_kv_block_count(128) } == 8, "paged kv blocks")?;

    let mut out4 = [0u8; 4];
    ensure(unsafe { pm_mla_q2_pack_verify(1, 2, 3, 0, out4.as_mut_ptr(), 4) } >= 0, "mla export")?;
    ensure(unsafe { pm_e8p_code_verify(0, 128, 240, 241, out4.as_mut_ptr(), 4) } == 1, "e8p export")?;
    let mut a16 = [0u8; 16];
    let mut b16 = [0u8; 16];
    let mut o16 = [0u8; 16];
    a16[0..4].copy_from_slice(&3u32.to_le_bytes());
    b16[0..4].copy_from_slice(&5u32.to_le_bytes());
    ensure(
        unsafe { pm_prover_fp61_ext2_limb_step(a16.as_ptr(), b16.as_ptr(), 16, 1, o16.as_mut_ptr(), 16) } == 1,
        "fp61 ext2 mul export",
    )?;
    let mut tables = [0u8; 4 * 2 * 16];
    let mut sc_out = [0u8; 80];
    for t in 0..4 {
        tables[t * 32..t * 32 + 4].copy_from_slice(&1u32.to_le_bytes());
        tables[t * 32 + 16..t * 32 + 20].copy_from_slice(&2u32.to_le_bytes());
    }
    ensure(
        unsafe { pm_prover_sumcheck_round_eval(tables.as_ptr(), tables.len(), 2, sc_out.as_mut_ptr(), sc_out.len()) } == 5,
        "sumcheck export",
    )?;
    let mut out12 = [0u8; 12];
    ensure(
        unsafe { pm_eagle3_speedup_check(4, 6, EAGLE3_ALPHA_Q24, EAGLE3_COST_C_Q24, out12.as_mut_ptr(), 12) }
            == EAGLE3_TARGET_SPEEDUP_X100 as i32,
        "eagle3 export",
    )?;
    ensure(pm_disagg_kv_handoff_validate(4, 8, 8) == 1, "disagg export")?;
    ensure(pm_mpc_fss_dpf_point_eval(5, 5, 16, 1, 2) == 1, "dpf export")?;
    ensure(pm_mpc_fss_dcf_eval(10, 99, 5, 10, 3, 4) == 1, "dcf export")?;
    let ctx = b"pm";
    let m1 = b"one";
    let m2 = b"two";
    ensure(
        unsafe { pm_pq_sig_envelope_verify(ctx.as_ptr(), ctx.len(), m1.as_ptr(), m1.len(), MLDSA65_Q as i64, out4.as_mut_ptr(), 4) } > 0,
        "pq sig export",
    )?;
    ensure(
        unsafe { pm_loopix_delay_verify(Q24_ONE / 2, Q24_ONE * 10, 20, 19, 80, out12.as_mut_ptr(), 12) } == 0,
        "loopix export",
    )?;
    ensure(
        unsafe { pm_rln_nullifier_check(12345, 7, m1.as_ptr(), m1.len(), m2.as_ptr(), m2.len()) } == 3,
        "rln export slash",
    )?;
    ensure(
        unsafe { pm_megakernel_tile_plan(128, 16, 16, 32, 3, out12.as_mut_ptr(), 12) } == 128,
        "megakernel export",
    )?;
    let mut out8 = [0u8; 8];
    ensure(unsafe { pm_latticefold_ajtai_digest(3_330, out8.as_mut_ptr(), 8) } == 1, "ajtai export")?;
    let mut grads = [0u8; 32];
    for (i, &v) in [Q824_ONE * 10, -Q824_ONE * 8, 0, 0].iter().enumerate() {
        grads[i * 8..(i + 1) * 8].copy_from_slice(&v.to_le_bytes());
    }
    let cap = (Q824_ONE as u128).pow(2);
    ensure(
        unsafe { pm_lora_byzantine_clip_check(grads.as_mut_ptr(), 32, 4, cap as u64, (cap >> 64) as u64) } == 1,
        "lora export",
    )?;
    ensure(pm_tit_for_tat_credit_step(9, 500, 400, 1_000, 200) == 10_000, "tft export")?;
    Ok(())
}

#[test]
fn ct_dcf_helpers_and_fp61_branchless_equivalence() -> Result<(), &'static str> {
    for &b in &[0u8, 2, 4, 254] {
        ensure(ct_mask_u64(b) == 0, "even bit mask 0")?;
        ensure(ct_select_u64(b, 0xAAAA, 0x5555) == 0xAAAA, "select u64 0")?;
        ensure(ct_select_u32(b, 11, 22) == 11, "select u32 0")?;
        ensure(ct_select_u8(b, 3, 9) == 3, "select u8 0")?;
        ensure(ct_select_seed4(b, [1, 2, 3, 4], [5, 6, 7, 8]) == [1, 2, 3, 4], "select seed4 0")?;
    }
    for &b in &[1u8, 3, 7, 255] {
        ensure(ct_mask_u64(b) == u64::MAX, "odd bit mask max")?;
        ensure(ct_select_u64(b, 0xAAAA, 0x5555) == 0x5555, "select u64 1")?;
        ensure(ct_select_u32(b, 11, 22) == 22, "select u32 1")?;
        ensure(ct_select_u8(b, 3, 9) == 9, "select u8 1")?;
        ensure(ct_select_seed4(b, [1, 2, 3, 4], [5, 6, 7, 8]) == [5, 6, 7, 8], "select seed4 1")?;
    }
    let edges = [0u64, 1, 42, FSS_P61 - 1, FSS_P61, u64::MAX];
    for &x in &edges {
        let rx = x % FSS_P61;
        let expected_neg = if rx == 0 { 0 } else { FSS_P61 - rx };
        ensure(fss_neg(x) == expected_neg, "fp61 neg eq")?;
        ensure(fss_signed(0, x) == rx, "fp61 signed pos")?;
        ensure(fss_signed(1, x) == expected_neg, "fp61 signed neg")?;
        for &y in &edges {
            let ry = y % FSS_P61;
            ensure(fss_add(x, y) == (rx + ry) % FSS_P61, "fp61 add eq")?;
            let exp_sub = ((u128::from(rx) + u128::from(FSS_P61) - u128::from(ry)) % u128::from(FSS_P61)) as u64;
            ensure(fss_sub(x, y) == exp_sub, "fp61 sub eq")?;
            let exp_mul = ((u128::from(rx) * u128::from(ry)) % u128::from(FSS_P61)) as u64;
            ensure(fss_mul(x, y) == exp_mul, "fp61 mul eq")?;
        }
    }
    Ok(())
}

#[test]
fn ct_dcf_gen_eval_boundaries_and_authenticated_mac() -> Result<(), MpcFssError> {
    let s0 = [0x1111_2222, 0x3333_4444, 0x5555_6666, 0x7777_8888];
    let s1 = [0x8888_7777, 0x6666_5555, 0x4444_3333, 0x2222_1111];
    let mac_key = FssExt2::new(0x0102_0304_0506_0708, 0x090A_0B0C_0D0E_0F10);
    for &beta in &[0u64, 1, FSS_P61 - 1] {
        for &alpha in &[0u16, 1, 8_191, 8_192, DCF_DOMAIN_SIZE - 1] {
            let (k0, k1) = dcf_gen_authenticated(alpha, beta, mac_key, s0, s1)?;
            for &x in &[
                0u16,
                alpha.saturating_sub(1),
                alpha,
                alpha.saturating_add(1).min(DCF_DOMAIN_SIZE - 1),
                DCF_DOMAIN_SIZE - 1,
            ] {
                let (v0, m0) = dcf_eval_authenticated(&k0, x)?;
                let (v1, m1) = dcf_eval_authenticated(&k1, x)?;
                let expected = if x < alpha { beta } else { 0 };
                assert_eq!(fss_add(v0, v1), expected);
                assert_eq!(m0.add(m1), mac_key.scale_fp(expected));
            }
            let (raw0, raw1) = dcf_gen(alpha, beta, s0, s1)?;
            assert_eq!(fss_add(dcf_eval(&raw0, alpha)?, dcf_eval(&raw1, alpha)?), 0);
        }
    }
    Ok(())
}

#[test]
fn ct_silent_ot_choice_bit_and_forged_index_rejection() -> Result<(), MpcFssError> {
    let delta = [0xDEAD_BEEF, 0xCAFE_BABE, 0x1357_9BDF, 0x2468_ACE0];
    let mut base = Vec::with_capacity(8);
    for i in 0u32..8 {
        let q = [i + 1, i * 17, i ^ 0xAAAA, i.wrapping_mul(31)];
        let cot = generate_base_cot_pair(delta, q, (i & 1) as u8);
        let exp = if (i & 1) == 1 {
            [q[0] ^ delta[0], q[1] ^ delta[1], q[2] ^ delta[2], q[3] ^ delta[3]]
        } else {
            q
        };
        assert_eq!(cot.t_receiver, exp);
        base.push(cot);
    }
    let batch = expand_dealerless_silent_ot(delta, &base, 32, 0x9988_7766)?;
    let ok = compute_kos_audit_digest(
        &batch.sender_qs,
        &batch.receiver_ts,
        &batch.receiver_choices,
        delta,
        0x9988_7766,
    )?;
    assert_eq!(ok, batch.audit_digest);
    for bad_idx in [0usize, 15, 31] {
        let mut forged = batch.receiver_ts.clone();
        forged[bad_idx][3] ^= 1;
        assert_eq!(
            compute_kos_audit_digest(
                &batch.sender_qs,
                &forged,
                &batch.receiver_choices,
                delta,
                0x9988_7766,
            ),
            Err(MpcFssError::SilentOtAuditFailed)
        );
    }
    Ok(())
}

#[test]
fn ct_ggm_punctured_prf_branchless_select_equivalence() -> Result<(), &'static str> {
    let root = [0x42u8; 16];
    let cw = PcgFp61::from_raw_u64(123_456).map_err(|_| "cw")?;
    let mut full = vec![[0u8; 16]; PCG_BLOCK_SIZE];
    expand_full_ggm_block(&root, 5, &mut full).map_err(|_| "full expand")?;
    let mut punc = vec![[0u8; 16]; PCG_BLOCK_SIZE];
    for &pidx in &[0u16, 1, 8_191, 8_192, (PCG_BLOCK_SIZE - 2) as u16, (PCG_BLOCK_SIZE - 1) as u16] {
        let (key, leaf) = GgmPuncturedKey::generate(&root, pidx, 5, cw).map_err(|_| "gen")?;
        ensure(leaf == full[pidx as usize], "punctured leaf matches")?;
        ensure(key.eval_leaf(5, pidx).map_err(|_| "eval")? .is_none(), "punctured eval none")?;
        key.expand_punctured_leaves(5, &mut punc).map_err(|_| "punc expand")?;
        ensure(punc[pidx as usize] == [0u8; 16], "punctured slot zeroed")?;
        for probe in [0u16, pidx.saturating_sub(1), pidx.saturating_add(1).min((PCG_BLOCK_SIZE - 1) as u16), (PCG_BLOCK_SIZE - 1) as u16] {
            if probe != pidx {
                let single = eval_full_ggm_leaf(&root, 5, probe).map_err(|_| "single")?;
                ensure(punc[probe as usize] == single, "non-punctured leaf eq")?;
                ensure(key.eval_leaf(5, probe).map_err(|_| "eval probe")? == Some(single), "eval_leaf eq")?;
            }
        }
    }
    Ok(())
}

#[test]
fn ct_spdz_nparty_mac_commitment_and_residual_checks() -> Result<(), &'static str> {
    let a = [0xABu8; 32];
    let mut b = a;
    ensure(pcg_ct_eq_32(&a, &b), "pcg ct eq equal")?;
    b[0] ^= 1;
    ensure(!pcg_ct_eq_32(&a, &b), "pcg ct eq flip 0")?;
    b[0] ^= 1;
    b[31] ^= 0x80;
    ensure(!pcg_ct_eq_32(&a, &b), "pcg ct eq flip 31")?;

    let d0 = PcgExt2::new(PcgFp61::from_u64_reduced(11), PcgFp61::from_u64_reduced(22));
    let sigmas = [
        PcgExt2::new(PcgFp61::from_u64_reduced(5), PcgFp61::from_u64_reduced(7)),
        PcgExt2::new(PcgFp61::from_u64_reduced(3), PcgFp61::from_u64_reduced(9)),
        PcgExt2::ZERO.sub(PcgExt2::new(PcgFp61::from_u64_reduced(8), PcgFp61::from_u64_reduced(16))),
    ];
    let mut commits = Vec::new();
    let mut opens = Vec::new();
    for p in 0..3u8 {
        let salt = [p + 1; 16];
        commits.push(MacCommitment {
            party_id: p,
            digest: compute_mac_commitment(77, 1, p, sigmas[p as usize], &salt),
        });
        opens.push(MacOpening {
            party_id: p,
            sigma: sigmas[p as usize],
            salt,
        });
    }
    let mut st_ok = SpdzPartyState::new(0, 3, d0).map_err(|_| "state")?;
    ensure(
        st_ok.verify_commit_then_open_batch(77, 1, &commits, &opens).map_err(|_| "verify ok")?
            == MacCheckOutcome::Verified,
        "honest batch verified",
    )?;

    let mut bad_commits = commits.clone();
    bad_commits[2].digest[31] ^= 1;
    let mut st_com = SpdzPartyState::new(0, 3, d0).map_err(|_| "state com")?;
    ensure(
        st_com.verify_commit_then_open_batch(77, 1, &bad_commits, &opens).map_err(|_| "verify com")?
            == MacCheckOutcome::IdentifiableCommitmentAbort { culprit_party: 2 },
        "commitment culprit identified",
    )?;
    ensure(st_com.delta_zeroized, "delta zeroized on commit abort")?;

    let mut bad_opens = opens.clone();
    bad_opens[1].sigma = bad_opens[1].sigma.add(PcgExt2::new(PcgFp61::ZERO, PcgFp61::ONE));
    let mut forged_commits = commits.clone();
    forged_commits[1].digest = compute_mac_commitment(77, 1, 1, bad_opens[1].sigma, &bad_opens[1].salt);
    let mut st_forg = SpdzPartyState::new(0, 3, d0).map_err(|_| "state forg")?;
    let outcome = st_forg.verify_commit_then_open_batch(77, 1, &forged_commits, &bad_opens).map_err(|_| "verify forg")?;
    ensure(matches!(outcome, MacCheckOutcome::MacForgeryAbort { .. }), "c1 forgery abort")?;
    ensure(st_forg.delta_zeroized, "delta zeroized on forgery")?;
    Ok(())
}

#[test]
fn ct_mpc_rss_field_branchless_neg_and_spdz_mac() -> Result<(), MpcRssError> {
    assert_eq!(RssFp61::ZERO.neg(), RssFp61::ZERO);
    assert_eq!(RssFp61::ONE.neg().raw(), RSS_P61 - 1);
    assert_eq!(RssFp61::from_i64(-1).raw(), RSS_P61 - 1);
    assert_eq!(RssFp61::from_i64(0), RssFp61::ZERO);
    assert_eq!(RssFp61::from_i64(42).raw(), 42);
    assert!(RssExt2::ZERO.is_zero());
    assert!(!RssExt2::new(RssFp61::ZERO, RssFp61::ONE).is_zero());
    assert!(!RssExt2::new(RssFp61::ONE, RssFp61::ZERO).is_zero());

    let d1 = [0x33u8; 32];
    let mut d2 = d1;
    assert!(rss_ct_eq_32(&d1, &d2));
    d2[16] ^= 1;
    assert!(!rss_ct_eq_32(&d1, &d2));

    let mut prg = Blake3Prg::new([0x55; 32], 99);
    let s0 = prg.next_bytes_32();
    let s1 = prg.next_bytes_32();
    let s2 = prg.next_bytes_32();
    let c_msgs = [
        CoinFlipCommitMsg { session_id: 99, check_seq: 1, party: PartyId::P0, commitment: commit_coinflip_seed(99, 1, PartyId::P0, &s0) },
        CoinFlipCommitMsg { session_id: 99, check_seq: 1, party: PartyId::P1, commitment: commit_coinflip_seed(99, 1, PartyId::P1, &s1) },
        CoinFlipCommitMsg { session_id: 99, check_seq: 1, party: PartyId::P2, commitment: commit_coinflip_seed(99, 1, PartyId::P2, &s2) },
    ];
    let o_msgs = [
        CoinFlipOpenMsg { session_id: 99, check_seq: 1, party: PartyId::P0, seed: s0 },
        CoinFlipOpenMsg { session_id: 99, check_seq: 1, party: PartyId::P1, seed: s1 },
        CoinFlipOpenMsg { session_id: 99, check_seq: 1, party: PartyId::P2, seed: s2 },
    ];
    let _ = verify_coinflip_and_derive_seed(99, 1, &c_msgs, &o_msgs)?;
    let mut bad_c = c_msgs;
    bad_c[1].commitment[31] ^= 1;
    assert_eq!(
        verify_coinflip_and_derive_seed(99, 1, &bad_c, &o_msgs),
        Err(MpcRssError::CommitmentMismatch { party: PartyId::P1 })
    );

    let sig0 = RssExt2::new(RssFp61::ONE, RssFp61::ZERO);
    let sig1 = RssExt2::new(RssFp61::ZERO, RssFp61::ONE);
    let sig2 = sig0.add(sig1).neg();
    let n = [0x77u8; 32];
    let mc = [
        MacCheckCommitMsg { session_id: 99, check_seq: 2, party: PartyId::P0, commitment: commit_mac_discrepancy(99, 2, PartyId::P0, sig0, &n) },
        MacCheckCommitMsg { session_id: 99, check_seq: 2, party: PartyId::P1, commitment: commit_mac_discrepancy(99, 2, PartyId::P1, sig1, &n) },
        MacCheckCommitMsg { session_id: 99, check_seq: 2, party: PartyId::P2, commitment: commit_mac_discrepancy(99, 2, PartyId::P2, sig2, &n) },
    ];
    let mo = [
        MacCheckOpenMsg { session_id: 99, check_seq: 2, party: PartyId::P0, sigma_hat: sig0, blinding_nonce: n },
        MacCheckOpenMsg { session_id: 99, check_seq: 2, party: PartyId::P1, sigma_hat: sig1, blinding_nonce: n },
        MacCheckOpenMsg { session_id: 99, check_seq: 2, party: PartyId::P2, sigma_hat: sig2, blinding_nonce: n },
    ];
    verify_spdz_mac_check(99, 2, &mc, &mo)?;
    let mut mc_forg = mc;
    let mut mo_forg = mo;
    mo_forg[2].sigma_hat = mo_forg[2].sigma_hat.add(RssExt2::new(RssFp61::ZERO, RssFp61::ONE));
    mc_forg[2].commitment = commit_mac_discrepancy(99, 2, PartyId::P2, mo_forg[2].sigma_hat, &n);
    assert_eq!(verify_spdz_mac_check(99, 2, &mc_forg, &mo_forg), Err(MpcRssError::SpdzMacForgeryDetected));
    Ok(())
}

#[test]
fn ct_sphinx_3hop_mac_rejection_every_hop_and_byte() -> Result<(), PqOnionError> {
    assert!(onion_ct_eq(b"planetarymesh", b"planetarymesh"));
    assert!(!onion_ct_eq(b"planetarymesh", b"planetarymesH"));
    assert!(!onion_ct_eq(b"short", b"longer"));

    let payload = [0x6Bu8; 48];
    let hops = [
        SphinxHopSecret { next_hop_id: 1, flags: 1, shared_secret: [0xA1; 32] },
        SphinxHopSecret { next_hop_id: 2, flags: 1, shared_secret: [0xB2; 32] },
        SphinxHopSecret { next_hop_id: 3, flags: 0xFF, shared_secret: [0xC3; 32] },
    ];
    let mut pkt = wrap_sphinx_3hop(55, 1, [0x99; 32], &hops, &payload)?;
    for (hop_idx, hop) in hops.iter().enumerate() {
        let mut bad_body = pkt.clone();
        bad_body.body[0] ^= 1;
        assert_eq!(peel_sphinx_hop(&mut bad_body, &hop.shared_secret), Err(PqOnionError::MacVerificationFailed));
        let mut bad_tag = pkt.clone();
        bad_tag.routing_slots[hop_idx][31] ^= 1;
        assert_eq!(peel_sphinx_hop(&mut bad_tag, &hop.shared_secret), Err(PqOnionError::MacVerificationFailed));
        let mut bad_meta = pkt.clone();
        bad_meta.routing_slots[hop_idx][0] ^= 1;
        assert_eq!(peel_sphinx_hop(&mut bad_meta, &hop.shared_secret), Err(PqOnionError::MacVerificationFailed));
        let mut bad_eph = pkt.clone();
        bad_eph.ephemeral_id[0] ^= 1;
        assert_eq!(peel_sphinx_hop(&mut bad_eph, &hop.shared_secret), Err(PqOnionError::MacVerificationFailed));
        let _ = peel_sphinx_hop(&mut pkt, &hop.shared_secret)?;
    }
    assert_eq!(pkt.body, payload);
    Ok(())
}

#[test]
fn ct_rln_double_signal_slashing_and_tamper_rejection() -> Result<(), RlnDhtError> {
    assert_eq!(rln_neg(0), 0);
    assert_eq!(rln_neg(RLN_P61), 0);
    assert_eq!(rln_add(RLN_P61 - 1, 2), 1);
    assert_eq!(rln_mul(RLN_P61 - 1, RLN_P61 - 1), 1);

    let a0 = 0x1234_5678_9ABC_DEF0u64 % RLN_P61;
    let s1 = generate_rln_signal(a0, 44, b"first")?;
    let s2 = generate_rln_signal(a0, 44, b"second")?;
    let receipt = recover_secret_from_double_signal(s1, s2)?;
    assert_eq!(receipt.recovered_a0, a0);

    let mut bad_com = s1;
    bad_com.identity_commitment = (bad_com.identity_commitment + 1) % RLN_P61;
    assert_eq!(
        recover_secret_from_double_signal(bad_com, s2),
        Err(RlnDhtError::CommitmentVerificationFailed)
    );
    let mut bad_null_s1 = s1;
    let mut bad_null_s2 = s2;
    bad_null_s1.nullifier = (bad_null_s1.nullifier + 1) % RLN_P61;
    bad_null_s2.nullifier = bad_null_s1.nullifier;
    assert_eq!(
        recover_secret_from_double_signal(bad_null_s1, bad_null_s2),
        Err(RlnDhtError::CommitmentVerificationFailed)
    );
    Ok(())
}

#[test]
fn ct_pir_shard_digest_tampering_and_dpf_isolation() -> Result<(), LoraPirError> {
    let mut d = [0x9Au8; 32];
    assert!(pir_ct_eq_32(&d, &d));
    let mut d_alt = d;
    d_alt[0] ^= 1;
    assert!(!pir_ct_eq_32(&d, &d_alt));
    d[31] ^= 0x80;
    assert!(!pir_ct_eq_32(&d, &d_alt));

    let vals = [7u64; PIR_VECTOR_DIM];
    let shard = OpfsRagShard::new(42, vals)?;
    shard.verify_digest()?;
    let mut bad_dig = shard;
    bad_dig.digest[0] ^= 1;
    assert_eq!(bad_dig.verify_digest(), Err(LoraPirError::VerificationFailed));
    let mut bad_last = shard;
    bad_last.digest[31] ^= 1;
    assert_eq!(bad_last.verify_digest(), Err(LoraPirError::VerificationFailed));
    let mut bad_val = shard;
    bad_val.values[0] ^= 1;
    assert_eq!(bad_val.verify_digest(), Err(LoraPirError::VerificationFailed));
    let mut bad_id = shard;
    bad_id.shard_id += 1;
    assert_eq!(bad_id.verify_digest(), Err(LoraPirError::VerificationFailed));

    let bank = vec![
        OpfsRagShard::new(1, [1u64; PIR_VECTOR_DIM])?,
        OpfsRagShard::new(2, [2u64; PIR_VECTOR_DIM])?,
        OpfsRagShard::new(3, [3u64; PIR_VECTOR_DIM])?,
        OpfsRagShard::new(4, [4u64; PIR_VECTOR_DIM])?,
    ];
    let pair = generate_dpf_pir_query(2, 4, [1; 4], [2; 4])?;
    let r0 = eval_opfs_pir_shard_bank(&pair.key0, &bank)?;
    let r1 = eval_opfs_pir_shard_bank(&pair.key1, &bank)?;
    assert_eq!(combine_pir_responses(&r0, &r1)?, bank[2]);

    let cfg = LoraMpcConfig {
        in_dim: 16,
        out_dim: 8,
        rank: LORA_RANK,
        scale_q824: Q824_ONE / 2,
        learning_rate_q824: Q824_ONE / 4,
        max_l2_norm_sq_q824: (Q824_ONE as u128).pow(2),
    };
    let trits = vec![Trit::Zero; 8 * 16];
    let mut adapter = LoraAdapterState::new(cfg, &trits, vec![0; LORA_RANK * 16], vec![0; 8 * LORA_RANK])?;
    adapter.verify_base_integrity()?;
    adapter.frozen_base_digest[31] ^= 1;
    assert_eq!(adapter.verify_base_integrity(), Err(LoraPirError::BaseWeightDigestMismatch));
    Ok(())
}

#[test]
fn ct_pq_consensus_sig_and_loopix_crc_tag_checks() -> Result<(), PqSigMixnetError> {
    assert!(pq_sig_ct_eq(b"mldsa65", b"mldsa65"));
    assert!(!pq_sig_ct_eq(b"mldsa65", b"mldsa64"));
    assert!(!pq_sig_ct_eq(b"mldsa", b"mldsa65"));

    let sig: Vec<u8> = (0..SLHDSA128S_SIG_BYTES).map(|i| (i & 0xFF) as u8).collect();
    let mut frags = fragment_pq_signature_to_wire(900, 1, 3, ConsensusSignatureSuite::SlhDsa128sAnchor, &sig)?;
    let rebuilt = reassemble_pq_signature_from_wire(&frags, 900, 3, ConsensusSignatureSuite::SlhDsa128sAnchor)?;
    assert_eq!(rebuilt, sig);
    assert_eq!(
        reassemble_pq_signature_from_wire(&frags, 901, 3, ConsensusSignatureSuite::SlhDsa128sAnchor),
        Err(PqSigMixnetError::InvalidWireHeader)
    );
    frags[0][24] ^= 1;
    assert_eq!(
        reassemble_pq_signature_from_wire(&frags, 900, 3, ConsensusSignatureSuite::SlhDsa128sAnchor),
        Err(PqSigMixnetError::InvalidWireHeader)
    );

    let mut cell = encode_loopix_wire_frame(
        7,
        1,
        LoopixCellMeta {
            kind: LoopixPacketKind::RealPayload,
            hop_remaining: 3,
            delay_ms: 25,
            loop_probe_id: 0,
            body_len: 4,
        },
        b"ping",
        0x55,
    )?;
    assert_eq!(cell.len(), LOOPIX_FIXED_FRAME_BYTES);
    let _ = decode_loopix_wire_frame(&cell)?;
    cell[27] ^= 1;
    assert_eq!(decode_loopix_wire_frame(&cell), Err(PqSigMixnetError::InvalidWireHeader));
    Ok(())
}

#[test]
fn ct_lora_byzantine_clip_branchless_sign_and_isqrt_edges() -> Result<(), LoraPirError> {
    let mut perfect = [3 * Q824_ONE, -4 * Q824_ONE];
    let exact_cap = (5 * Q824_ONE as u128).pow(2);
    assert!(!byzantine_clip_l2_q824(&mut perfect, exact_cap)?);
    let tighter = (2 * Q824_ONE as u128).pow(2);
    assert!(byzantine_clip_l2_q824(&mut perfect, tighter)?);
    assert!(perfect[0] > 0 && perfect[1] < 0);
    assert!(compute_l2_norm_sq_q824(&perfect)? <= tighter);

    let mut zeros = [0i64; 4];
    assert!(!byzantine_clip_l2_q824(&mut zeros, 1)?);
    let mut extreme = [i64::MIN];
    assert!(byzantine_clip_l2_q824(&mut extreme, tighter)?);
    assert!(extreme[0] < 0);
    assert!(compute_l2_norm_sq_q824(&extreme)? <= tighter);
    assert_eq!(byzantine_clip_l2_q824(&mut zeros, 0), Err(LoraPirError::ZeroMaxNorm));
    Ok(())
}

#[test]
fn ct_nonlinear_spline_1rtt_mac_c0_c1_tamper_rejection() -> Result<(), MpcFssError> {
    let spec = SplineSpec::silu_preset();
    let mac_key = FssExt2::new(0x1111_2222_3333_4444, 0x5555_6666_7777_8888);
    let (k0, k1) = generate_spline_1rtt_keys(&spec, 500, mac_key, [1; 4], [2; 4])?;
    let x = 4_096u16;
    let x_hat = (x + 500) % DCF_DOMAIN_SIZE;
    let s0 = eval_spline_1rtt_local(&k0, x_hat)?;
    let s1 = eval_spline_1rtt_local(&k1, x_hat)?;
    assert_eq!(verify_and_open_spdz(s0, s1, mac_key)?, spec.eval_clear(x)?);

    let mut bad_val = s1;
    bad_val.value_share = fss_add(bad_val.value_share, 1);
    assert_eq!(verify_and_open_spdz(s0, bad_val, mac_key), Err(MpcFssError::SpdzMacVerificationFailed));
    let mut bad_c0 = s1;
    bad_c0.mac_share.c0 = fss_add(bad_c0.mac_share.c0, 1);
    assert_eq!(verify_and_open_spdz(s0, bad_c0, mac_key), Err(MpcFssError::SpdzMacVerificationFailed));
    let mut bad_c1 = s1;
    bad_c1.mac_share.c1 = fss_add(bad_c1.mac_share.c1, 1);
    assert_eq!(verify_and_open_spdz(s0, bad_c1, mac_key), Err(MpcFssError::SpdzMacVerificationFailed));
    Ok(())
}

#[test]
fn e2e_rln_slashing_blocks_dht_reentry_and_preserves_honest() -> Result<(), RlnDhtError> {
    let local = NodeId256([0x01; 32]);
    let mut dht = PqKademliaTable::new(local);
    let mut verifier = RlnEpochVerifier::new();
    let honest_com = rln_identity_commitment(111)?;
    let spam_com = rln_identity_commitment(222)?;
    dht.insert_or_touch(KadPeerEntry { node_id: NodeId256([0x81; 32]), rln_identity_commitment: honest_com, last_seen_epoch: 5, endpoint_hash: 1 })?;
    dht.insert_or_touch(KadPeerEntry { node_id: NodeId256([0x82; 32]), rln_identity_commitment: spam_com, last_seen_epoch: 5, endpoint_hash: 2 })?;
    let h5 = generate_rln_signal(111, 5, b"ok")?;
    assert_eq!(verifier.submit_signal(h5, &mut dht)?, RlnVerifyOutcome::AcceptedAnonymous);
    assert_eq!(verifier.submit_signal(h5, &mut dht)?, RlnVerifyOutcome::DuplicateReplayIgnored);
    let _ = verifier.submit_signal(generate_rln_signal(222, 5, b"a")?, &mut dht)?;
    assert!(matches!(verifier.submit_signal(generate_rln_signal(222, 5, b"b")?, &mut dht)?, RlnVerifyOutcome::SlashedSpammer(_)));
    assert_eq!(
        dht.insert_or_touch(KadPeerEntry { node_id: NodeId256([0x83; 32]), rln_identity_commitment: spam_com, last_seen_epoch: 6, endpoint_hash: 3 }),
        Err(RlnDhtError::PeerSlashed)
    );
    let closest = dht.find_alpha_closest(&local);
    assert_eq!(closest.len(), 1);
    assert_eq!(closest[0].rln_identity_commitment, honest_com);
    verifier.evict_old_epochs(6);
    assert!(dht.verify_bucket_invariants());
    Ok(())
}

#[test]
fn e2e_hybrid_kem_ratchet_forward_secrecy_and_sphinx_wire() -> Result<(), PqOnionError> {
    let init = HybridKemInitFrame {
        session_id: 0xABCD,
        epoch: 4,
        sender_node: 7,
        x25519_ephemeral_tag: [1, 2, 3, 4, 5, 6],
        mlkem768_ct: [0x5Au8; MLKEM768_CT_BYTES],
    };
    let mut frame = [0u8; MAX_WIRE_PAYLOAD];
    let n = init.encode(&mut frame)?;
    assert_eq!(HybridKemInitFrame::decode(&frame[..n])?, init);

    let mut tx_ratchet = ForwardSecureRatchet::from_hybrid_handshake(&[0x11; 32], &[0x22; 32], &[0x33; 32]);
    let mut rx_ratchet = ForwardSecureRatchet::from_hybrid_handshake(&[0x11; 32], &[0x22; 32], &[0x33; 32]);
    let k0 = tx_ratchet.step_ratchet(&[0x01; 32]);
    let k1 = tx_ratchet.step_ratchet(&[0x02; 32]);
    let k2 = tx_ratchet.step_ratchet(&[0x03; 32]);
    assert_eq!(k0, rx_ratchet.step_ratchet(&[0x01; 32]));
    assert_eq!(k1, rx_ratchet.step_ratchet(&[0x02; 32]));
    assert_eq!(k2, rx_ratchet.step_ratchet(&[0x03; 32]));
    assert_ne!(k0, k1);
    tx_ratchet.zeroize();
    rx_ratchet.zeroize();

    let hops = [
        SphinxHopSecret { next_hop_id: 1, flags: 0, shared_secret: k0 },
        SphinxHopSecret { next_hop_id: 2, flags: 0, shared_secret: k1 },
        SphinxHopSecret { next_hop_id: 3, flags: 1, shared_secret: k2 },
    ];
    let body = [0xEEu8; 72];
    let mut pkt = wrap_sphinx_3hop(0xABCD, 4, [0x44; 32], &hops, &body)?;
    for h in &hops {
        let _ = peel_sphinx_hop(&mut pkt, &h.shared_secret)?;
    }
    assert_eq!(pkt.body, body);
    Ok(())
}

#[test]
fn e2e_sab_cl17_cl24_all_8_lines_torn_read_matrix() -> Result<(), &'static str> {
    let mut sab = AlignedSab::new();
    ensure(unsafe { pm_sab_init(sab.as_mut_ptr(), SAB_TOTAL_BYTES) } == 1, "sab init")?;
    let mut magic_out = [0u8; 4];
    for cl_id in 17..=24u32 {
        let magic = cl17_24_expected_magic(cl_id).map_err(|_| "magic")?;
        let base = cl17_24_word_offset(cl_id).map_err(|_| "base")?;
        let mut payload = [0i32; 20];
        for (i, slot) in payload.iter_mut().enumerate() {
            *slot = (cl_id as i32) * 100 + (i as i32);
        }
        let line = SabCl17To24Line::new_with_checksum(magic, SAB_CL17_CL24_VERSION, payload);
        sab.write_cl_line(cl_id, &line)?;
        for flip_w in 0..=CL17_24_CHECKSUM_WORD_IDX {
            let orig = line.words[flip_w];
            sab.write_word_i32(base + flip_w, orig ^ 0x10);
            ensure(
                unsafe { pm_sab_cl17_cl24_probe(cl_id, 0, sab.as_ptr(), SAB_TOTAL_BYTES, magic_out.as_mut_ptr(), 4) } == -6,
                "torn word rejected",
            )?;
            sab.write_word_i32(base + flip_w, orig);
        }
        ensure(
            unsafe { pm_sab_cl17_cl24_probe(cl_id, 0, sab.as_ptr(), SAB_TOTAL_BYTES, magic_out.as_mut_ptr(), 4) } == base as i32,
            "restored line valid",
        )?;
    }
    Ok(())
}

#[test]
fn e2e_mla_q2_e8p_and_disagg_pool_failure_isolation() -> Result<(), &'static str> {
    for b in 0..=255u8 {
        let q = unpack_q2_quad(b);
        ensure(pack_q2_quad(q[0], q[1], q[2], q[3]) == b, "q2 bijection")?;
        ensure(is_e8_even_sum(decode_e8p_code(b)), "e8p even parity")?;
    }
    let mut router = DisaggregatedMeshRouter::new();
    router.register_node(PoolNode {
        node_id: 1,
        role: PoolRole::PrefillFiber,
        alive: true,
        used_pages: 0,
        max_pages: 4,
        bw_mbps: 1_000,
        rtt_ms: 5,
    });
    ensure(router.start_prefill(1, 5).is_err(), "over-capacity rejected")?;
    ensure(router.check_all_pool_invariants(), "invariants hold after reject")?;
    Ok(())
}

#[test]
fn e2e_latticefold_ajtai_linearity_and_norm_bound_1664() -> Result<(), &'static str> {
    let mat = AjtaiMatrix::expand_from_seed(&[0x3Cu8; 32]);
    let w1 = sample_ajtai_witness(1)?;
    let w2 = sample_ajtai_witness(2)?;
    let a = 17u16;
    let b = 29u16;
    let w_comb = AjtaiWitness::linear_comb(a, &w1, b, &w2).map_err(|_| "linear comb")?;
    let c1 = commit(&mat, &w1).map_err(|_| "c1")?;
    let c2 = commit(&mat, &w2).map_err(|_| "c2")?;
    let c_lhs = commit(&mat, &w_comb).map_err(|_| "c_lhs")?;
    let c_rhs = c1.scale(a).add(&c2.scale(b));
    ensure(c_lhs == c_rhs, "ajtai homomorphism")?;
    ensure(c_lhs.digest32() == c_rhs.digest32(), "ajtai digest eq")?;
    for v in 0..(RING_Q as u16) {
        ensure(linf_norm_centered(v) <= 1_664, "linf <= 1664")?;
        let d = decompose_coeff_base_b(v).map_err(|_| "decomp")?;
        ensure(recompose_coeff_base_b(d).map_err(|_| "recomp")? == v, "recomp eq")?;
    }
    Ok(())
}

#[test]
fn e2e_webgpu_prover_ntt_sizes_and_sumcheck_folding() -> Result<(), &'static str> {
    for &n in &[2usize, 8, 32, 128] {
        let orig: Vec<Fp61Ext2Limb32> = (0..n as u64).map(synth_limb_elem).collect();
        let mut buf = orig.clone();
        ntt_fp61_ext2_inplace(&mut buf, false).map_err(|_| "ntt fwd")?;
        ntt_fp61_ext2_inplace(&mut buf, true).map_err(|_| "ntt inv")?;
        ensure(buf == orig, "ntt size roundtrip")?;
    }
    let a: Vec<Fp61Ext2Limb32> = (0..16u64).map(synth_limb_elem).collect();
    let b: Vec<Fp61Ext2Limb32> = (100..116u64).map(synth_limb_elem).collect();
    let c: Vec<Fp61Ext2Limb32> = (200..216u64).map(synth_limb_elem).collect();
    let d: Vec<Fp61Ext2Limb32> = (300..316u64).map(synth_limb_elem).collect();
    let evals = sumcheck_deg4_round_eval(&a, &b, &c, &d).map_err(|_| "sc eval")?;
    let r = synth_limb_elem(777);
    let claimed_next = sumcheck_deg4_lagrange_eval(&evals, r);
    let af = sumcheck_deg4_fold_table(&a, r).map_err(|_| "af")?;
    let bf = sumcheck_deg4_fold_table(&b, r).map_err(|_| "bf")?;
    let cf = sumcheck_deg4_fold_table(&c, r).map_err(|_| "cf")?;
    let df = sumcheck_deg4_fold_table(&d, r).map_err(|_| "df")?;
    let mut sum = Fp61Ext2Limb32::zero();
    for i in 0..8 {
        sum = sum.add(af[i].mul(bf[i]).mul(cf[i].mul(df[i])));
    }
    ensure(sum == claimed_next, "sumcheck fold soundness")?;
    Ok(())
}

#[test]
fn e2e_tit_for_tat_conservation_under_mixed_churn_and_decay() -> Result<(), TitForTatError> {
    let mut ledger = TitForTatLedger::new(TitForTatConfig {
        max_credit_window: 500,
        max_debt_cap: 150,
        decay_bps: 1_000,
        min_reciprocity_bps: 8_000,
        throttle_floor_bps: 1_000,
    })?;
    for p in 1..=4u64 {
        ledger.register_peer(p)?;
    }
    let _ = ledger.record_verified_contribution(1, 700)?;
    let _ = ledger.request_compute_consumption(1, 300)?;
    let _ = ledger.request_compute_consumption(2, 150)?;
    assert_eq!(ledger.request_compute_consumption(2, 1), Err(TitForTatError::DebtCapExceeded));
    let _ = ledger.record_verified_contribution(2, 250)?;
    let _ = ledger.request_compute_consumption(3, 100)?;
    let _ = ledger.apply_epoch_decay()?;
    let _ = ledger.record_verified_contribution(4, 120)?;
    let _ = ledger.apply_epoch_decay()?;
    assert!(ledger.check_conservation_invariant());
    Ok(())
}

#[test]
fn adv_e2e_tit_for_tat_and_dcf_boundary_guards() -> Result<(), &'static str> {
    let mut ledger = TitForTatLedger::new(TitForTatConfig {
        max_credit_window: 100,
        max_debt_cap: 50,
        decay_bps: 10_000,
        min_reciprocity_bps: 8_000,
        throttle_floor_bps: 1_000,
    })
    .map_err(|_| "cfg")?;
    ledger.register_peer(1).map_err(|_| "reg")?;
    assert_eq!(
        ledger.register_peer(1),
        Err(TitForTatError::DuplicatePeer)
    );
    assert_eq!(
        ledger.request_compute_consumption(1, 51),
        Err(TitForTatError::DebtCapExceeded)
    );
    let _ = ledger.request_compute_consumption(1, 50).map_err(|_| "consume")?;
    let _ = ledger.apply_epoch_decay().map_err(|_| "decay")?;
    ensure(ledger.check_conservation_invariant(), "conservation after full decay")?;
    ensure(
        dcf_gen(DCF_DOMAIN_SIZE, 1, [1; 4], [2; 4]).is_err(),
        "dcf rejects alpha == domain_size",
    )?;
    ensure(
        dcf_gen(0, FSS_P61, [1; 4], [2; 4]).is_err(),
        "dcf rejects noncanonical beta == P61",
    )?;
    Ok(())
}
