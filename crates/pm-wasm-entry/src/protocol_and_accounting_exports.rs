use pm_abi::sab_ext_cl17_cl24::{
    CACHE_LINE_WORDS, CL17_24_CHECKSUM_WORD_IDX, SAB_CL17_CL24_VERSION, cl17_24_expected_magic,
    cl17_24_word_index, cl17_24_word_offset, fnv1a_words, verify_cl17_cl24_geometry,
};
use pm_eagle_disagg::disaggregated_pool_router::{DisaggregatedMeshRouter, PoolNode, PoolRole};
use pm_eagle_disagg::eagle3_tree_verifier::{
    compute_e_tree_q24, compute_p_eff_q24, evaluate_eagle3_speedup,
};
use pm_lattice_pcd::ajtai_ring_commit::{
    decompose_coeff_base_b, linf_norm_centered, mod_q_u32, recompose_coeff_base_b,
};
use pm_lora_pir_rag::lora_mpc_adapter::{byzantine_clip_l2_q824, compute_l2_norm_sq_q824};
use pm_lora_pir_rag::opfs_dpf_pir_rag::{eval_dpf_point_share, generate_dpf_pir_query};
use pm_mla_latent::mla_q2_compressor::{
    dequantize_q2_level, pack_q2_quad, unpack_q2_quad, verify_28_44x_exact_ratio,
};
use pm_mla_latent::sub1bit_e8p_codec::{
    decode_e8p_code, is_e8_even_sum, pack_e8p_u32, unpack_e8p_u32,
};
use pm_mpc_fss::dcf_comparison_tree::{DCF_DOMAIN_SIZE, dcf_eval, dcf_gen, fp61_add, fp61_sub};
use pm_pq_sig_mixnet::loopix_poisson_mix::{
    detect_trickle_attack, neg_ln_q24, sample_exponential_delay_ms,
};
use pm_pq_sig_mixnet::pq_consensus_sig::{
    encode_fips_pure_context_message, mldsa65_mont_reduce, verify_mldsa65_ntt_parameters,
};
use pm_rln_dht::pq_kademlia_table::{KadPeerEntry, NodeId256, PqKademliaTable};
use pm_rln_dht::zk_rln_nullifier::{
    RlnEpochVerifier, RlnVerifyOutcome, generate_rln_signal, rln_epoch_nullifier, rln_epoch_slope,
    rln_identity_commitment,
};
use pm_scheduler::tit_for_tat_accounting::{TitForTatConfig, TitForTatError, TitForTatLedger};
use pm_ternary_kv::megakernel_specializer::{plan_megakernel_tiling, xor_swizzle_col};
use pm_webgpu_prover::fp61_u32_limbs::{Fp61Ext2Limb32, Fp61Limb32};
use pm_webgpu_prover::gpu_ntt_sumcheck_plan::sumcheck_deg4_round_eval;

use crate::check_ptr_range;

const EXT2_QUAD_BYTES: usize = 16;
const SUMCHECK_MAX_TABLE_LEN: usize = 64;
const SUMCHECK_OUT_BYTES: usize = 5 * EXT2_QUAD_BYTES;
const LORA_CLIP_MAX_ELEMS: usize = 64;
const PQ_MAX_CTX_BYTES: usize = 255;
const PQ_MAX_MSG_BYTES: usize = 1_024;
const RLN_MAX_MSG_BYTES: usize = 256;
const DISAGG_MAX_PAGES: u32 = 64;
const DPF_MAX_SHARDS: u32 = 64;

#[inline]
fn read_u32_le(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([
        bytes[off],
        bytes[off + 1],
        bytes[off + 2],
        bytes[off + 3],
    ])
}

#[inline]
fn read_i64_le(bytes: &[u8], off: usize) -> i64 {
    i64::from_le_bytes([
        bytes[off],
        bytes[off + 1],
        bytes[off + 2],
        bytes[off + 3],
        bytes[off + 4],
        bytes[off + 5],
        bytes[off + 6],
        bytes[off + 7],
    ])
}

#[inline]
fn write_u32_le(dst: &mut [u8], off: usize, val: u32) {
    dst[off..off + 4].copy_from_slice(&val.to_le_bytes());
}

#[inline]
fn write_u64_le(dst: &mut [u8], off: usize, val: u64) {
    dst[off..off + 8].copy_from_slice(&val.to_le_bytes());
}

#[inline]
fn write_ext2_le(dst: &mut [u8], off: usize, val: Fp61Ext2Limb32) {
    let q = val.to_u32_quad();
    write_u32_le(dst, off, q[0]);
    write_u32_le(dst, off + 4, q[1]);
    write_u32_le(dst, off + 8, q[2]);
    write_u32_le(dst, off + 12, q[3]);
}

