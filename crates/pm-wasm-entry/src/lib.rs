#![cfg_attr(target_arch = "wasm32", no_std)]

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
}
