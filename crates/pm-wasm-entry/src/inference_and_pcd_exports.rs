use pm_abi::sab_ext_cl13_cl16::{SAB_CL13_MAGIC, verify_cl13_cl16_geometry};
use pm_mpc_pcg::dual_lpn_expander::PcgParams;
use pm_mpc_pcg::ggm_punctured_prf::ggm_path_bit;
use pm_pcd_hypernova::dedup_merkle::whir_next_coset_target;
use pm_pq_onion::multipath_joint_fec::gf256_inv;
use pm_scheduler::ring_attention_overlap::{DeviceLinkSpec, compute_ring_overlap};
use pm_scheduler::tree_specdec_q824::{
    TREE_BRANCHES_M, TREE_DEPTH_GAMMA, compute_tree_vs_chain_speedup,
};
use pm_ternary_kv::ternary_5trit_codec::{Trit, encode_5trits};
use pm_ternary_kv::tmac_lut4_gemv::TmacLut4;

use crate::check_ptr_range;

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_mpc_pcg_params_check(
    out_seed_bytes: *mut u32,
    out_expanded_bytes: *mut u32,
) -> i32 {
    if !check_ptr_range(out_seed_bytes.addr(), core::mem::size_of::<u32>())
        || !check_ptr_range(out_expanded_bytes.addr(), core::mem::size_of::<u32>())
    {
        return -1;
    }
    let p = PcgParams::PRODUCTION;
    if !p.validate_production() {
        return -2;
    }
    unsafe {
        out_seed_bytes.write_unaligned(p.seed_bytes as u32);
        out_expanded_bytes.write_unaligned(p.expanded_bytes as u32);
    }
    p.prange_isd_bits as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_mpc_ggm_path_bit(leaf_index: u32, level: u32) -> i32 {
    if leaf_index > u16::MAX as u32 {
        return -1;
    }
    match ggm_path_bit(leaf_index as u16, level as usize) {
        Ok(b) => b as i32,
        Err(_) => -1,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_pcd_whir_next_coset(
    coset_idx: u32,
    curr_cosets: u32,
    next_cosets: u32,
    out_slot: *mut u32,
) -> i32 {
    if !check_ptr_range(out_slot.addr(), core::mem::size_of::<u32>()) {
        return -1;
    }
    match whir_next_coset_target(
        coset_idx as usize,
        curr_cosets as usize,
        next_cosets as usize,
    ) {
        Ok((next_c, slot)) => {
            unsafe {
                out_slot.write_unaligned(slot as u32);
            }
            next_c as i32
        }
        Err(_) => -1,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_ternary_encode_5trits(
    t0: i32,
    t1: i32,
    t2: i32,
    t3: i32,
    t4: i32,
) -> i32 {
    let vals = [t0, t1, t2, t3, t4];
    let mut trits = [Trit::Zero; 5];
    let mut i = 0usize;
    while i < 5 {
        if !(-1..=1).contains(&vals[i]) {
            return -1;
        }
        match Trit::from_i8(vals[i] as i8) {
            Ok(v) => trits[i] = v,
            Err(_) => return -1,
        }
        i += 1;
    }
    encode_5trits(trits) as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_ternary_lut4_dot_4(
    a0: i32,
    a1: i32,
    a2: i32,
    a3: i32,
    lut_idx: u32,
) -> i32 {
    if lut_idx > u8::MAX as u32 {
        return i32::MIN;
    }
    let lut = TmacLut4::build_add_sub_only([a0, a1, a2, a3]);
    if let Ok(v) = lut.lookup(lut_idx as u8) {
        return v;
    }
    i32::MIN
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_sched_ring_overlap_check(
    profile_id: u32,
    out_t_comp_us: *mut u32,
    out_t_comm_us: *mut u32,
) -> i32 {
    if !check_ptr_range(out_t_comp_us.addr(), core::mem::size_of::<u32>())
        || !check_ptr_range(out_t_comm_us.addr(), core::mem::size_of::<u32>())
    {
        return -1;
    }
    let spec = match profile_id {
        0 => DeviceLinkSpec::MOBILE_5G,
        1 => DeviceLinkSpec::LAPTOP_FIBER,
        2 => DeviceLinkSpec::DESKTOP_FIBER,
        _ => return -1,
    };
    match compute_ring_overlap(spec) {
        Ok(rep) => {
            unsafe {
                out_t_comp_us.write_unaligned(rep.t_comp_us as u32);
                out_t_comm_us.write_unaligned(rep.t_comm_us as u32);
            }
            if rep.full_overlap { 1 } else { 0 }
        }
        Err(_) => -1,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_sched_tree_specdec_speedup_x100(
    alpha_q824: u32,
    cost_c_q824: u32,
) -> i32 {
    match compute_tree_vs_chain_speedup(alpha_q824, cost_c_q824, TREE_BRANCHES_M, TREE_DEPTH_GAMMA)
    {
        Ok(rep) => rep.speedup_tree_x100 as i32,
        Err(_) => -1,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_fec_gf256_inv_and_cl13_magic(
    a: u32,
    out_cl13_magic: *mut u32,
) -> i32 {
    if !check_ptr_range(out_cl13_magic.addr(), core::mem::size_of::<u32>())
        || !(1..=255).contains(&a)
        || !verify_cl13_cl16_geometry()
    {
        return -1;
    }
    match gf256_inv(a as u8) {
        Ok(inv) => {
            unsafe {
                out_cl13_magic.write_unaligned(SAB_CL13_MAGIC);
            }
            inv as i32
        }
        Err(_) => -1,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_ternary_paged_kv_block_count(context_tokens: u32) -> i32 {
    if context_tokens == 0 || context_tokens > 131_072 {
        return -1;
    }
    context_tokens.div_ceil(16) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inference_and_pcd_exports_handle_unaligned_output_pointers() {
        let mut buf = [0u8; 16];
        let p0 = unsafe { buf.as_mut_ptr().add(1).cast::<u32>() };
        let p1 = unsafe { buf.as_mut_ptr().add(5).cast::<u32>() };
        assert!(unsafe { pm_mpc_pcg_params_check(p0, p1) } > 0);
        assert!(unsafe { pm_pcd_whir_next_coset(0, 8, 4, p0) } >= 0);
        assert!(unsafe { pm_sched_ring_overlap_check(0, p0, p1) } >= 0);
        assert!(unsafe { pm_fec_gf256_inv_and_cl13_magic(2, p0) } > 0);
        assert_eq!(unsafe { p0.read_unaligned() }, SAB_CL13_MAGIC);
    }

    #[test]
    fn prop_inference_pcd_exports_adversarial_c_abi_bounds() {
        assert_eq!(unsafe { pm_mpc_pcg_params_check(core::ptr::null_mut(), core::ptr::null_mut()) }, -1);
        assert_eq!(unsafe { pm_mpc_ggm_path_bit(u32::MAX, u32::MAX) }, -1);
        assert_eq!(unsafe { pm_pcd_whir_next_coset(0, 0, 0, core::ptr::null_mut()) }, -1);
        let mut slot = 0u32;
        assert_eq!(unsafe { pm_pcd_whir_next_coset(u32::MAX, u32::MAX, 0, &mut slot) }, -1);
        assert_eq!(unsafe { pm_ternary_encode_5trits(i32::MIN, i32::MAX, 2, -2, 0) }, -1);
        assert_eq!(unsafe { pm_ternary_lut4_dot_4(i32::MIN, i32::MAX, i32::MIN, i32::MAX, u32::MAX) }, i32::MIN);
        let _ = unsafe { pm_ternary_lut4_dot_4(i32::MIN, i32::MAX, i32::MIN, i32::MAX, 80) };
        assert_eq!(unsafe { pm_sched_ring_overlap_check(0, core::ptr::null_mut(), core::ptr::null_mut()) }, -1);
        let mut a = 0u32;
        let mut b = 0u32;
        assert_eq!(unsafe { pm_sched_ring_overlap_check(u32::MAX, &mut a, &mut b) }, -1);
        let _ = unsafe { pm_sched_tree_specdec_speedup_x100(u32::MAX, 0) };
        assert_eq!(unsafe { pm_fec_gf256_inv_and_cl13_magic(0, core::ptr::null_mut()) }, -1);
        assert_eq!(unsafe { pm_fec_gf256_inv_and_cl13_magic(0, &mut a) }, -1);
        assert_eq!(unsafe { pm_fec_gf256_inv_and_cl13_magic(u32::MAX, &mut a) }, -1);
        assert_eq!(unsafe { pm_ternary_paged_kv_block_count(0) }, -1);
        assert_eq!(unsafe { pm_ternary_paged_kv_block_count(u32::MAX) }, -1);
    }
}