#[inline]
fn read_ext2_checked(src: &[u8], off: usize) -> Option<Fp61Ext2Limb32> {
    let q = [
        read_u32_le(src, off),
        read_u32_le(src, off + 4),
        read_u32_le(src, off + 8),
        read_u32_le(src, off + 12),
    ];
    let c0 = Fp61Limb32::from_u32_pair([q[0], q[1]]).ok()?;
    let c1 = Fp61Limb32::from_u32_pair([q[2], q[3]]).ok()?;
    let full = Fp61Ext2Limb32::from_u32_quad(q).ok()?;
    if full.c0 != c0 || full.c1 != c1 {
        return None;
    }
    Some(full)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_mla_q2_pack_verify(
    q0: u8,
    q1: u8,
    q2: u8,
    q3: u8,
    out_deq_sum: *mut u8,
    out_len: usize,
) -> i32 {
    if out_len < 4 || !check_ptr_range(out_deq_sum.addr(), 4) {
        return -1;
    }
    if q0 > 3 || q1 > 3 || q2 > 3 || q3 > 3 {
        return -2;
    }
    if !verify_28_44x_exact_ratio() {
        return -3;
    }
    let packed = pack_q2_quad(q0, q1, q2, q3);
    let unpacked = unpack_q2_quad(packed);
    if unpacked != [q0, q1, q2, q3] {
        return -4;
    }
    let deq_sum = dequantize_q2_level(unpacked[0])
        + dequantize_q2_level(unpacked[1])
        + dequantize_q2_level(unpacked[2])
        + dequantize_q2_level(unpacked[3]);
    let out_bytes = unsafe { core::slice::from_raw_parts_mut(out_deq_sum, 4) };
    out_bytes.copy_from_slice(&deq_sum.to_le_bytes());
    i32::from(packed)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_e8p_code_verify(
    c0: u8,
    c1: u8,
    c2: u8,
    c3: u8,
    out_packed: *mut u8,
    out_len: usize,
) -> i32 {
    if out_len < 4 || !check_ptr_range(out_packed.addr(), 4) {
        return -1;
    }
    let codes = [c0, c1, c2, c3];
    let mut i = 0usize;
    while i < 4 {
        let vec = decode_e8p_code(codes[i]);
        if !is_e8_even_sum(vec) {
            return -2;
        }
        i += 1;
    }
    let packed = pack_e8p_u32(codes);
    if unpack_e8p_u32(packed) != codes {
        return -3;
    }
    let out_bytes = unsafe { core::slice::from_raw_parts_mut(out_packed, 4) };
    out_bytes.copy_from_slice(&packed.to_le_bytes());
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_prover_fp61_ext2_limb_step(
    a_ptr: *const u8,
    b_ptr: *const u8,
    in_len: usize,
    op: u32,
    out_ptr: *mut u8,
    out_len: usize,
) -> i32 {
    if in_len < EXT2_QUAD_BYTES
        || out_len < EXT2_QUAD_BYTES
        || !check_ptr_range(a_ptr.addr(), EXT2_QUAD_BYTES)
        || !check_ptr_range(b_ptr.addr(), EXT2_QUAD_BYTES)
        || !check_ptr_range(out_ptr.addr(), EXT2_QUAD_BYTES)
    {
        return -1;
    }
    let a_bytes = unsafe { core::slice::from_raw_parts(a_ptr, EXT2_QUAD_BYTES) };
    let b_bytes = unsafe { core::slice::from_raw_parts(b_ptr, EXT2_QUAD_BYTES) };
    let Some(a) = read_ext2_checked(a_bytes, 0) else {
        return -2;
    };
    let Some(b) = read_ext2_checked(b_bytes, 0) else {
        return -2;
    };
    let res = match op {
        0 => a.add(b),
        1 => a.mul(b),
        _ => return -3,
    };
    if !res.c0.is_canonical() || !res.c1.is_canonical() {
        return -4;
    }
    let out_bytes = unsafe { core::slice::from_raw_parts_mut(out_ptr, EXT2_QUAD_BYTES) };
    write_ext2_le(out_bytes, 0, res);
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_prover_sumcheck_round_eval(
    tables_ptr: *const u8,
    tables_bytes: usize,
    table_len: u32,
    out_ptr: *mut u8,
    out_bytes: usize,
) -> i32 {
    if tables_ptr.is_null() || out_ptr.is_null() {
        return -1;
    }
    let len = table_len as usize;
    if !(2..=SUMCHECK_MAX_TABLE_LEN).contains(&len) || !len.is_multiple_of(2) {
        return -2;
    }
    let Some(table_stride) = len.checked_mul(EXT2_QUAD_BYTES) else {
        return -1;
    };
    let Some(needed_bytes) = table_stride.checked_mul(4) else {
        return -1;
    };
    if tables_bytes < needed_bytes
        || out_bytes < SUMCHECK_OUT_BYTES
        || !check_ptr_range(tables_ptr.addr(), needed_bytes)
        || !check_ptr_range(out_ptr.addr(), SUMCHECK_OUT_BYTES)
    {
        return -1;
    }
    let in_bytes = unsafe { core::slice::from_raw_parts(tables_ptr, needed_bytes) };
    let mut a = [Fp61Ext2Limb32::zero(); SUMCHECK_MAX_TABLE_LEN];
    let mut b = [Fp61Ext2Limb32::zero(); SUMCHECK_MAX_TABLE_LEN];
    let mut c = [Fp61Ext2Limb32::zero(); SUMCHECK_MAX_TABLE_LEN];
    let mut d = [Fp61Ext2Limb32::zero(); SUMCHECK_MAX_TABLE_LEN];
    let mut i = 0usize;
    while i < len {
        let off = i * EXT2_QUAD_BYTES;
        let Some(va) = read_ext2_checked(in_bytes, off) else {
            return -3;
        };
        let Some(vb) = read_ext2_checked(in_bytes, table_stride + off) else {
            return -3;
        };
        let Some(vc) = read_ext2_checked(in_bytes, 2 * table_stride + off) else {
            return -3;
        };
        let Some(vd) = read_ext2_checked(in_bytes, 3 * table_stride + off) else {
            return -3;
        };
        a[i] = va;
        b[i] = vb;
        c[i] = vc;
        d[i] = vd;
        i += 1;
    }
    let Ok(evals) = sumcheck_deg4_round_eval(&a[..len], &b[..len], &c[..len], &d[..len]) else {
        return -4;
    };
    let out_slice = unsafe { core::slice::from_raw_parts_mut(out_ptr, SUMCHECK_OUT_BYTES) };
    let mut k = 0usize;
    while k < 5 {
        write_ext2_le(out_slice, k * EXT2_QUAD_BYTES, evals[k]);
        k += 1;
    }
    5
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_eagle3_speedup_check(
    branches_m: u32,
    gamma: u32,
    alpha_q24: u32,
    cost_c_q24: u32,
    out_ptr: *mut u8,
    out_len: usize,
) -> i32 {
    if out_len < 12 || !check_ptr_range(out_ptr.addr(), 12) {
        return -1;
    }
    if branches_m == 0 || branches_m > 16 || gamma > 32 {
        return -2;
    }
    let Ok(p_eff) = compute_p_eff_q24(branches_m as usize, alpha_q24) else {
        return -2;
    };
    let e_tree = compute_e_tree_q24(p_eff, gamma as usize);
    let Ok(metrics) =
        evaluate_eagle3_speedup(branches_m as usize, gamma as usize, alpha_q24, cost_c_q24)
    else {
        return -2;
    };
    if metrics.p_eff_q24 != p_eff || metrics.e_tree_q24 != e_tree {
        return -3;
    }
    let out_bytes = unsafe { core::slice::from_raw_parts_mut(out_ptr, 12) };
    write_u32_le(out_bytes, 0, p_eff);
    write_u64_le(out_bytes, 4, e_tree);
    metrics.speedup_x100 as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_disagg_kv_handoff_validate(
    total_pages: u32,
    prefill_cap: u32,
    decode_cap: u32,
) -> i32 {
    if total_pages == 0 || total_pages > DISAGG_MAX_PAGES {
        return -1;
    }
    let mut router = DisaggregatedMeshRouter::new();
    router.register_node(PoolNode {
        node_id: 1,
        role: PoolRole::PrefillFiber,
        alive: true,
        used_pages: 0,
        max_pages: prefill_cap,
        bw_mbps: 1_000,
        rtt_ms: 5,
    });
    router.register_node(PoolNode {
        node_id: 2,
        role: PoolRole::DecodeEdge,
        alive: true,
        used_pages: 0,
        max_pages: decode_cap,
        bw_mbps: 500,
        rtt_ms: 2,
    });
    if router.start_prefill(1, total_pages).is_err() {
        return -2;
    }
    let mut p = 0u32;
    while p < total_pages {
        if router.record_prefill_page(1).is_err() {
            return -2;
        }
        p += 1;
    }
    if router.begin_handoff(1).is_err() {
        return -2;
    }
    let mut c = 0u32;
    while c < total_pages {
        if router.send_kv_chunk(1).is_err() || router.ack_kv_chunk(1).is_err() {
            return -2;
        }
        c += 1;
    }
    if router.commit_handoff(1).is_err() {
        return -2;
    }
    if router.check_all_pool_invariants() && router.total_pages_transferred == u64::from(total_pages)
    {
        1
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_mpc_fss_dpf_point_eval(
    target_idx: u32,
    probe_idx: u32,
    num_shards: u32,
    seed0_lo: u32,
    seed1_lo: u32,
) -> i32 {
    if num_shards == 0
        || num_shards > DPF_MAX_SHARDS
        || target_idx >= num_shards
        || probe_idx >= num_shards
    {
        return -1;
    }
    let seed0 = [seed0_lo, 0x504D_3432, 0x1111_2222, 0x3333_4444];
    let seed1 = [seed1_lo, 0x4450_4631, 0x5555_6666, 0x7777_8888];
    let Ok(pair) = generate_dpf_pir_query(target_idx as u16, num_shards as u16, seed0, seed1) else {
        return -2;
    };
    let Ok(s0) = eval_dpf_point_share(&pair.key0, probe_idx as u16) else {
        return -3;
    };
    let Ok(s1) = eval_dpf_point_share(&pair.key1, probe_idx as u16) else {
        return -3;
    };
    let reconstructed = fp61_add(s0, s1);
    let expected = if probe_idx == target_idx { 1u64 } else { 0u64 };
    if reconstructed != expected {
        return -4;
    }
    reconstructed as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_mpc_fss_dcf_eval(
    alpha: u32,
    beta_lo: u32,
    x_lo: u32,
    x_hi: u32,
    seed0_lo: u32,
    seed1_lo: u32,
) -> i32 {
    let dom = u32::from(DCF_DOMAIN_SIZE);
    if alpha >= dom || x_lo >= dom || x_hi >= dom || x_lo > x_hi {
        return -1;
    }
    let beta = u64::from(beta_lo);
    let seed0 = [seed0_lo, 0x4443_4630, 0x2468_ACE0, 0x1357_9BDF];
    let seed1 = [seed1_lo, 0x4443_4631, 0xFDB9_7531, 0x0ECA_8642];
    let Ok((k0, k1)) = dcf_gen(alpha as u16, beta, seed0, seed1) else {
        return -2;
    };
    let (Ok(lo0), Ok(lo1), Ok(hi0), Ok(hi1)) = (
        dcf_eval(&k0, x_lo as u16),
        dcf_eval(&k1, x_lo as u16),
        dcf_eval(&k0, x_hi as u16),
        dcf_eval(&k1, x_hi as u16),
    ) else {
        return -3;
    };
    let v_lo = fp61_add(lo0, lo1);
    let v_hi = fp61_add(hi0, hi1);
    let exp_lo = if x_lo < alpha { beta } else { 0 };
    let exp_hi = if x_hi < alpha { beta } else { 0 };
    if v_lo != exp_lo || v_hi != exp_hi {
        return -4;
    }
    let interval = fp61_sub(v_lo, v_hi);
    let in_interval = x_lo < alpha && alpha <= x_hi;
    let exp_interval = if in_interval { beta } else { 0 };
    if interval != exp_interval {
        return -4;
    }
    if in_interval { 1 } else { 0 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_pq_sig_envelope_verify(
    ctx_ptr: *const u8,
    ctx_len: usize,
    msg_ptr: *const u8,
    msg_len: usize,
    mont_a: i64,
    out_mont: *mut u8,
    out_len: usize,
) -> i32 {
    if out_len < 4 || !check_ptr_range(out_mont.addr(), 4) {
        return -1;
    }
    if ctx_len > PQ_MAX_CTX_BYTES || msg_len > PQ_MAX_MSG_BYTES {
        return -2;
    }
    if !check_ptr_range(ctx_ptr.addr(), ctx_len) || !check_ptr_range(msg_ptr.addr(), msg_len) {
        return -1;
    }
    if !verify_mldsa65_ntt_parameters() {
        return -3;
    }
    let reduced = mldsa65_mont_reduce(mont_a);
    let encoded_len = {
        let ctx = unsafe { core::slice::from_raw_parts(ctx_ptr, ctx_len) };
        let msg = unsafe { core::slice::from_raw_parts(msg_ptr, msg_len) };
        let Ok(encoded) = encode_fips_pure_context_message(ctx, msg) else {
            return -4;
        };
        if encoded.len() != 2 + ctx_len + msg_len
            || encoded[0] != 0x00
            || encoded[1] != ctx_len as u8
            || &encoded[2..2 + ctx_len] != ctx
            || &encoded[2 + ctx_len..] != msg
        {
            return -5;
        }
        encoded.len()
    };
    let out_bytes = unsafe { core::slice::from_raw_parts_mut(out_mont, 4) };
    out_bytes.copy_from_slice(&reduced.to_le_bytes());
    encoded_len as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_loopix_delay_verify(
    u_q24: u32,
    mu_q24: u32,
    loops_sent: u32,
    loops_returned: u32,
    min_return_pct: u32,
    out_ptr: *mut u8,
    out_len: usize,
) -> i32 {
    if out_len < 12 || !check_ptr_range(out_ptr.addr(), 12) {
        return -1;
    }
    let Ok(neg_ln) = neg_ln_q24(u_q24) else {
        return -2;
    };
    let Ok(delay_ms) = sample_exponential_delay_ms(u_q24, mu_q24, 1, 10_000) else {
        return -3;
    };
    let trickle = detect_trickle_attack(loops_sent, loops_returned, min_return_pct);
    let out_bytes = unsafe { core::slice::from_raw_parts_mut(out_ptr, 12) };
    write_u64_le(out_bytes, 0, neg_ln);
    write_u32_le(out_bytes, 8, delay_ms);
    if trickle { 1 } else { 0 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_rln_nullifier_check(
    secret_a0: u64,
    epoch: u64,
    msg1_ptr: *const u8,
    msg1_len: usize,
    msg2_ptr: *const u8,
    msg2_len: usize,
) -> i32 {
    if msg1_len > RLN_MAX_MSG_BYTES
        || msg2_len > RLN_MAX_MSG_BYTES
        || !check_ptr_range(msg1_ptr.addr(), msg1_len)
        || !check_ptr_range(msg2_ptr.addr(), msg2_len)
    {
        return -1;
    }
    let msg1 = unsafe { core::slice::from_raw_parts(msg1_ptr, msg1_len) };
    let msg2 = unsafe { core::slice::from_raw_parts(msg2_ptr, msg2_len) };
    let Ok(com) = rln_identity_commitment(secret_a0) else {
        return -2;
    };
    let Ok(slope) = rln_epoch_slope(secret_a0, epoch) else {
        return -2;
    };
    let expected_null = rln_epoch_nullifier(slope);
    let Ok(s1) = generate_rln_signal(secret_a0, epoch, msg1) else {
        return -2;
    };
    let Ok(s2) = generate_rln_signal(secret_a0, epoch, msg2) else {
        return -2;
    };
    if s1.identity_commitment != com
        || s2.identity_commitment != com
        || s1.nullifier != expected_null
        || s2.nullifier != expected_null
    {
        return -3;
    }
    let mut dht = PqKademliaTable::new(NodeId256([0x10u8; 32]));
    if dht
        .insert_or_touch(KadPeerEntry {
            node_id: NodeId256([0x20u8; 32]),
            rln_identity_commitment: com,
            last_seen_epoch: epoch,
            endpoint_hash: 1,
        })
        .is_err()
    {
        return -3;
    }
    let mut verifier = RlnEpochVerifier::new();
    match verifier.submit_signal(s1, &mut dht) {
        Ok(RlnVerifyOutcome::AcceptedAnonymous) => {}
        _ => return -3,
    }
    match verifier.submit_signal(s2, &mut dht) {
        Ok(RlnVerifyOutcome::AcceptedAnonymous) => 1,
        Ok(RlnVerifyOutcome::DuplicateReplayIgnored) => 2,
        Ok(RlnVerifyOutcome::SlashedSpammer(receipt)) => {
            if receipt.recovered_a0 == secret_a0
                && receipt.verified_commitment == com
                && dht.is_slashed(com)
            {
                3
            } else {
                -4
            }
        }
        Err(_) => -4,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_megakernel_tile_plan(
    head_dim: u32,
    tile_m: u32,
    tile_n: u32,
    tile_k: u32,
    row: u32,
    out_ptr: *mut u8,
    out_len: usize,
) -> i32 {
    if out_len < 12 || !check_ptr_range(out_ptr.addr(), 12) {
        return -1;
    }
    let Ok(plan) = plan_megakernel_tiling(head_dim, tile_m, tile_n, tile_k) else {
        return -2;
    };
    let swz = xor_swizzle_col(row, 0, tile_k);
    if xor_swizzle_col(row, swz, tile_k) != 0 {
        return -3;
    }
    let out_bytes = unsafe { core::slice::from_raw_parts_mut(out_ptr, 12) };
    write_u32_le(out_bytes, 0, plan.shmem_bytes);
    write_u32_le(out_bytes, 4, plan.launch_reduction_bps);
    write_u32_le(out_bytes, 8, swz);
    plan.workgroup_size as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_latticefold_ajtai_digest(
    raw_val: u32,
    out_ptr: *mut u8,
    out_len: usize,
) -> i32 {
    if out_len < 8 || !check_ptr_range(out_ptr.addr(), 8) {
        return -1;
    }
    let c = mod_q_u32(raw_val);
    let Ok(digits) = decompose_coeff_base_b(c) else {
        return -2;
    };
    let Ok(rebuilt) = recompose_coeff_base_b(digits) else {
        return -3;
    };
    if rebuilt != c {
        return -4;
    }
    let norm = linf_norm_centered(c);
    let out_bytes = unsafe { core::slice::from_raw_parts_mut(out_ptr, 8) };
    out_bytes[0..2].copy_from_slice(&digits[0].to_le_bytes());
    out_bytes[2..4].copy_from_slice(&digits[1].to_le_bytes());
    out_bytes[4..6].copy_from_slice(&digits[2].to_le_bytes());
    out_bytes[6..8].copy_from_slice(&norm.to_le_bytes());
    i32::from(c)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_lora_byzantine_clip_check(
    grads_ptr: *mut u8,
    grads_bytes: usize,
    elem_count: usize,
    max_norm_sq_lo: u64,
    max_norm_sq_hi: u64,
) -> i32 {
    if grads_ptr.is_null() {
        return -1;
    }
    if elem_count == 0 || elem_count > LORA_CLIP_MAX_ELEMS {
        return -2;
    }
    let Some(needed_bytes) = elem_count.checked_mul(8) else {
        return -1;
    };
    if !check_ptr_range(grads_ptr.addr(), grads_bytes) || grads_bytes < needed_bytes {
        return -1;
    }
    let max_l2_norm_sq = u128::from(max_norm_sq_lo) | (u128::from(max_norm_sq_hi) << 64);
    let raw = unsafe { core::slice::from_raw_parts_mut(grads_ptr, needed_bytes) };
    let mut buf = [0i64; LORA_CLIP_MAX_ELEMS];
    let mut i = 0usize;
    while i < elem_count {
        buf[i] = read_i64_le(raw, i * 8);
        i += 1;
    }
    let Ok(before_sq) = compute_l2_norm_sq_q824(&buf[..elem_count]) else {
        return -3;
    };
    let Ok(clipped) = byzantine_clip_l2_q824(&mut buf[..elem_count], max_l2_norm_sq) else {
        return -4;
    };
    let Ok(after_sq) = compute_l2_norm_sq_q824(&buf[..elem_count]) else {
        return -3;
    };
    if after_sq > max_l2_norm_sq || after_sq > before_sq {
        return -5;
    }
    let mut j = 0usize;
    while j < elem_count {
        let off = j * 8;
        raw[off..off + 8].copy_from_slice(&buf[j].to_le_bytes());
        j += 1;
    }
    if clipped { 1 } else { 0 }
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_tit_for_tat_credit_step(
    peer_id: u64,
    contribution: u64,
    consumption: u64,
    max_credit_window: u64,
    max_debt_cap: u64,
) -> i32 {
    let cfg = TitForTatConfig {
        max_credit_window,
        max_debt_cap,
        decay_bps: 500,
        min_reciprocity_bps: 8_000,
        throttle_floor_bps: 1_000,
    };
    let Ok(mut ledger) = TitForTatLedger::new(cfg) else {
        return -1;
    };
    if ledger.register_peer(peer_id).is_err() {
        return -2;
    }
    if contribution > 0 && ledger.record_verified_contribution(peer_id, contribution).is_err() {
        return -3;
    }
    if consumption > 0 {
        match ledger.request_compute_consumption(peer_id, consumption) {
            Ok(_) => {}
            Err(TitForTatError::DebtCapExceeded) => {
                if !ledger.check_conservation_invariant() {
                    return -6;
                }
                return -4;
            }
            Err(_) => return -5,
        }
    }
    if !ledger.check_conservation_invariant() {
        return -6;
    }
    let Ok(throttle) = ledger.throttle_bps(peer_id) else {
        return -7;
    };
    throttle as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_sab_cl17_cl24_probe(
    cl_id: u32,
    field_idx: u32,
    sab_ptr: *const u8,
    sab_len: usize,
    out_magic_ptr: *mut u8,
    out_len: usize,
) -> i32 {
    if out_len < 4 || !check_ptr_range(out_magic_ptr.addr(), 4) {
        return -1;
    }
    if !verify_cl17_cl24_geometry() {
        return -2;
    }
    let Ok(magic) = cl17_24_expected_magic(cl_id) else {
        return -3;
    };
    let Ok(base_word) = cl17_24_word_offset(cl_id) else {
        return -3;
    };
    let Ok(word_idx) = cl17_24_word_index(cl_id, field_idx as usize) else {
        return -4;
    };
    if sab_ptr.is_null() {
        if sab_len != 0 {
            return -5;
        }
    } else {
        let Some(end_word) = base_word.checked_add(CACHE_LINE_WORDS) else {
            return -5;
        };
        let Some(needed_bytes) = end_word.checked_mul(4) else {
            return -5;
        };
        let Some(base_byte) = base_word.checked_mul(4) else {
            return -5;
        };
        if !check_ptr_range(sab_ptr.addr(), sab_len) || sab_len < needed_bytes {
            return -5;
        }
        let mut line_words = [0i32; CACHE_LINE_WORDS];
        {
            let sab_slice = unsafe { core::slice::from_raw_parts(sab_ptr, needed_bytes) };
            let mut w = 0usize;
            while w < CACHE_LINE_WORDS {
                line_words[w] = read_u32_le(sab_slice, base_byte + w * 4) as i32;
                w += 1;
            }
        }
        let obs_magic = line_words[0] as u32;
        let obs_ver = line_words[1] as u32;
        if obs_magic != magic || obs_ver != SAB_CL17_CL24_VERSION {
            return -6;
        }
        let expected_sum = fnv1a_words(&line_words[0..CL17_24_CHECKSUM_WORD_IDX]);
        let obs_sum = line_words[CL17_24_CHECKSUM_WORD_IDX] as u32;
        if obs_sum != expected_sum {
            return -6;
        }
    }
    let out_bytes = unsafe { core::slice::from_raw_parts_mut(out_magic_ptr, 4) };
    write_u32_le(out_bytes, 0, magic);
    word_idx as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use pm_abi::sab_ext_cl17_cl24::{SAB_CL17_MAGIC, SabCl17To24Line, write_cl17_24_line};
    use pm_eagle_disagg::eagle3_tree_verifier::{
        EAGLE3_ALPHA_Q24, EAGLE3_BRANCHES_M, EAGLE3_COST_C_Q24, EAGLE3_GAMMA,
        EAGLE3_TARGET_SPEEDUP_X100,
    };
    use pm_lora_pir_rag::Q824_ONE;
    use pm_pq_sig_mixnet::loopix_poisson_mix::Q24_ONE;
    use pm_pq_sig_mixnet::pq_consensus_sig::MLDSA65_Q;
    use pm_rln_dht::zk_rln_nullifier::P61;

    fn ensure(cond: bool, msg: &'static str) -> Result<(), &'static str> {
        if cond { Ok(()) } else { Err(msg) }
    }

    #[test]
    fn test_mla_and_e8p_exports_valid_and_bounds() -> Result<(), &'static str> {
        let mut out = [0u8; 4];
        let packed = unsafe { pm_mla_q2_pack_verify(0, 1, 2, 3, out.as_mut_ptr(), 4) };
        ensure(packed == 0b11_10_01_00, "mla q2 pack mismatch")?;
        ensure(i32::from_le_bytes(out) == 0, "mla q2 deq sum mismatch")?;
        ensure(
            unsafe { pm_mla_q2_pack_verify(0, 1, 2, 3, core::ptr::null_mut(), 4) } == -1,
            "mla null rejected",
        )?;
        ensure(
            unsafe { pm_mla_q2_pack_verify(0, 1, 2, 3, out.as_mut_ptr(), 3) } == -1,
            "mla short out rejected",
        )?;
        ensure(
            unsafe { pm_mla_q2_pack_verify(4, 0, 0, 0, out.as_mut_ptr(), 4) } == -2,
            "mla range rejected",
        )?;

        let mut e8_out = [0u8; 4];
        ensure(
            unsafe { pm_e8p_code_verify(0, 128, 240, 241, e8_out.as_mut_ptr(), 4) } == 1,
            "e8p valid",
        )?;
        ensure(u32::from_le_bytes(e8_out) == u32::from_le_bytes([0, 128, 240, 241]), "e8p bytes")?;
        ensure(
            unsafe { pm_e8p_code_verify(0, 1, 2, 3, core::ptr::null_mut(), 4) } == -1,
            "e8p null rejected",
        )?;
        ensure(
            unsafe { pm_e8p_code_verify(0, 1, 2, 3, e8_out.as_mut_ptr(), 2) } == -1,
            "e8p short out rejected",
        )?;
        Ok(())
    }

    #[test]
    fn test_webgpu_prover_exports_valid_and_bounds() -> Result<(), &'static str> {
        let mut a = [0u8; 16];
        let mut b = [0u8; 16];
        let mut out = [0u8; 16];
        write_ext2_le(
            &mut a,
            0,
            Fp61Ext2Limb32 {
                c0: Fp61Limb32::from_u32_small(3),
                c1: Fp61Limb32::from_u32_small(4),
            },
        );
        write_ext2_le(
            &mut b,
            0,
            Fp61Ext2Limb32 {
                c0: Fp61Limb32::from_u32_small(5),
                c1: Fp61Limb32::from_u32_small(6),
            },
        );
        ensure(
            unsafe {
                pm_prover_fp61_ext2_limb_step(a.as_ptr(), b.as_ptr(), 16, 0, out.as_mut_ptr(), 16)
            } == 1,
            "fp61 add ok",
        )?;
        let sum = read_ext2_checked(&out, 0).ok_or("fp61 add decode")?;
        ensure(sum.c0.to_u64() == 8 && sum.c1.to_u64() == 10, "fp61 add val")?;
        ensure(
            unsafe {
                pm_prover_fp61_ext2_limb_step(a.as_ptr(), b.as_ptr(), 16, 1, out.as_mut_ptr(), 16)
            } == 1,
            "fp61 mul ok",
        )?;
        let prod = read_ext2_checked(&out, 0).ok_or("fp61 mul decode")?;
        ensure(prod.c0.to_u64() == (1u64 << 61) - 10 && prod.c1.to_u64() == 38, "fp61 mul val")?;
        ensure(
            unsafe {
                pm_prover_fp61_ext2_limb_step(
                    core::ptr::null(),
                    b.as_ptr(),
                    16,
                    0,
                    out.as_mut_ptr(),
                    16,
                )
            } == -1,
            "fp61 null rejected",
        )?;
        ensure(
            unsafe {
                pm_prover_fp61_ext2_limb_step(a.as_ptr(), b.as_ptr(), 12, 0, out.as_mut_ptr(), 16)
            } == -1,
            "fp61 short in rejected",
        )?;

        let mut tables = [0u8; 4 * 2 * 16];
        let mut sc_out = [0u8; SUMCHECK_OUT_BYTES];
        let one = Fp61Ext2Limb32::one();
        let two = Fp61Ext2Limb32::from_fp61(Fp61Limb32::from_u32_small(2));
        for t in 0..4usize {
            write_ext2_le(&mut tables, t * 32, one);
            write_ext2_le(&mut tables, t * 32 + 16, two);
        }
        ensure(
            unsafe {
                pm_prover_sumcheck_round_eval(
                    tables.as_ptr(),
                    tables.len(),
                    2,
                    sc_out.as_mut_ptr(),
                    sc_out.len(),
                )
            } == 5,
            "sumcheck ok",
        )?;
        let e0 = read_ext2_checked(&sc_out, 0).ok_or("sumcheck e0")?;
        let e1 = read_ext2_checked(&sc_out, 16).ok_or("sumcheck e1")?;
        ensure(e0.c0.to_u64() == 1 && e1.c0.to_u64() == 16, "sumcheck vals")?;
        ensure(
            unsafe {
                pm_prover_sumcheck_round_eval(
                    core::ptr::null(),
                    tables.len(),
                    2,
                    sc_out.as_mut_ptr(),
                    sc_out.len(),
                )
            } == -1,
            "sumcheck null rejected",
        )?;
        ensure(
            unsafe {
                pm_prover_sumcheck_round_eval(
                    tables.as_ptr(),
                    tables.len() - 1,
                    2,
                    sc_out.as_mut_ptr(),
                    sc_out.len(),
                )
            } == -1,
            "sumcheck short in rejected",
        )?;
        ensure(
            unsafe {
                pm_prover_sumcheck_round_eval(
                    tables.as_ptr(),
                    tables.len(),
                    3,
                    sc_out.as_mut_ptr(),
                    sc_out.len(),
                )
            } == -2,
            "sumcheck odd rejected",
        )?;
        Ok(())
    }

    #[test]
    fn test_eagle3_and_disagg_exports_valid_and_bounds() -> Result<(), &'static str> {
        let mut out = [0u8; 12];
        let sp = unsafe {
            pm_eagle3_speedup_check(
                EAGLE3_BRANCHES_M as u32,
                EAGLE3_GAMMA as u32,
                EAGLE3_ALPHA_Q24,
                EAGLE3_COST_C_Q24,
                out.as_mut_ptr(),
                12,
            )
        };
        ensure(sp == EAGLE3_TARGET_SPEEDUP_X100 as i32, "eagle3 speedup")?;
        ensure(read_u32_le(&out, 0) == 16_766_221, "eagle3 p_eff")?;
        ensure(
            unsafe {
                pm_eagle3_speedup_check(4, 6, EAGLE3_ALPHA_Q24, EAGLE3_COST_C_Q24, core::ptr::null_mut(), 12)
            } == -1,
            "eagle3 null rejected",
        )?;
        ensure(
            unsafe {
                pm_eagle3_speedup_check(4, 6, EAGLE3_ALPHA_Q24, EAGLE3_COST_C_Q24, out.as_mut_ptr(), 8)
            } == -1,
            "eagle3 short rejected",
        )?;

        ensure(pm_disagg_kv_handoff_validate(4, 8, 8) == 1, "disagg valid")?;
        ensure(pm_disagg_kv_handoff_validate(0, 8, 8) == -1, "disagg zero rejected")?;
        ensure(pm_disagg_kv_handoff_validate(8, 2, 8) == -2, "disagg cap rejected")?;
        Ok(())
    }

    #[test]
    fn test_mpc_fss_exports_valid_and_bounds() -> Result<(), &'static str> {
        ensure(pm_mpc_fss_dpf_point_eval(7, 7, 16, 11, 22) == 1, "dpf on target")?;
        ensure(pm_mpc_fss_dpf_point_eval(7, 3, 16, 11, 22) == 0, "dpf off target")?;
        ensure(pm_mpc_fss_dpf_point_eval(16, 3, 16, 11, 22) == -1, "dpf oob rejected")?;

        ensure(pm_mpc_fss_dcf_eval(100, 77, 50, 100, 3, 4) == 1, "dcf in interval")?;
        ensure(pm_mpc_fss_dcf_eval(100, 77, 100, 200, 3, 4) == 0, "dcf out interval")?;
        ensure(pm_mpc_fss_dcf_eval(100, 77, 200, 50, 3, 4) == -1, "dcf bad range")?;
        Ok(())
    }

    #[test]
    fn test_pq_sig_and_loopix_exports_valid_and_bounds() -> Result<(), &'static str> {
        let ctx = b"pm-ctx";
        let msg = b"consensus-vote";
        let mut mont_out = [0u8; 4];
        let enc_len = unsafe {
            pm_pq_sig_envelope_verify(
                ctx.as_ptr(),
                ctx.len(),
                msg.as_ptr(),
                msg.len(),
                (MLDSA65_Q as i64) * 123,
                mont_out.as_mut_ptr(),
                4,
            )
        };
        ensure(enc_len == (2 + ctx.len() + msg.len()) as i32, "pq enc len")?;
        ensure(
            unsafe {
                pm_pq_sig_envelope_verify(
                    core::ptr::null(),
                    ctx.len(),
                    msg.as_ptr(),
                    msg.len(),
                    0,
                    mont_out.as_mut_ptr(),
                    4,
                )
            } == -1,
            "pq null ctx rejected",
        )?;
        ensure(
            unsafe {
                pm_pq_sig_envelope_verify(
                    ctx.as_ptr(),
                    ctx.len(),
                    msg.as_ptr(),
                    msg.len(),
                    0,
                    mont_out.as_mut_ptr(),
                    2,
                )
            } == -1,
            "pq short out rejected",
        )?;

        let mut mix_out = [0u8; 12];
        ensure(
            unsafe {
                pm_loopix_delay_verify(
                    Q24_ONE / 2,
                    Q24_ONE * 10,
                    20,
                    19,
                    80,
                    mix_out.as_mut_ptr(),
                    12,
                )
            } == 0,
            "loopix healthy",
        )?;
        ensure(
            unsafe {
                pm_loopix_delay_verify(
                    Q24_ONE / 2,
                    Q24_ONE * 10,
                    20,
                    5,
                    80,
                    mix_out.as_mut_ptr(),
                    12,
                )
            } == 1,
            "loopix trickle detected",
        )?;
        ensure(
            unsafe {
                pm_loopix_delay_verify(
                    Q24_ONE / 2,
                    Q24_ONE * 10,
                    20,
                    5,
                    80,
                    core::ptr::null_mut(),
                    12,
                )
            } == -1,
            "loopix null rejected",
        )?;
        Ok(())
    }

    #[test]
    fn test_rln_megakernel_latticefold_exports_valid_and_bounds() -> Result<(), &'static str> {
        let a0 = 0x0A1B_2C3D_4E5F_6071 % P61;
        let m1 = b"alpha-msg";
        let m2 = b"beta-msg";
        ensure(
            unsafe { pm_rln_nullifier_check(a0, 1, m1.as_ptr(), m1.len(), m1.as_ptr(), m1.len()) }
                == 2,
            "rln replay",
        )?;
        ensure(
            unsafe { pm_rln_nullifier_check(a0, 1, m1.as_ptr(), m1.len(), m2.as_ptr(), m2.len()) }
                == 3,
            "rln slash",
        )?;
        ensure(
            unsafe { pm_rln_nullifier_check(a0, 1, core::ptr::null(), 1, m2.as_ptr(), m2.len()) }
                == -1,
            "rln null rejected",
        )?;
        ensure(
            unsafe { pm_rln_nullifier_check(0, 1, m1.as_ptr(), m1.len(), m2.as_ptr(), m2.len()) }
                == -2,
            "rln zero secret rejected",
        )?;

        let mut mk_out = [0u8; 12];
        ensure(
            unsafe { pm_megakernel_tile_plan(128, 16, 16, 32, 3, mk_out.as_mut_ptr(), 12) }
                == 128,
            "megakernel wg size",
        )?;
        ensure(read_u32_le(&mk_out, 4) == 8_000, "megakernel reduction bps")?;
        ensure(
            unsafe { pm_megakernel_tile_plan(128, 16, 16, 32, 3, core::ptr::null_mut(), 12) }
                == -1,
            "megakernel null rejected",
        )?;
        ensure(
            unsafe { pm_megakernel_tile_plan(128, 16, 16, 32, 3, mk_out.as_mut_ptr(), 4) }
                == -1,
            "megakernel short rejected",
        )?;

        let mut lat_out = [0u8; 8];
        let coeff = unsafe { pm_latticefold_ajtai_digest(3_330, lat_out.as_mut_ptr(), 8) };
        ensure(coeff == 1, "ajtai mod q")?;
        ensure(
            unsafe { pm_latticefold_ajtai_digest(3_330, core::ptr::null_mut(), 8) } == -1,
            "ajtai null rejected",
        )?;
        ensure(
            unsafe { pm_latticefold_ajtai_digest(3_330, lat_out.as_mut_ptr(), 4) } == -1,
            "ajtai short rejected",
        )?;
        Ok(())
    }

    #[test]
    fn test_lora_tft_sab_exports_valid_and_bounds() -> Result<(), &'static str> {
        let max_sq = (Q824_ONE as u128).pow(2);
        let mut grad_bytes = [0u8; 32];
        let vals = [Q824_ONE * 10, -Q824_ONE * 8, Q824_ONE * 6, 0i64];
        for (i, &v) in vals.iter().enumerate() {
            grad_bytes[i * 8..(i + 1) * 8].copy_from_slice(&v.to_le_bytes());
        }
        ensure(
            unsafe {
                pm_lora_byzantine_clip_check(
                    grad_bytes.as_mut_ptr(),
                    grad_bytes.len(),
                    4,
                    max_sq as u64,
                    (max_sq >> 64) as u64,
                )
            } == 1,
            "lora clipped",
        )?;
        ensure(
            unsafe {
                pm_lora_byzantine_clip_check(
                    core::ptr::null_mut(),
                    32,
                    4,
                    max_sq as u64,
                    (max_sq >> 64) as u64,
                )
            } == -1,
            "lora null rejected",
        )?;
        ensure(
            unsafe {
                pm_lora_byzantine_clip_check(
                    grad_bytes.as_mut_ptr(),
                    16,
                    4,
                    max_sq as u64,
                    (max_sq >> 64) as u64,
                )
            } == -1,
            "lora short rejected",
        )?;

        ensure(pm_tit_for_tat_credit_step(1, 500, 400, 1_000, 200) == 10_000, "tft full")?;
        ensure(pm_tit_for_tat_credit_step(2, 0, 500, 1_000, 200) == -4, "tft debt cap")?;
        ensure(pm_tit_for_tat_credit_step(3, 100, 100, 0, 200) == -1, "tft bad cfg")?;

        let mut sab_words = [0i32; 800];
        let line = SabCl17To24Line::new_with_checksum(SAB_CL17_MAGIC, SAB_CL17_CL24_VERSION, [7i32; 20]);
        write_cl17_24_line(&mut sab_words, 17, &line).map_err(|_| "write cl17")?;
        let mut sab_bytes = [0u8; 800 * 4];
        for (i, &w) in sab_words.iter().enumerate() {
            sab_bytes[i * 4..(i + 1) * 4].copy_from_slice(&w.to_le_bytes());
        }
        let mut magic_out = [0u8; 4];
        ensure(
            unsafe {
                pm_sab_cl17_cl24_probe(
                    17,
                    2,
                    sab_bytes.as_ptr(),
                    sab_bytes.len(),
                    magic_out.as_mut_ptr(),
                    4,
                )
            } == 546,
            "sab cl17 probe ok",
        )?;
        ensure(read_u32_le(&magic_out, 0) == SAB_CL17_MAGIC, "sab cl17 magic")?;
        ensure(
            unsafe {
                pm_sab_cl17_cl24_probe(17, 0, core::ptr::null(), 0, magic_out.as_mut_ptr(), 4)
            } == 544,
            "sab cl17 null-optional ok",
        )?;
        ensure(
            unsafe {
                pm_sab_cl17_cl24_probe(17, 0, core::ptr::null(), 64, magic_out.as_mut_ptr(), 4)
            } == -5,
            "sab null with nonzero len rejected",
        )?;
        ensure(
            unsafe {
                pm_sab_cl17_cl24_probe(17, 0, sab_bytes.as_ptr(), 100, magic_out.as_mut_ptr(), 4)
            } == -5,
            "sab short buf rejected",
        )?;
        ensure(
            unsafe {
                pm_sab_cl17_cl24_probe(
                    17,
                    0,
                    sab_bytes.as_ptr(),
                    sab_bytes.len(),
                    core::ptr::null_mut(),
                    4,
                )
            } == -1,
            "sab null out rejected",
        )?;
        sab_bytes[544 * 4] ^= 0xFF;
        ensure(
            unsafe {
                pm_sab_cl17_cl24_probe(
                    17,
                    0,
                    sab_bytes.as_ptr(),
                    sab_bytes.len(),
                    magic_out.as_mut_ptr(),
                    4,
                )
            } == -6,
            "sab corrupt magic rejected",
        )?;
        Ok(())
    }

    #[test]
    fn prop_protocol_accounting_exports_adversarial_c_abi_bounds() {
        let mut out16 = [0u8; 16];
        let mut out80 = [0u8; SUMCHECK_OUT_BYTES];
        assert_eq!(unsafe { pm_mla_q2_pack_verify(255, 255, 255, 255, core::ptr::null_mut(), 0) }, -1);
        assert_eq!(unsafe { pm_mla_q2_pack_verify(255, 0, 0, 0, out16.as_mut_ptr(), usize::MAX) }, -2);
        assert_eq!(unsafe { pm_e8p_code_verify(255, 255, 255, 255, core::ptr::null_mut(), 0) }, -1);
        let _ = unsafe { pm_e8p_code_verify(255, 255, 255, 255, out16.as_mut_ptr(), 4) };

        assert_eq!(unsafe { pm_prover_fp61_ext2_limb_step(core::ptr::null(), core::ptr::null(), 0, u32::MAX, core::ptr::null_mut(), 0) }, -1);
        let zero16 = [0u8; 16];
        assert_eq!(unsafe { pm_prover_fp61_ext2_limb_step(zero16.as_ptr(), zero16.as_ptr(), 16, u32::MAX, out16.as_mut_ptr(), 16) }, -3);
        let noncan = [0xFFu8; 16];
        assert_eq!(unsafe { pm_prover_fp61_ext2_limb_step(noncan.as_ptr(), out16.as_ptr(), 16, 0, out16.as_mut_ptr(), 16) }, -2);

        assert_eq!(unsafe { pm_prover_sumcheck_round_eval(core::ptr::null(), usize::MAX, u32::MAX, core::ptr::null_mut(), usize::MAX) }, -1);
        assert_eq!(unsafe { pm_prover_sumcheck_round_eval(out80.as_ptr(), usize::MAX, u32::MAX, out80.as_mut_ptr(), usize::MAX) }, -2);
        assert_eq!(unsafe { pm_prover_sumcheck_round_eval(out80.as_ptr(), 0, 2, out80.as_mut_ptr(), 0) }, -1);

        assert_eq!(unsafe { pm_eagle3_speedup_check(0, u32::MAX, u32::MAX, u32::MAX, core::ptr::null_mut(), 0) }, -1);
        assert_eq!(unsafe { pm_eagle3_speedup_check(0, u32::MAX, u32::MAX, u32::MAX, out16.as_mut_ptr(), 12) }, -2);
        assert_eq!(pm_disagg_kv_handoff_validate(0, 0, 0), -1);
        assert_eq!(pm_disagg_kv_handoff_validate(u32::MAX, u32::MAX, u32::MAX), -1);

        assert_eq!(pm_mpc_fss_dpf_point_eval(u32::MAX, u32::MAX, u32::MAX, 0, 0), -1);
        assert_eq!(pm_mpc_fss_dpf_point_eval(0, 0, 0, 0, 0), -1);
        assert_eq!(pm_mpc_fss_dcf_eval(u32::MAX, u32::MAX, u32::MAX, u32::MAX, 0, 0), -1);

        let ctx = b"c";
        let msg = b"m";
        assert_eq!(unsafe { pm_pq_sig_envelope_verify(core::ptr::null(), 0, core::ptr::null(), 0, i64::MIN, core::ptr::null_mut(), 0) }, -1);
        assert_eq!(unsafe { pm_pq_sig_envelope_verify(ctx.as_ptr(), usize::MAX, msg.as_ptr(), usize::MAX, i64::MIN, out16.as_mut_ptr(), 4) }, -2);
        assert!(unsafe { pm_pq_sig_envelope_verify(ctx.as_ptr(), ctx.len(), msg.as_ptr(), msg.len(), i64::MIN + 1, out16.as_mut_ptr(), 4) } > 0);
        assert!(unsafe { pm_pq_sig_envelope_verify(ctx.as_ptr(), ctx.len(), msg.as_ptr(), msg.len(), i64::MAX, out16.as_mut_ptr(), 4) } > 0);

        assert_eq!(unsafe { pm_loopix_delay_verify(0, 0, u32::MAX, u32::MAX, u32::MAX, core::ptr::null_mut(), 0) }, -1);
        assert_eq!(unsafe { pm_loopix_delay_verify(0, 0, u32::MAX, u32::MAX, u32::MAX, out16.as_mut_ptr(), 12) }, -2);
        assert_eq!(unsafe { pm_loopix_delay_verify(1, 0, 0, 0, 0, out16.as_mut_ptr(), 12) }, -3);

        assert_eq!(unsafe { pm_rln_nullifier_check(0, u64::MAX, core::ptr::null(), 0, core::ptr::null(), 0) }, -1);
        assert_eq!(unsafe { pm_rln_nullifier_check(0, u64::MAX, ctx.as_ptr(), usize::MAX, msg.as_ptr(), usize::MAX) }, -1);
        assert_eq!(unsafe { pm_rln_nullifier_check(u64::MAX, u64::MAX, ctx.as_ptr(), ctx.len(), msg.as_ptr(), msg.len()) }, -2);

        assert_eq!(unsafe { pm_megakernel_tile_plan(0, 0, 0, 0, 0, core::ptr::null_mut(), 0) }, -1);
        assert_eq!(unsafe { pm_megakernel_tile_plan(u32::MAX, u32::MAX, u32::MAX, u32::MAX, u32::MAX, out16.as_mut_ptr(), 12) }, -2);
        assert_eq!(unsafe { pm_latticefold_ajtai_digest(u32::MAX, core::ptr::null_mut(), 0) }, -1);
        assert!(unsafe { pm_latticefold_ajtai_digest(u32::MAX, out16.as_mut_ptr(), 8) } >= 0);

        assert_eq!(unsafe { pm_lora_byzantine_clip_check(core::ptr::null_mut(), 0, 0, 0, 0) }, -1);
        assert_eq!(unsafe { pm_lora_byzantine_clip_check(out16.as_mut_ptr(), usize::MAX, usize::MAX, u64::MAX, u64::MAX) }, -2);
        assert_eq!(unsafe { pm_lora_byzantine_clip_check(out16.as_mut_ptr(), 8, 1, 0, 0) }, -4);

        let _ = pm_tit_for_tat_credit_step(u64::MAX, u64::MAX, u64::MAX, u64::MAX, u64::MAX);
        assert_eq!(pm_tit_for_tat_credit_step(0, 0, 0, 0, 0), -1);

        assert_eq!(unsafe { pm_sab_cl17_cl24_probe(u32::MAX, u32::MAX, core::ptr::null(), usize::MAX, core::ptr::null_mut(), 0) }, -1);
        assert_eq!(unsafe { pm_sab_cl17_cl24_probe(u32::MAX, 0, core::ptr::null(), 0, out16.as_mut_ptr(), 4) }, -3);
        assert_eq!(unsafe { pm_sab_cl17_cl24_probe(17, u32::MAX, core::ptr::null(), 0, out16.as_mut_ptr(), 4) }, -4);
        assert_eq!(unsafe { pm_sab_cl17_cl24_probe(17, 0, out16.as_ptr(), usize::MAX, out16.as_mut_ptr(), 4) }, -5);
    }
}
