use crate::RNS_SPLIT_K_CEILING;
use crate::egraph_cost_extractor::HardwareProfileCost;
use crate::micro_ir_bytecode::PrecisionMode;
use crate::polyhedral_ilp_scheduler::{synthesize_polyhedral_schedule, xor_swizzle_v4};
use crate::uniformity_bounds_verifier::{Uniformity, VerifyError, WgslStmt, verify_kernel_ir};

#[kani::proof]
fn proof_xor_swizzle_in_bounds_and_involution_all_tk() {
    let row: u32 = kani::any();
    let tk_sel: u8 = kani::any();
    if !(tk_sel < 3) { return; }
    let tk: u32 = match tk_sel {
        0 => 16,
        1 => 32,
        _ => 64,
    };
    let c_row = tk / 4;
    let col: u32 = kani::any();
    if !(col < c_row) { return; }
    if let Some(swz) = xor_swizzle_v4(row, col, tk) {
        assert!(swz < c_row);
        assert_eq!(xor_swizzle_v4(row, swz, tk), Some(col));
    } else {
        assert!(core::hint::black_box(false));
    }
}

#[kani::proof]
#[kani::unwind(3)]
fn proof_nonuniform_barrier_always_rejected() {
    let stmt = alloc::vec![WgslStmt::If {
        cond_uniformity: Uniformity::NonUniform,
        then_branch: alloc::vec![WgslStmt::WorkgroupBarrier],
        else_branch: alloc::vec![],
    }];
    kani::assert(verify_kernel_ir(&stmt) == Err(VerifyError::NonUniformBarrier), "non-uniform barrier rejected");
    core::mem::forget(stmt);
}

#[kani::proof]
fn proof_mobile_tbdr_schedule_never_exceeds_shared_or_regs() {
    let hw = HardwareProfileCost::mobile_tbdr_16k();
    let k_total: u32 = kani::any();
    if !(k_total >= 16 && k_total <= 65_536) { return; }
    if let Some(sched) = synthesize_polyhedral_schedule(&hw, PrecisionMode::Rns4Vec4, k_total) {
        assert!(sched.shared_mem_used_bytes <= hw.shared_mem_bytes);
        assert!(sched.regs_per_thread <= hw.max_regs_no_spill);
        assert!(sched.k_split <= RNS_SPLIT_K_CEILING);
    } else {
        assert!(core::hint::black_box(false));
    }
}