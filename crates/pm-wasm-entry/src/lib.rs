#![cfg_attr(target_arch = "wasm32", no_std)]

extern crate alloc;

pub mod worker_codec_crypto_entry;
pub mod worker_compute_entry;
pub mod worker_network_entry;
pub mod worker_render_entry;
pub mod zk_and_transport_exports;
pub mod mpc_and_routing_exports;
pub mod inference_and_pcd_exports;
pub mod protocol_and_accounting_exports;

#[cfg(test)]
mod e2e_pipeline_tests;

use core::cell::UnsafeCell;
use core::ops::{Deref, DerefMut};
use core::sync::atomic::{AtomicBool, Ordering};

use pm_abi::{
    SAB_ABI_VERSION, SAB_TOTAL_BYTES, SabControlPage, control_page_from_ptr, validate_sab_backing,
};

#[cfg(all(target_arch = "wasm32", not(test)))]
#[panic_handler]
fn pm_wasm_panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    core::arch::wasm32::unreachable()
}

#[cfg(all(target_arch = "wasm32", not(test)))]
mod wasm_alloc {
    use core::alloc::{GlobalAlloc, Layout};
    use core::sync::atomic::{AtomicUsize, Ordering};

    const HEAP_BYTES: usize = 2 * 1024 * 1024;

    #[repr(align(128))]
    struct AlignedHeap([u8; HEAP_BYTES]);

    static mut HEAP: AlignedHeap = AlignedHeap([0u8; HEAP_BYTES]);
    static NEXT: AtomicUsize = AtomicUsize::new(0);

    struct BumpAlloc;

    unsafe impl GlobalAlloc for BumpAlloc {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let align = layout.align().max(1);
            let size = layout.size();
            let base_ptr = unsafe { core::ptr::addr_of_mut!(HEAP.0) }.cast::<u8>();
            let base = base_ptr.addr();
            let mut cur = NEXT.load(Ordering::Relaxed);
            loop {
                let cur_addr = match base.checked_add(cur) {
                    Some(v) => v,
                    None => return core::ptr::null_mut(),
                };
                let aligned_addr = match cur_addr.checked_add(align - 1) {
                    Some(v) => v & !(align - 1),
                    None => return core::ptr::null_mut(),
                };
                let aligned_raw = aligned_addr - base;
                let end = match aligned_raw.checked_add(size) {
                    Some(v) if v <= HEAP_BYTES => v,
                    _ => return core::ptr::null_mut(),
                };
                match NEXT.compare_exchange_weak(cur, end, Ordering::AcqRel, Ordering::Relaxed) {
                    Ok(_) => {
                        return unsafe { base_ptr.add(aligned_raw) };
                    }
                    Err(v) => cur = v,
                }
            }
        }

        unsafe fn dealloc(&self, _ptr: *mut u8, _layout: Layout) {}
    }

    #[global_allocator]
    static ALLOCATOR: BumpAlloc = BumpAlloc;
}

pub(crate) struct SpinLock<T> {
    locked: AtomicBool,
    value: UnsafeCell<T>,
}

unsafe impl<T: Send> Sync for SpinLock<T> {}
unsafe impl<T: Send> Send for SpinLock<T> {}

pub(crate) struct SpinGuard<'a, T> {
    lock: &'a SpinLock<T>,
}

impl<T> SpinLock<T> {
    pub(crate) const fn new(value: T) -> Self {
        Self {
            locked: AtomicBool::new(false),
            value: UnsafeCell::new(value),
        }
    }

    pub(crate) fn lock(&self) -> SpinGuard<'_, T> {
        while self
            .locked
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            core::hint::spin_loop();
        }
        SpinGuard { lock: self }
    }
}

impl<T> Deref for SpinGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        unsafe { &*self.lock.value.get() }
    }
}

impl<T> DerefMut for SpinGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        unsafe { &mut *self.lock.value.get() }
    }
}

impl<T> Drop for SpinGuard<'_, T> {
    fn drop(&mut self) {
        self.lock.locked.store(false, Ordering::Release);
    }
}

