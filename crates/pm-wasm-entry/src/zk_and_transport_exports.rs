use pm_abi::sab_ext_cl5_cl8::{
    SAB_TOTAL_BYTES_LOCKED, init_sab_ext_region, validate_sab_ext_region,
};
use pm_consensus_dag::dag_vertex_store::quorum_threshold;
use pm_fec_transport::coupled_multipath_olia::{CoupledOliaController, MSS_PAYLOAD_BYTES};
use pm_numerics::adaptive_rns_4_5::{
    RnsBaseTier, reconstruct_rns4_i64, select_exact_rns_tier,
};
use pm_opfs_dag::lrc_8_4_2_opfs::{LRC_K, LRC_LOCALITY};
use pm_wgsl_jit::egraph_cost_extractor::HardwareProfileCost;
use pm_wgsl_jit::micro_ir_bytecode::PrecisionMode;
use pm_wgsl_jit::polyhedral_ilp_scheduler::synthesize_polyhedral_schedule;
use pm_zk_sumcheck::MAX_WIRE_PAYLOAD_BYTES;
use pm_zk_sumcheck::field_ext2::Ext2;
use pm_zk_sumcheck::folding_hypernova::Bisection16State;

use crate::check_ptr_range;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_sab_ext_init(
    sab_ptr: *mut u8,
    sab_len: usize,
    feature_mask: u32,
) -> i32 {
    if !check_ptr_range(sab_ptr.addr(), sab_len) {
        return -1;
    }
    if sab_len < SAB_TOTAL_BYTES_LOCKED {
        return -2;
    }
    let slice = unsafe { core::slice::from_raw_parts_mut(sab_ptr, SAB_TOTAL_BYTES_LOCKED) };
    if init_sab_ext_region(slice, feature_mask) {
        0
    } else {
        -2
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_sab_ext_validate(sab_ptr: *const u8, sab_len: usize) -> i32 {
    if !check_ptr_range(sab_ptr.addr(), sab_len) {
        return -1;
    }
    if sab_len < SAB_TOTAL_BYTES_LOCKED {
        return -2;
    }
    let slice = unsafe { core::slice::from_raw_parts(sab_ptr, SAB_TOTAL_BYTES_LOCKED) };
    if validate_sab_ext_region(slice) {
        0
    } else {
        -2
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_zk_verify_sumcheck_wire(
    proof_ptr: *const u8,
    proof_len: usize,
    num_vars: u32,
) -> i32 {
    if !check_ptr_range(proof_ptr.addr(), proof_len) || proof_len > MAX_WIRE_PAYLOAD_BYTES {
        return -1;
    }
    let expected_len = (num_vars as usize).saturating_mul(32).saturating_add(32);
    if proof_len != expected_len {
        return -2;
    }
    let bytes = unsafe { core::slice::from_raw_parts(proof_ptr, proof_len) };
    let mut off = 0usize;
    while off < proof_len {
        let mut raw = [0u8; 16];
        raw.copy_from_slice(&bytes[off..off + 16]);
        if Ext2::from_le_bytes(raw).is_none() {
            return -3;
        }
        off += 16;
    }
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_zk_bisection16_max_rounds(total_ops: u64) -> u32 {
    Bisection16State::max_rounds_for_ops(total_ops)
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_num_rns4_reconstruct_i64(r0: u32, r1: u32, r2: u32, r3: u32) -> i64 {
    reconstruct_rns4_i64([r0, r1, r2, r3]).unwrap_or(i64::MIN)
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_num_rns4_select_tier(max_a: u64, max_b: u64, k_len: u64) -> u32 {
    match select_exact_rns_tier(max_a, max_b, k_len) {
        RnsBaseTier::Rns4Vec4 => 0,
        RnsBaseTier::Rns5Fast => 1,
        RnsBaseTier::Rns8Full => 2,
        RnsBaseTier::RequiresSplitK => 3,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_jit_select_tile_k(
    shared_mem_bytes: u32,
    subgroup_size: u32,
    max_regs: u32,
    is_tbdr: u32,
    precision_code: u8,
    k_total: u32,
) -> i32 {
    let Some(mode) = PrecisionMode::from_u8(precision_code) else {
        return -1;
    };
    let hw = HardwareProfileCost {
        shared_mem_bytes,
        subgroup_size,
        max_regs_no_spill: max_regs,
        is_tbdr: is_tbdr != 0,
        global_mem_cost_per_pass: 120,
        alu_cost_rns4: 18,
        alu_cost_rns8: 44,
    };
    match synthesize_polyhedral_schedule(&hw, mode, k_total) {
        Some(sched) => ((sched.tile_k << 16) | (sched.regs_per_thread & 0xFFFF)) as i32,
        None => -2,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_dag_quorum_threshold(committee_size: u32) -> u32 {
    quorum_threshold(committee_size as usize) as u32
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_net_olia_select_path(
    rtt0_us: u32,
    owd0_us: u32,
    rtt1_us: u32,
    owd1_us: u32,
) -> i32 {
    let mut ctrl = CoupledOliaController::new_dual_path(rtt0_us, rtt1_us);
    ctrl.on_ack(0, MSS_PAYLOAD_BYTES, owd0_us, rtt0_us);
    ctrl.on_ack(1, MSS_PAYLOAD_BYTES, owd1_us, rtt1_us);
    match ctrl.select_best_path_for_packet() {
        Some(idx) => idx as i32,
        None => -1,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_opfs_lrc_repair_reads(missing_idx: u32) -> u32 {
    if missing_idx < 6 {
        LRC_LOCALITY as u32
    } else if missing_idx < 8 {
        LRC_K as u32
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sab_ext_rejects_overflowing_and_short_lengths() {
        let mut small = [0u8; 64];
        assert_eq!(unsafe { pm_sab_ext_init(small.as_mut_ptr(), usize::MAX, 1) }, -1);
        assert_eq!(unsafe { pm_sab_ext_validate(small.as_ptr(), usize::MAX) }, -1);
        assert_eq!(unsafe { pm_sab_ext_init(small.as_mut_ptr(), small.len(), 1) }, -2);
        assert_eq!(unsafe { pm_sab_ext_validate(small.as_ptr(), small.len()) }, -2);
    }

    #[test]
    fn prop_zk_transport_exports_adversarial_c_abi_bounds() {
        assert_eq!(unsafe { pm_sab_ext_init(core::ptr::null_mut(), 0, 0) }, -1);
        assert_eq!(unsafe { pm_sab_ext_init(core::ptr::null_mut(), usize::MAX, u32::MAX) }, -1);
        assert_eq!(unsafe { pm_sab_ext_validate(core::ptr::null(), 0) }, -1);
        assert_eq!(unsafe { pm_sab_ext_validate(core::ptr::null(), usize::MAX) }, -1);
        assert_eq!(unsafe { pm_zk_verify_sumcheck_wire(core::ptr::null(), 0, 0) }, -1);
        assert_eq!(unsafe { pm_zk_verify_sumcheck_wire(core::ptr::null(), usize::MAX, u32::MAX) }, -1);
        let dummy = [0u8; 32];
        assert_eq!(unsafe { pm_zk_verify_sumcheck_wire(dummy.as_ptr(), 32, u32::MAX) }, -2);
        assert_eq!(unsafe { pm_zk_verify_sumcheck_wire(dummy.as_ptr(), 0, 0) }, -2);
        assert_eq!(pm_zk_bisection16_max_rounds(0), 0);
        let _ = pm_zk_bisection16_max_rounds(u64::MAX);
        assert_eq!(pm_num_rns4_reconstruct_i64(u32::MAX, u32::MAX, u32::MAX, u32::MAX), i64::MIN);
        assert_eq!(pm_num_rns4_select_tier(u64::MAX, u64::MAX, u64::MAX), 3);
        let _ = pm_jit_select_tile_k(0, 0, 0, u32::MAX, u8::MAX, u32::MAX);
        let _ = pm_dag_quorum_threshold(0);
        let _ = pm_dag_quorum_threshold(u32::MAX);
        let _ = pm_net_olia_select_path(0, 0, u32::MAX, u32::MAX);
        assert_eq!(pm_opfs_lrc_repair_reads(u32::MAX), 0);
        assert_eq!(pm_opfs_lrc_repair_reads(0), LRC_LOCALITY as u32);
    }
}