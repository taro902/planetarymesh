use crate::RNS_SPLIT_K_CEILING;
use crate::egraph_cost_extractor::HardwareProfileCost;
use crate::micro_ir_bytecode::PrecisionMode;
use crate::polyhedral_ilp_scheduler::{synthesize_polyhedral_schedule, xor_swizzle_v4};
use crate::uniformity_bounds_verifier::{Uniformity, VerifyError, WgslStmt, verify_kernel_ir};
use crate::{
    Q16_SHIFT, ROOFLINE_MAX_DISPATCH_US, ROOFLINE_MAX_SMEM_BYTES, ROOFLINE_MIN_SMEM_BYTES,
    ROOFLINE_SMEM_ALIGN_BYTES, RooflineHwModel, RooflineProblem, RooflineTileSelector,
    split_dispatch_micro_batches,
};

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
#[kani::unwind(4)]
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

#[kani::proof]
#[kani::solver(cadical)]
fn proof_roofline_tile_smem_and_4wide_bounds() {
    let dims: [u32; 8] = [1, 16, 63, 64, 128, 512, 1024, 4096];
    let im: usize = usize::from(kani::any::<u8>() & 7);
    let in_idx: usize = usize::from(kani::any::<u8>() & 7);
    let ik: usize = usize::from(kani::any::<u8>() & 7);
    let m = dims[im];
    let n = dims[in_idx];
    let k = dims[ik];
    let raw_smem: u32 = kani::any();
    let raw_invoc: u32 = kani::any();
    let raw_elem: u32 = kani::any();
    let hw_smem_bytes = ROOFLINE_MIN_SMEM_BYTES + (raw_smem & 0x7FFF);
    let hw_max_invoc = 64 + (raw_invoc & 0x07FF);
    let elem_bytes = match raw_elem & 3 {
        0 => 1,
        1 => 2,
        2 => 4,
        _ => 8,
    };
    let hw = RooflineHwModel {
        peak_gflops_q16: 1_000u64 << Q16_SHIFT,
        mem_bw_gbps_q16: 50u64 << Q16_SHIFT,
    };
    let problem = RooflineProblem {
        m,
        n,
        k,
        elem_bytes,
        hw_smem_bytes,
        hw_max_invoc,
    };
    if let Ok(selector) = RooflineTileSelector::new(hw) {
        if let Ok(sel) = selector.select(&problem) {
            assert!(sel.smem_bytes >= ROOFLINE_MIN_SMEM_BYTES);
            assert!(sel.smem_bytes <= ROOFLINE_MAX_SMEM_BYTES);
            assert!(sel.smem_bytes <= hw_smem_bytes);
            assert!(sel.smem_bytes.is_multiple_of(ROOFLINE_SMEM_ALIGN_BYTES));
            assert!(sel.candidate.bm.is_multiple_of(4));
            assert!(sel.candidate.bn.is_multiple_of(4));
            assert!(sel.candidate.bk.is_multiple_of(4));
            assert!(sel.candidate.bm * sel.candidate.bn <= hw_max_invoc * 4);
            assert!(sel.micro_batches >= 1);
            assert!(sel.per_batch_us <= ROOFLINE_MAX_DISPATCH_US);
        }
    }
}

#[kani::proof]
#[kani::solver(z3)]
fn proof_roofline_microbatch_300us_governor() {
    let check = |est_us: u64| {
        let (micro_batches, per_batch_us) = split_dispatch_micro_batches(est_us);
        assert!(micro_batches >= 1);
        if est_us == 0 {
            assert!(per_batch_us == 0);
        } else {
            assert!(per_batch_us >= 1);
        }
        assert!(per_batch_us <= ROOFLINE_MAX_DISPATCH_US);
        assert!(u128::from(micro_batches) * u128::from(per_batch_us) >= u128::from(est_us));
    };

    let raw_est: u64 = kani::any();
    check(raw_est & 0xFFFF);
    check(0);
    check(1);
    check(299);
    check(300);
    check(301);
    check(600);
    check(601);
    check(u64::MAX / 2);
    check(u64::MAX);
}