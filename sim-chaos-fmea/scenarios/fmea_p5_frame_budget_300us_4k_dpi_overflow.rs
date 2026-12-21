use pm_abi::{HistogramSummary256, SabControlPage};
use pm_telemetry_lockfree::{
    GPU_FRAME_BUDGET_US, GPU_MAX_DPR_Q8, GPU_MAX_HEIGHT_PX, GpuFrameBudgetPid,
    HistogramN2ReadbackCtrl, OCTAHEDRAL_WORST_CASE_ERROR_METERS, decode_oct_uv_to_unit,
    encode_lat_lon_deg_to_oct_uv, great_circle_error_meters, lat_lon_deg_to_unit_vec,
};

#[test]
fn fmea_p5_4k_high_dpi_clamped_to_1080p_and_300us_budget_enforced() {
    let mut pid = GpuFrameBudgetPid::new();
    let dir_4k = pid.update(false, 280, 3_840, 2_160, 768);
    assert!(dir_4k.should_render);
    assert_eq!(dir_4k.budget_us, GPU_FRAME_BUDGET_US);
    assert_eq!(dir_4k.effective_dpr_q8, GPU_MAX_DPR_Q8);
    assert!(dir_4k.target_height_px <= GPU_MAX_HEIGHT_PX);

    let mut cur = dir_4k;
    for _ in 0..10 {
        cur = pid.update(false, 520, 3_840, 2_160, 768);
    }
    assert!(cur.lod_level >= 2);
    assert!(cur.target_height_px <= GPU_MAX_HEIGHT_PX);

    let hidden = pid.update(true, 0, 3_840, 2_160, 768);
    assert!(!hidden.should_render);
    assert_eq!(hidden.budget_us, 0);

    let ctrl = SabControlPage::new_initialized();
    let mut hist = HistogramN2ReadbackCtrl::new();
    let Ok((slot, seq)) = hist.begin_gpu_frame(Some(&ctrl)) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(hist.submit_async_map(slot), Ok(()));
    let mut s = HistogramSummary256::zeroed();
    s.frame_seq = seq;
    s.gpu_pass_total_us = 295;
    assert_eq!(hist.on_map_async_resolved(slot, s, Some(&ctrl)), Ok(()));
    assert_eq!(hist.consume_completed_n2(), Ok(s));

    let orig = lat_lon_deg_to_unit_vec(-6.2088, 106.8456);
    let oct = encode_lat_lon_deg_to_oct_uv(-6.2088, 106.8456);
    let err = great_circle_error_meters(orig, decode_oct_uv_to_unit(oct));
    assert!(err <= OCTAHEDRAL_WORST_CASE_ERROR_METERS);
}