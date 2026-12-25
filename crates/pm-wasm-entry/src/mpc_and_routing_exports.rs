use pm_abi::sab_ext_cl9_cl12::{
    CL9_IDX_EXT_MAGIC, CL9_IDX_EXT_VERSION, SAB_CL13_WORD_BASE, SAB_EXT_CL9_MAGIC,
    SAB_EXT_CL9_VERSION,
};
use pm_moe_router::sinkhorn_ot::check_top2_capacity_feasible;
use pm_moe_router::vivaldi_locality::{min_fiber_rtt_q824_from_km, VivaldiCoordQ824};
use pm_moe_router::NUM_EXPERTS;
use pm_mpc_rss::field_fp61_ext2::{Fp61, Fp61Ext2};
use pm_opfs_dag::opfs_post_vrf::{
    sample_post_page_indices, OpfsPostChallenge, POST_CHALLENGE_PAGES, POST_DEADLINE_US,
};
use pm_recursive_ivc::{
    IVC_MAGIC, IVC_PROOF_SERIALIZED_BYTES, IVC_VERSION, MAX_IVC_PROOF_BYTES, MAX_TREE_DEPTH,
};
use pm_wgsl_jit::indirect_megakernel::{
    IndirectKernelTask, MAX_TOTAL_WORKGROUPS_PER_TASK, MAX_WORKGROUPS_PER_DIM,
};

use crate::check_ptr_range;

