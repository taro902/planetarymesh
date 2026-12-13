use crate::epoch0_adapter_limits::midpoint_elapsed_us;

pub const EPOCH2_BUDGET_US: u32 = 5_000;
pub const EPOCH2_FMA_WINDOW_US: u32 = 2_500;
pub const EPOCH2_SUBGROUP_STEPS: u32 = 5;
pub const EPOCH2_SUBGROUP_STEP_US: u32 = 500;

pub const FMA_FLOPS_PER_ITER_PER_THREAD: u64 = 128;
pub const SUBGROUP_CANDIDATE_STRIDES: [u32; 5] = [4, 8, 16, 32, 64];
pub const SUBGROUP_CLIFF_RATIO: f32 = 1.25;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Epoch2Report {
    pub peak_fp32_gflops: f32,
    pub ridge_point_flops_per_byte: f32,
    pub detected_subgroup_size: u32,
    pub estimated_compute_units: u32,
}

#[must_use]
pub fn compute_peak_gflops(
    active_threads: u32,
    iterations: u32,
    floor_elapsed_us: f64,
    granularity_us: f32,
) -> f32 {
    let mid_us = midpoint_elapsed_us(floor_elapsed_us, granularity_us);
    if mid_us <= 0.0 || active_threads == 0 || iterations == 0 {
        return 0.0;
    }
    let total_flops = (active_threads as u64)
        .saturating_mul(iterations as u64)
        .saturating_mul(FMA_FLOPS_PER_ITER_PER_THREAD);
    let flops_per_us = (total_flops as f64) / mid_us;
    (flops_per_us / 1_000.0) as f32
}

#[must_use]
pub fn compute_ridge_point(peak_fp32_gflops: f32, effective_bandwidth_gbps: f32) -> f32 {
    if effective_bandwidth_gbps <= 0.001 {
        return 0.0;
    }
    peak_fp32_gflops / effective_bandwidth_gbps
}

#[must_use]
pub fn detect_subgroup_width(stride_times_us: &[f32; 5]) -> u32 {
    let mut i = 1;
    while i < 5 {
        let cur = if stride_times_us[i] > 0.1 {
            stride_times_us[i]
        } else {
            0.1
        };
        let drop_ratio = stride_times_us[i - 1] / cur;
        if drop_ratio >= SUBGROUP_CLIFF_RATIO {
            let candidate = SUBGROUP_CANDIDATE_STRIDES[i];
            return if candidate < 8 { 8 } else { candidate };
        }
        i += 1;
    }
    32
}

#[must_use]
pub fn estimate_compute_units(
    peak_fp32_gflops: f32,
    subgroup_size: u32,
    assumed_clock_ghz: f32,
) -> u32 {
    let lanes = if subgroup_size < 8 { 8 } else { subgroup_size };
    let clk = if assumed_clock_ghz < 0.25 {
        1.2
    } else {
        assumed_clock_ghz
    };
    let gflops_per_cu = (lanes as f32) * 2.0 * clk;
    if gflops_per_cu <= 0.0 {
        return 1;
    }
    let cu = (peak_fp32_gflops / gflops_per_cu) as u32;
    if cu == 0 { 1 } else { cu }
}

#[must_use]
pub fn evaluate_epoch2(
    active_threads: u32,
    iterations: u32,
    floor_elapsed_us: f64,
    granularity_us: f32,
    effective_bandwidth_gbps: f32,
    subgroup_stride_times_us: &[f32; 5],
) -> Epoch2Report {
    let gflops = compute_peak_gflops(active_threads, iterations, floor_elapsed_us, granularity_us);
    let ridge = compute_ridge_point(gflops, effective_bandwidth_gbps);
    let subgroup = detect_subgroup_width(subgroup_stride_times_us);
    let cus = estimate_compute_units(gflops, subgroup, 1.5);

    Epoch2Report {
        peak_fp32_gflops: gflops,
        ridge_point_flops_per_byte: ridge,
        detected_subgroup_size: subgroup,
        estimated_compute_units: cus,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roofline_ridge_and_subgroup_cliff_detection() {
        let times_w32 = [480.0f32, 475.0, 470.0, 260.0, 255.0];
        let rep = evaluate_epoch2(65_536, 2_000, 2_500.0, 20.0, 200.0, &times_w32);
        assert_eq!(rep.detected_subgroup_size, 32);
        assert!(rep.peak_fp32_gflops > 6_000.0);
        assert!(rep.ridge_point_flops_per_byte > 30.0);
        assert!(rep.estimated_compute_units >= 1);

        let times_w64 = [480.0f32, 478.0, 476.0, 472.0, 250.0];
        assert_eq!(detect_subgroup_width(&times_w64), 64);
    }
}