#[inline]
pub(crate) const fn check_ptr_range(addr: usize, len: usize) -> bool {
    addr != 0 && len <= (isize::MAX as usize) && addr.checked_add(len).is_some()
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_abi_version() -> u32 {
    SAB_ABI_VERSION
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_sab_total_bytes() -> usize {
    SAB_TOTAL_BYTES
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_sab_init(sab_ptr: *mut u8, sab_len: usize) -> u32 {
    if validate_sab_backing(sab_ptr.addr(), sab_len).is_err() {
        return 0;
    }
    let ctrl_ptr = sab_ptr.cast::<SabControlPage>();
    let ctrl = unsafe { &mut *ctrl_ptr };
    ctrl.initialize_in_place();
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_sab_validate(sab_ptr: *const u8, sab_len: usize) -> u32 {
    let Ok(ctrl) = (unsafe { control_page_from_ptr(sab_ptr, sab_len) }) else {
        return 0;
    };
    if ctrl.validate_header().is_ok() { 1 } else { 0 }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_sab_get_plane_state(sab_ptr: *const u8, sab_len: usize) -> u32 {
    let Ok(ctrl) = (unsafe { control_page_from_ptr(sab_ptr, sab_len) }) else {
        return 0;
    };
    ctrl.header.plane_state_word.load(Ordering::Acquire)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_wasm_zk_sumcheck_self_verify(
    v_vars: u32,
    seed: u64,
    out_ptr: *mut u8,
    out_len: usize,
) -> i32 {
    if out_len < 16 || !check_ptr_range(out_ptr.addr(), 16) {
        return -1;
    }
    if v_vars == 0 || (v_vars as usize) > pm_zk_sumcheck::MAX_ZK_SUMCHECK_VARS {
        return -2;
    }
    let Ok(budget) = pm_zk_sumcheck::SoundnessBudget::for_vars(v_vars as usize) else {
        return -3;
    };
    let run_vars = (v_vars.min(3)) as usize;
    let n = 1usize << run_vars;
    let mut poly_a = alloc::vec::Vec::with_capacity(n);
    let mut poly_b = alloc::vec::Vec::with_capacity(n);
    let mut st = seed ^ 0x9E37_79B9_7F4A_7C15;
    for i in 0..n {
        st = st.wrapping_mul(0xBF58_476D_1CE4_E5B9).wrapping_add((i as u64) + 1);
        let a0 = st % pm_zk_sumcheck::field_ext2::P61;
        st = st.wrapping_mul(0x94D0_49BB_1331_11EB).wrapping_add(7);
        let a1 = st % pm_zk_sumcheck::field_ext2::P61;
        poly_a.push(pm_zk_sumcheck::field_ext2::Ext2::new(a0, a1));
        poly_b.push(pm_zk_sumcheck::field_ext2::Ext2::new(
            (a0.wrapping_add(13)) % pm_zk_sumcheck::field_ext2::P61,
            (a1.wrapping_add(29)) % pm_zk_sumcheck::field_ext2::P61,
        ));
    }
    let mut seed32 = [0u8; 32];
    seed32[0..8].copy_from_slice(&seed.to_le_bytes());
    seed32[8..16].copy_from_slice(&(v_vars as u64).to_le_bytes());
    seed32[16..24].copy_from_slice(&0x504D_5A4B_5343_3132u64.to_le_bytes());
    seed32[24..32].copy_from_slice(&st.to_le_bytes());
    let ctx = pm_zk_sumcheck::ZkSumcheckContext {
        abi_digest_32: [0xA1u8; 32],
        kernel_ir_hash_32: [0xB2u8; 32],
        pub_io_hash_32: [0xC3u8; 32],
        num_vars: run_vars,
    };
    let Ok(mask) =
        pm_zk_sumcheck::SeparableMaskPoly::<{ pm_zk_sumcheck::MAX_ZK_SUMCHECK_VARS }>::from_seed(
            run_vars, &seed32,
        )
    else {
        return -4;
    };
    let Ok(proof) = pm_zk_sumcheck::prove_zk_sumcheck_with_mask(
        &ctx,
        &poly_a,
        &poly_b,
        &mask,
        pm_zk_sumcheck::ZK_SUMCHECK_DST,
    ) else {
        return -5;
    };
    let Ok(claim) = pm_zk_sumcheck::verify_zk_sumcheck_with_oracles(
        &ctx,
        &proof,
        &poly_a,
        &poly_b,
        &mask,
        pm_zk_sumcheck::ZK_SUMCHECK_DST,
    ) else {
        return -6;
    };
    if claim.rho.is_zero() || claim.challenges.len() != run_vars {
        return -7;
    }
    let out = unsafe { core::slice::from_raw_parts_mut(out_ptr, 16) };
    out[0..4].copy_from_slice(&budget.soundness_bits.to_le_bytes());
    out[4..8].copy_from_slice(&(run_vars as u32).to_le_bytes());
    out[8..12].copy_from_slice(&(proof.rounds.len() as u32).to_le_bytes());
    out[12..16].copy_from_slice(&(proof.claim_h.c0 as u32).to_le_bytes());
    budget.soundness_bits as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_wasm_latticefold16_batch_verify(
    seed: u64,
    out_ptr: *mut u8,
    out_len: usize,
) -> i32 {
    if out_len < 16 || !check_ptr_range(out_ptr.addr(), 16) {
        return -1;
    }
    let mut agg = pm_lattice_pcd::FoldBatch16Aggregator::new_depth5();
    let mut overflow_c = [0i8; pm_lattice_pcd::FOLD_ARITY_16];
    overflow_c[0] = 1;
    let w_over = [2_049i32, 0, 0, 0];
    let w_zero = [0i32; 4];
    let over_children: [&[i32]; pm_lattice_pcd::FOLD_ARITY_16] = [
        &w_over, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero,
        &w_zero, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero,
    ];
    let rejected = u32::from(
        agg.fold_level(&overflow_c, &over_children)
            == Err(pm_lattice_pcd::LatticePcdError::NormBoundExceeded),
    );
    if rejected == 0 {
        return -2;
    }
    let base_v = ((seed % 120) as i32) + 1;
    let good_c: [i8; pm_lattice_pcd::FOLD_ARITY_16] = [
        1, -1, 1, -1, 1, -1, 1, -1, 1, -1, 1, -1, 1, -1, 1, -1,
    ];
    let mut cur = alloc::vec![base_v, -base_v, (base_v / 2) + 1, -((base_v / 2) + 1)];
    let mut max_reset = 0u32;
    for level in 0..pm_lattice_pcd::LATTICEFOLD_TREE_DEPTH {
        let children: [&[i32]; pm_lattice_pcd::FOLD_ARITY_16] =
            [&cur; pm_lattice_pcd::FOLD_ARITY_16];
        let Ok(res) = agg.fold_level(&good_c, &children) else {
            return -3;
        };
        if res.level != level as u32 || res.reset_linf_norm > pm_lattice_pcd::BALANCED_BASE16_NORM_RESET {
            return -4;
        }
        let Ok(rn) = u32::try_from(res.reset_linf_norm) else {
            return -4;
        };
        if rn > max_reset {
            max_reset = rn;
        }
        let Ok(next_plane) = pm_lattice_pcd::FoldBatch16Aggregator::next_digit_plane(&res.digits, 0)
        else {
            return -5;
        };
        cur = next_plane;
    }
    if !agg.is_complete() {
        return -6;
    }
    let out = unsafe { core::slice::from_raw_parts_mut(out_ptr, 16) };
    out[0..4].copy_from_slice(&(agg.current_level).to_le_bytes());
    out[4..8].copy_from_slice(&max_reset.to_le_bytes());
    out[8..12].copy_from_slice(&rejected.to_le_bytes());
    out[12..16].copy_from_slice(&(pm_lattice_pcd::LEAVES_DEPTH_5 as u32).to_le_bytes());
    max_reset as i32
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_wasm_pq_ratchet_step_verify(
    epoch: u64,
    tamper_ct: u32,
    out_ptr: *mut u8,
    out_len: usize,
) -> i32 {
    if out_len < 32 || !check_ptr_range(out_ptr.addr(), 32) {
        return -1;
    }
    if epoch == u64::MAX {
        return -2;
    }
    let root = [0x49u8; 32];
    let init_tr = [0x94u8; 32];
    let mut tx = pm_pq_onion::PqEpochRatchetChannel::new(root, init_tr, epoch);
    let mut rx = pm_pq_onion::PqEpochRatchetChannel::new(root, init_tr, epoch);
    let mut nonce = [0u8; 16];
    nonce[0..8].copy_from_slice(&epoch.to_be_bytes());
    nonce[8..16].copy_from_slice(&0x504D_5254_4348_3132u64.to_be_bytes());
    let mut ct = [0u8; pm_pq_onion::MLKEM768_CT_BYTES];
    let seed_b = (epoch & 0xFF) as u8;
    for (i, b) in ct.iter_mut().enumerate() {
        *b = seed_b.wrapping_add((i.wrapping_mul(37).wrapping_add(13)) as u8);
    }
    let ss_real = [0xA5u8; pm_pq_onion::MLKEM768_SS_BYTES];
    let Ok((frame, k_tx)) = tx.advance_send(&nonce, &ct, &ss_real) else {
        return -3;
    };
    let mut wire = [0u8; pm_pq_onion::PQ_RATCHET_PAYLOAD_LEN];
    if frame.encode(&mut wire) != Ok(pm_pq_onion::PQ_RATCHET_PAYLOAD_LEN) {
        return -4;
    }
    let out = unsafe { core::slice::from_raw_parts_mut(out_ptr, 32) };
    if tamper_ct != 0 {
        let mut bad_wire = wire;
        bad_wire[512] ^= 0x01;
        let ss_reject = [0x5Au8; pm_pq_onion::MLKEM768_SS_BYTES];
        if rx.advance_recv_bytes(&bad_wire, &ss_reject)
            != Err(pm_pq_onion::PqOnionError::MacVerificationFailed)
        {
            return -5;
        }
        let digest = pm_pq_onion::sha3_256(&bad_wire);
        out.copy_from_slice(&digest);
        return 2;
    }
    let Ok(k_rx) = rx.advance_recv_bytes(&wire, &ss_real) else {
        return -6;
    };
    if !pm_pq_onion::ct_eq_bytes(&k_tx, &k_rx) {
        return -7;
    }
    out.copy_from_slice(&k_tx);
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_wasm_rln_slash_extract_verify(
    epoch: u64,
    out_ptr: *mut u8,
    out_len: usize,
) -> i32 {
    if out_len < pm_rln_dht::SLASHING_RECEIPT_BYTES
        || !check_ptr_range(out_ptr.addr(), pm_rln_dht::SLASHING_RECEIPT_BYTES)
    {
        return -1;
    }
    let raw_a0 = 0x0A1B_2C3D_4E5F_6071u64 ^ epoch.wrapping_mul(0x9E37_79B9);
    let a0 = (raw_a0 % (pm_rln_dht::P61 - 1)) + 1;
    let a1 = ((0x0765_4321_FEDC_BA98u64 ^ epoch) % (pm_rln_dht::P61 - 1)) + 1;
    let mut peer_id = [0xDEu8; 32];
    peer_id[0..8].copy_from_slice(&epoch.to_be_bytes());
    let Ok(id_com) = pm_rln_dht::rln_id_commit_32(a0) else {
        return -2;
    };
    let x1 = 0x0011_2233_4455_6677u64;
    let x2 = 0x0088_99AA_BBCC_DDEEu64;
    let shares = pm_rln_dht::RlnSharePair {
        x1,
        y1: pm_rln_dht::fp61_add(a0, pm_rln_dht::fp61_mul(a1, x1)),
        x2,
        y2: pm_rln_dht::fp61_add(a0, pm_rln_dht::fp61_mul(a1, x2)),
    };
    let Ok(receipt) = pm_rln_dht::extract_rln_secret_and_receipt(epoch, peer_id, id_com, shares)
    else {
        return -3;
    };
    if pm_rln_dht::verify_slashing_receipt(&receipt).is_err() {
        return -4;
    }
    let mut reg = pm_consensus_dag::QuarantineRegistry::new();
    if reg.apply_verified_slashing_receipt(&receipt).is_err() || !reg.is_quarantined(&peer_id) {
        return -5;
    }
    let out = unsafe {
        core::slice::from_raw_parts_mut(out_ptr, pm_rln_dht::SLASHING_RECEIPT_BYTES)
    };
    out.copy_from_slice(&receipt);
    pm_rln_dht::SLASHING_RECEIPT_BYTES as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_wasm_fec_ge_adapt_step(p_gb_bps: u32, p_bg_bps: u32) -> i32 {
    pm_fec_transport::GilbertElliottFecController::parity_for_rates(p_gb_bps, p_bg_bps) as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_wasm_roofline_select_tile(smem_bytes: u32, max_invoc: u32) -> u64 {
    let hw = pm_wgsl_jit::RooflineHwModel {
        peak_gflops_q16: 1_000u64 << pm_wgsl_jit::Q16_SHIFT,
        mem_bw_gbps_q16: 100u64 << pm_wgsl_jit::Q16_SHIFT,
    };
    let Ok(selector) = pm_wgsl_jit::RooflineTileSelector::new(hw) else {
        return 0;
    };
    let problem = pm_wgsl_jit::RooflineProblem {
        m: 1_024,
        n: 1_024,
        k: 1_024,
        elem_bytes: 4,
        hw_smem_bytes: smem_bytes,
        hw_max_invoc: max_invoc,
    };
    let Ok(sel) = selector.select(&problem) else {
        return 0;
    };
    ((u64::from(sel.candidate.bm)) << 48)
        | ((u64::from(sel.candidate.bn)) << 32)
        | ((u64::from(sel.candidate.bk)) << 24)
        | ((sel.micro_batches.min(0xFF)) << 16)
        | (sel.per_batch_us.min(0xFFFF))
}

#[cfg(test)]
pub(crate) static COMPUTE_RT_TEST_GUARD: SpinLock<()> = SpinLock::new(());

#[cfg(test)]
pub(crate) static RENDER_RT_TEST_GUARD: SpinLock<()> = SpinLock::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sab_lifecycle_and_version_abi() {
        assert_eq!(pm_abi_version(), SAB_ABI_VERSION);
        assert_eq!(pm_sab_total_bytes(), SAB_TOTAL_BYTES);
    }

    #[test]
    fn prop_sab_exports_null_zero_max_and_misaligned() {
        assert_eq!(pm_abi_version(), 1);
        assert_eq!(pm_sab_total_bytes(), 5_115_904);
        assert_eq!(unsafe { pm_sab_init(core::ptr::null_mut(), 0) }, 0);
        assert_eq!(unsafe { pm_sab_init(core::ptr::null_mut(), usize::MAX) }, 0);
        assert_eq!(unsafe { pm_sab_validate(core::ptr::null(), 0) }, 0);
        assert_eq!(unsafe { pm_sab_validate(core::ptr::null(), usize::MAX) }, 0);
        assert_eq!(unsafe { pm_sab_get_plane_state(core::ptr::null(), 0) }, 0);
        assert_eq!(unsafe { pm_sab_get_plane_state(core::ptr::null(), usize::MAX) }, 0);

        let mut small = [0u8; 64];
        let mis = unsafe { small.as_mut_ptr().add(1) };
        assert_eq!(unsafe { pm_sab_init(mis, SAB_TOTAL_BYTES) }, 0);
        assert_eq!(unsafe { pm_sab_validate(mis, SAB_TOTAL_BYTES) }, 0);
        assert_eq!(unsafe { pm_sab_get_plane_state(mis, SAB_TOTAL_BYTES) }, 0);
        let top_page = core::ptr::without_provenance_mut::<u8>(usize::MAX & !4095);
        assert_eq!(unsafe { pm_sab_init(top_page, SAB_TOTAL_BYTES) }, 0);
        assert_eq!(unsafe { pm_sab_validate(top_page.cast_const(), SAB_TOTAL_BYTES) }, 0);
        assert_eq!(unsafe { pm_sab_get_plane_state(top_page.cast_const(), SAB_TOTAL_BYTES) }, 0);
    }

    #[test]
    fn test_wasm_zk_sumcheck_self_verify() -> Result<(), &'static str> {
        let mut out_a = [0u8; 16];
        let mut out_b = [0u8; 16];
        let bits = unsafe { pm_wasm_zk_sumcheck_self_verify(20, 0x42, out_a.as_mut_ptr(), 16) };
        if bits < 116 {
            return Err("soundness bits below 116");
        }
        let bits2 = unsafe { pm_wasm_zk_sumcheck_self_verify(20, 0x42, out_b.as_mut_ptr(), 16) };
        if bits != bits2 || out_a != out_b {
            return Err("zk sumcheck non-deterministic");
        }
        if unsafe { pm_wasm_zk_sumcheck_self_verify(20, 0x42, core::ptr::null_mut(), 16) } != -1 {
            return Err("null ptr accepted");
        }
        if unsafe { pm_wasm_zk_sumcheck_self_verify(20, 0x42, out_a.as_mut_ptr(), 8) } != -1 {
            return Err("short buf accepted");
        }
        if unsafe { pm_wasm_zk_sumcheck_self_verify(0, 0x42, out_a.as_mut_ptr(), 16) } != -2 {
            return Err("v=0 accepted");
        }
        Ok(())
    }

    #[test]
    fn test_wasm_latticefold16_batch_verify() -> Result<(), &'static str> {
        let mut out = [0u8; 16];
        let norm = unsafe { pm_wasm_latticefold16_batch_verify(7, out.as_mut_ptr(), 16) };
        if !(0..=8).contains(&norm) {
            return Err("reset norm exceeded 8");
        }
        let levels = u32::from_le_bytes([out[0], out[1], out[2], out[3]]);
        let rejected = u32::from_le_bytes([out[8], out[9], out[10], out[11]]);
        if levels != 5 || rejected != 1 {
            return Err("unexpected latticefold16 metadata");
        }
        if unsafe { pm_wasm_latticefold16_batch_verify(7, core::ptr::null_mut(), 16) } != -1 {
            return Err("null ptr accepted");
        }
        if unsafe { pm_wasm_latticefold16_batch_verify(7, out.as_mut_ptr(), 15) } != -1 {
            return Err("short buf accepted");
        }
        Ok(())
    }

    #[test]
    fn test_wasm_pq_ratchet_step_verify() -> Result<(), &'static str> {
        let mut k_ok = [0u8; 32];
        let mut k_bad = [0u8; 32];
        if unsafe { pm_wasm_pq_ratchet_step_verify(5, 0, k_ok.as_mut_ptr(), 32) } != 1 {
            return Err("clean ratchet failed");
        }
        if unsafe { pm_wasm_pq_ratchet_step_verify(5, 1, k_bad.as_mut_ptr(), 32) } != 2 {
            return Err("tampered ratchet not implicitly rejected");
        }
        if k_ok == k_bad {
            return Err("tampered ratchet produced same output");
        }
        if unsafe { pm_wasm_pq_ratchet_step_verify(u64::MAX, 0, k_ok.as_mut_ptr(), 32) } != -2 {
            return Err("u64::MAX epoch accepted");
        }
        if unsafe { pm_wasm_pq_ratchet_step_verify(5, 0, core::ptr::null_mut(), 32) } != -1 {
            return Err("null ptr accepted");
        }
        if unsafe { pm_wasm_pq_ratchet_step_verify(5, 0, k_ok.as_mut_ptr(), 31) } != -1 {
            return Err("short buf accepted");
        }
        Ok(())
    }

    #[test]
    fn test_wasm_rln_slash_extract_verify() -> Result<(), &'static str> {
        let mut receipt = [0u8; 128];
        let rc = unsafe { pm_wasm_rln_slash_extract_verify(42, receipt.as_mut_ptr(), 128) };
        if rc != 128 {
            return Err("receipt len != 128");
        }
        if receipt[0..4] != [0x50, 0x4D, 0x53, 0x4C] {
            return Err("bad receipt magic");
        }
        if unsafe { pm_wasm_rln_slash_extract_verify(42, core::ptr::null_mut(), 128) } != -1 {
            return Err("null ptr accepted");
        }
        if unsafe { pm_wasm_rln_slash_extract_verify(42, receipt.as_mut_ptr(), 127) } != -1 {
            return Err("short buf accepted");
        }
        Ok(())
    }

    #[test]
    fn test_wasm_fec_ge_adapt_step() -> Result<(), &'static str> {
        let r_clean = pm_wasm_fec_ge_adapt_step(0, 5_000);
        let r_burst = pm_wasm_fec_ge_adapt_step(300, 700);
        if r_clean != 4 {
            return Err("clean channel parity != 4");
        }
        if !(36..=64).contains(&r_burst) {
            return Err("burst channel parity out of 36..=64");
        }
        Ok(())
    }

    #[test]
    fn test_wasm_roofline_select_tile() -> Result<(), &'static str> {
        let packed = pm_wasm_roofline_select_tile(16_384, 256);
        if packed == 0 {
            return Err("roofline tile selection failed");
        }
        let bm = (packed >> 48) & 0xFFFF;
        let bn = (packed >> 32) & 0xFFFF;
        let bk = (packed >> 24) & 0xFF;
        let batches = (packed >> 16) & 0xFF;
        let per_us = packed & 0xFFFF;
        if bm == 0 || bn == 0 || bk == 0 || batches == 0 || per_us > 300 {
            return Err("invalid roofline packed output");
        }
        if pm_wasm_roofline_select_tile(1_024, 256) != 0 {
            return Err("undersized smem accepted");
        }
        if pm_wasm_roofline_select_tile(16_384, 0) != 0 {
            return Err("zero max_invoc accepted");
        }
        Ok(())
    }
}