#[unsafe(no_mangle)]
pub extern "C" fn pm_mpc_rss_scalar_mul_check(
    x0: u64,
    x1: u64,
    x2: u64,
    y0: u64,
    y1: u64,
    y2: u64,
    delta_c0: u64,
    delta_c1: u64,
    forged_err: u64,
) -> i32 {
    let (Some(fx0), Some(fx1), Some(fx2)) = (
        Fp61::from_canonical(x0),
        Fp61::from_canonical(x1),
        Fp61::from_canonical(x2),
    ) else {
        return -1;
    };
    let (Some(fy0), Some(fy1), Some(fy2)) = (
        Fp61::from_canonical(y0),
        Fp61::from_canonical(y1),
        Fp61::from_canonical(y2),
    ) else {
        return -1;
    };
    let (Some(dc0), Some(dc1), Some(fe)) = (
        Fp61::from_canonical(delta_c0),
        Fp61::from_canonical(delta_c1),
        Fp61::from_canonical(forged_err),
    ) else {
        return -1;
    };

    let delta = Fp61Ext2::new(dc0, dc1);
    let u0 = fx0.mul(fy0).add(fx0.mul(fy1)).add(fx1.mul(fy0));
    let u1 = fx1.mul(fy1).add(fx1.mul(fy2)).add(fx2.mul(fy1));
    let u2 = fx2.mul(fy2).add(fx2.mul(fy0)).add(fx0.mul(fy2));
    let z = u0.add(u1).add(u2);
    let x = fx0.add(fx1).add(fx2);
    let y = fy0.add(fy1).add(fy2);
    if z != x.mul(y) {
        return 0;
    }

    let z_opened = Fp61Ext2::from_base(z.add(fe));
    let mac = delta.mul_base(z);
    let discrepancy = mac.sub(delta.mul(z_opened));
    if discrepancy.is_zero() {
        1
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_mpc_beaver_comm_savings(inner_dim_k: u32) -> u32 {
    inner_dim_k.saturating_mul(2)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_ivc_proof_size_budget_check(
    proof_ptr: *const u8,
    proof_len: u32,
) -> i32 {
    let len = proof_len as usize;
    if !check_ptr_range(proof_ptr.addr(), len) {
        return -1;
    }
    if len != IVC_PROOF_SERIALIZED_BYTES || len > MAX_IVC_PROOF_BYTES {
        return 0;
    }
    let bytes = unsafe { core::slice::from_raw_parts(proof_ptr, len) };
    let magic = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    let tree_depth = u16::from_le_bytes([bytes[6], bytes[7]]);
    let start_epoch = u64::from_le_bytes([
        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
    ]);
    let end_epoch = u64::from_le_bytes([
        bytes[16], bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22], bytes[23],
    ]);
    if magic != IVC_MAGIC
        || version != IVC_VERSION
        || tree_depth > MAX_TREE_DEPTH
        || start_epoch > end_epoch
    {
        return 0;
    }
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_moe_vivaldi_rtt_guarded_q824(
    ax: i64,
    ay: i64,
    az: i64,
    ah: i64,
    bx: i64,
    by: i64,
    bz: i64,
    bh: i64,
    geo_km: u64,
) -> i64 {
    let a = VivaldiCoordQ824::new(ax, ay, az, ah);
    let b = VivaldiCoordQ824::new(bx, by, bz, bh);
    let pred = a.predict_rtt_ms_q824(&b);
    let floor_rtt = min_fiber_rtt_q824_from_km(geo_km);
    if pred < floor_rtt {
        -1
    } else {
        pred
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_moe_sinkhorn_cap_feasible(
    batch_size: u32,
    caps_ptr: *const u32,
) -> i32 {
    let Some(byte_len) = NUM_EXPERTS.checked_mul(core::mem::size_of::<u32>()) else {
        return -1;
    };
    if !check_ptr_range(caps_ptr.addr(), byte_len) || batch_size == 0 {
        return -1;
    }
    let mut caps = [0u32; NUM_EXPERTS];
    let mut i = 0usize;
    while i < NUM_EXPERTS {
        caps[i] = unsafe { caps_ptr.add(i).read_unaligned() };
        i += 1;
    }
    if check_top2_capacity_feasible(batch_size as usize, &caps) {
        1
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_indirect_queue_validate_task(
    opcode: u32,
    wg_x: u32,
    wg_y: u32,
    wg_z: u32,
    src_a_off: u32,
    src_b_off: u32,
    dst_off: u32,
    dim_m: u32,
    dim_n: u32,
    dim_k: u32,
    arena_u32_len: u32,
) -> i32 {
    if wg_x > MAX_WORKGROUPS_PER_DIM
        || wg_y > MAX_WORKGROUPS_PER_DIM
        || wg_z > MAX_WORKGROUPS_PER_DIM
    {
        return 0;
    }
    let total = u64::from(wg_x)
        .saturating_mul(u64::from(wg_y))
        .saturating_mul(u64::from(wg_z));
    if total == 0 || total > u64::from(MAX_TOTAL_WORKGROUPS_PER_TASK) {
        return 0;
    }
    let task = IndirectKernelTask {
        opcode,
        flags: 0,
        workgroups_x: wg_x,
        workgroups_y: wg_y,
        workgroups_z: wg_z,
        src_a_offset_u32: src_a_off,
        src_b_offset_u32: src_b_off,
        dst_offset_u32: dst_off,
        dim_m,
        dim_n,
        dim_k,
        stride_u32: dim_n,
        epoch_seq: 0,
        task_id: 0,
        param0: 0,
        param1: 0,
    };
    if task.validate(arena_u32_len).is_ok() {
        1
    } else {
        0
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_opfs_post_sample_16_of_70(
    epoch: u64,
    peer_id: u32,
    vrf_seed_ptr: *const u8,
    leaf_root_ptr: *const u8,
    out_indices_ptr: *mut u8,
) -> i32 {
    if !check_ptr_range(vrf_seed_ptr.addr(), 32)
        || !check_ptr_range(leaf_root_ptr.addr(), 32)
        || !check_ptr_range(out_indices_ptr.addr(), POST_CHALLENGE_PAGES)
    {
        return -1;
    }
    let mut vrf_seed = [0u8; 32];
    let mut leaf_merkle_root = [0u8; 32];
    {
        let vrf_slice = unsafe { core::slice::from_raw_parts(vrf_seed_ptr, 32) };
        let root_slice = unsafe { core::slice::from_raw_parts(leaf_root_ptr, 32) };
        vrf_seed.copy_from_slice(vrf_slice);
        leaf_merkle_root.copy_from_slice(root_slice);
    }
    let ch = OpfsPostChallenge {
        epoch,
        peer_id,
        deadline_us: POST_DEADLINE_US,
        vrf_seed,
        leaf_merkle_root,
    };
    let indices = sample_post_page_indices(&ch);
    let mut i = 0usize;
    while i < POST_CHALLENGE_PAGES {
        unsafe {
            out_indices_ptr.add(i).write(indices[i]);
        }
        i += 1;
    }
    POST_CHALLENGE_PAGES as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_sab_cl9_cl12_validate_header(
    ctrl_i32_ptr: *const i32,
    word_len: u32,
) -> i32 {
    if (word_len as usize) < SAB_CL13_WORD_BASE {
        return -1;
    }
    let Some(byte_len) = SAB_CL13_WORD_BASE.checked_mul(core::mem::size_of::<i32>()) else {
        return -1;
    };
    if !check_ptr_range(ctrl_i32_ptr.addr(), byte_len) {
        return -1;
    }
    let magic = unsafe { ctrl_i32_ptr.add(CL9_IDX_EXT_MAGIC).read_unaligned() };
    let version = unsafe { ctrl_i32_ptr.add(CL9_IDX_EXT_VERSION).read_unaligned() };
    if magic == SAB_EXT_CL9_MAGIC && version == SAB_EXT_CL9_VERSION {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mpc_routing_handles_unaligned_and_overlapping_pointers() {
        let mut raw_caps = [0u8; NUM_EXPERTS * 4 + 4];
        for i in 0..NUM_EXPERTS {
            let bytes = 8u32.to_ne_bytes();
            raw_caps[1 + i * 4..1 + (i + 1) * 4].copy_from_slice(&bytes);
        }
        let unaligned_caps = unsafe { raw_caps.as_ptr().add(1).cast::<u32>() };
        assert_eq!(unsafe { pm_moe_sinkhorn_cap_feasible(4, unaligned_caps) }, 1);

        let mut raw_ctrl = [0u8; SAB_CL13_WORD_BASE * 4 + 4];
        raw_ctrl[1 + CL9_IDX_EXT_MAGIC * 4..1 + (CL9_IDX_EXT_MAGIC + 1) * 4]
            .copy_from_slice(&SAB_EXT_CL9_MAGIC.to_ne_bytes());
        raw_ctrl[1 + CL9_IDX_EXT_VERSION * 4..1 + (CL9_IDX_EXT_VERSION + 1) * 4]
            .copy_from_slice(&SAB_EXT_CL9_VERSION.to_ne_bytes());
        let unaligned_ctrl = unsafe { raw_ctrl.as_ptr().add(1).cast::<i32>() };
        assert_eq!(
            unsafe { pm_sab_cl9_cl12_validate_header(unaligned_ctrl, SAB_CL13_WORD_BASE as u32) },
            1
        );

        let mut shared = [0x42u8; 32];
        assert_eq!(
            unsafe {
                pm_opfs_post_sample_16_of_70(
                    1,
                    2,
                    shared.as_ptr(),
                    shared.as_ptr(),
                    shared.as_mut_ptr(),
                )
            },
            POST_CHALLENGE_PAGES as i32
        );
    }

    #[test]
    fn prop_mpc_routing_exports_adversarial_c_abi_bounds() {
        assert_eq!(pm_mpc_rss_scalar_mul_check(u64::MAX, 0, 0, 0, 0, 0, 0, 0, 0), -1);
        assert_eq!(pm_mpc_rss_scalar_mul_check(1, 2, 3, 4, 5, 6, 7, 8, 1), 0);
        assert_eq!(pm_mpc_beaver_comm_savings(u32::MAX), u32::MAX);
        assert_eq!(unsafe { pm_ivc_proof_size_budget_check(core::ptr::null(), 0) }, -1);
        assert_eq!(unsafe { pm_ivc_proof_size_budget_check(core::ptr::null(), u32::MAX) }, -1);
        let dummy = [0u8; 4];
        assert_eq!(unsafe { pm_ivc_proof_size_budget_check(dummy.as_ptr(), 4) }, 0);
        let _ = pm_moe_vivaldi_rtt_guarded_q824(i64::MIN, i64::MAX, i64::MIN, i64::MAX, i64::MAX, i64::MIN, i64::MAX, i64::MIN, u64::MAX);
        assert_eq!(unsafe { pm_moe_sinkhorn_cap_feasible(0, core::ptr::null()) }, -1);
        assert_eq!(unsafe { pm_moe_sinkhorn_cap_feasible(u32::MAX, core::ptr::null()) }, -1);
        assert_eq!(pm_indirect_queue_validate_task(u32::MAX, u32::MAX, u32::MAX, u32::MAX, u32::MAX, u32::MAX, u32::MAX, u32::MAX, u32::MAX, u32::MAX, u32::MAX), 0);
        assert_eq!(pm_indirect_queue_validate_task(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0), 0);
        assert_eq!(unsafe { pm_opfs_post_sample_16_of_70(u64::MAX, u32::MAX, core::ptr::null(), core::ptr::null(), core::ptr::null_mut()) }, -1);
        assert_eq!(unsafe { pm_sab_cl9_cl12_validate_header(core::ptr::null(), 0) }, -1);
        assert_eq!(unsafe { pm_sab_cl9_cl12_validate_header(core::ptr::null(), u32::MAX) }, -1);
    }
}