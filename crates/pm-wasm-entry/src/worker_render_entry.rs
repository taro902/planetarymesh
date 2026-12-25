use pm_abi::{HistogramSummary256, control_page_from_ptr};
use pm_telemetry_lockfree::{
    GpuFrameBudgetPid, GpuFrameDirective, HistogramN2ReadbackCtrl, TripleBufferConsumer,
    encode_lat_lon_deg_to_oct_uv,
};

use crate::{SpinLock, check_ptr_range};

pub struct RenderWorkerRuntime {
    pub pid: GpuFrameBudgetPid,
    pub hist_ctrl: HistogramN2ReadbackCtrl,
}

impl RenderWorkerRuntime {
    #[must_use]
    pub const fn new_default() -> Self {
        Self {
            pid: GpuFrameBudgetPid::new(),
            hist_ctrl: HistogramN2ReadbackCtrl::new(),
        }
    }

    #[must_use]
    pub fn step_pid(
        &mut self,
        visibility_hidden: bool,
        measured_gpu_us: u32,
        css_w: u32,
        css_h: u32,
        dpr_q8: u16,
    ) -> GpuFrameDirective {
        self.pid
            .update(visibility_hidden, measured_gpu_us, css_w, css_h, dpr_q8)
    }
}

static RENDER_RT: SpinLock<RenderWorkerRuntime> = SpinLock::new(RenderWorkerRuntime::new_default());

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_render_acquire_plane(
    sab_ptr: *const u8,
    sab_len: usize,
    out_epoch: *mut u32,
) -> u32 {
    let Ok(ctrl) = (unsafe { control_page_from_ptr(sab_ptr, sab_len) }) else {
        return u32::MAX;
    };
    let mut consumer = TripleBufferConsumer::from_control_page(ctrl);
    let Ok(acq) = consumer.acquire_latest_plane() else {
        return u32::MAX;
    };
    if check_ptr_range(out_epoch.addr(), core::mem::size_of::<u32>()) {
        unsafe {
            out_epoch.write_unaligned(acq.epoch_seq);
        }
    }
    let plane_u32 = acq.read_plane.as_u32();
    let swapped_flag = if acq.swapped { 1u32 << 8 } else { 0 };
    plane_u32 | swapped_flag
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_render_step_frame_pid(
    visibility_hidden: u32,
    measured_gpu_us: u32,
    css_w: u32,
    css_h: u32,
    dpr_q8: u16,
    out_directive_u32x6: *mut u32,
) -> u32 {
    if !check_ptr_range(out_directive_u32x6.addr(), 6 * core::mem::size_of::<u32>()) {
        return 0;
    }
    let mut rt = RENDER_RT.lock();
    let dir = rt.step_pid(
        visibility_hidden != 0,
        measured_gpu_us,
        css_w,
        css_h,
        dpr_q8,
    );
    let words = [
        if dir.should_render { 1 } else { 0 },
        dir.budget_us,
        dir.target_width_px,
        dir.target_height_px,
        (dir.resolution_scale_q12 as u32) | ((dir.lod_level as u32) << 16),
        dir.max_visible_arcs,
    ];
    let mut i = 0usize;
    while i < 6 {
        unsafe {
            out_directive_u32x6.add(i).write_unaligned(words[i]);
        }
        i += 1;
    }
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn pm_render_pack_oct_lat_lon(lat_deg: f64, lon_deg: f64) -> u32 {
    encode_lat_lon_deg_to_oct_uv(lat_deg, lon_deg)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_render_histogram_begin_frame(
    sab_ptr: *const u8,
    sab_len: usize,
) -> u32 {
    let ctrl_opt = if sab_ptr.is_null() {
        None
    } else {
        unsafe { control_page_from_ptr(sab_ptr, sab_len) }.ok()
    };
    let mut rt = RENDER_RT.lock();
    match rt.hist_ctrl.begin_gpu_frame(ctrl_opt) {
        Ok((slot, seq)) => (slot as u32) | (seq << 1),
        Err(_) => u32::MAX,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pm_render_histogram_resolve_map(
    sab_ptr: *const u8,
    sab_len: usize,
    slot: u32,
    raw_summary_256_ptr: *const u8,
) -> u32 {
    if !check_ptr_range(raw_summary_256_ptr.addr(), 256) {
        return 0;
    }
    let slice = unsafe { core::slice::from_raw_parts(raw_summary_256_ptr, 256) };
    let mut arr = [0u8; 256];
    arr.copy_from_slice(slice);
    let summary = HistogramSummary256::from_le_bytes(&arr);
    let ctrl_opt = if sab_ptr.is_null() {
        None
    } else {
        unsafe { control_page_from_ptr(sab_ptr, sab_len) }.ok()
    };
    let mut rt = RENDER_RT.lock();
    if rt
        .hist_ctrl
        .on_map_async_resolved(slot as usize, summary, ctrl_opt)
        .is_ok()
    {
        1
    } else {
        0
    }
}

#[cfg(test)]
pub(crate) fn reset_render_rt_for_test() {
    let mut rt = RENDER_RT.lock();
    *rt = RenderWorkerRuntime::new_default();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_entry_pid_hidden_zero_and_oct_pack() {
        let mut rt = RenderWorkerRuntime::new_default();
        let hidden = rt.step_pid(true, 0, 3_840, 2_160, 512);
        assert!(!hidden.should_render);
        assert_eq!(hidden.budget_us, 0);

        let visible = rt.step_pid(false, 260, 3_840, 2_160, 512);
        assert!(visible.should_render);
        assert_eq!(visible.budget_us, 300);
        assert!(visible.target_height_px <= 1_080);

        let oct = pm_render_pack_oct_lat_lon(-6.2088, 106.8456);
        assert_ne!(oct, 0);
    }

    #[test]
    fn render_entry_handles_unaligned_directive_pointer() {
        let _guard = crate::RENDER_RT_TEST_GUARD.lock();
        reset_render_rt_for_test();
        let mut buf = [0u8; 32];
        let ptr = unsafe { buf.as_mut_ptr().add(1).cast::<u32>() };
        assert_eq!(unsafe { pm_render_step_frame_pid(0, 250, 1_920, 1_080, 256, ptr) }, 1);
        let should_render = unsafe { ptr.read_unaligned() };
        assert_eq!(should_render, 1);
        reset_render_rt_for_test();
    }

    #[test]
    fn prop_render_exports_adversarial_c_abi_bounds() {
        let _guard = crate::RENDER_RT_TEST_GUARD.lock();
        reset_render_rt_for_test();
        assert_eq!(unsafe { pm_render_acquire_plane(core::ptr::null(), 0, core::ptr::null_mut()) }, u32::MAX);
        assert_eq!(unsafe { pm_render_acquire_plane(core::ptr::null(), usize::MAX, core::ptr::null_mut()) }, u32::MAX);
        assert_eq!(unsafe { pm_render_step_frame_pid(0, 0, 0, 0, 0, core::ptr::null_mut()) }, 0);
        assert_eq!(unsafe { pm_render_step_frame_pid(u32::MAX, u32::MAX, u32::MAX, u32::MAX, u16::MAX, core::ptr::null_mut()) }, 0);
        let _ = pm_render_pack_oct_lat_lon(f64::NAN, f64::NAN);
        let _ = pm_render_pack_oct_lat_lon(f64::INFINITY, f64::NEG_INFINITY);
        let _ = pm_render_pack_oct_lat_lon(-90.0, 180.0);
        let _ = unsafe { pm_render_histogram_begin_frame(core::ptr::null(), 0) };
        let _ = unsafe { pm_render_histogram_begin_frame(core::ptr::null(), usize::MAX) };
        assert_eq!(unsafe { pm_render_histogram_resolve_map(core::ptr::null(), 0, 0, core::ptr::null()) }, 0);
        let sum = [0u8; 256];
        let _ = unsafe { pm_render_histogram_resolve_map(core::ptr::null(), usize::MAX, u32::MAX, sum.as_ptr()) };
        assert_eq!(unsafe { pm_render_histogram_resolve_map(core::ptr::null(), 0, 0, sum.as_ptr()) }, 0);
        reset_render_rt_for_test();
    }
}