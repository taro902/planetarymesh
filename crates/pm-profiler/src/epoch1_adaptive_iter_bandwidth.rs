use crate::epoch0_adapter_limits::midpoint_elapsed_us;

pub const EPOCH1_BUDGET_US: u32 = 5_000;
pub const EPOCH1_BANDWIDTH_WINDOW_US: u32 = 2_500;
pub const EPOCH1_CACHE_STEP_COUNT: u32 = 5;
pub const EPOCH1_CACHE_STEP_WINDOW_US: u32 = 500;
pub const BANDWIDTH_PROBE_BYTES: usize = 16 * 1024 * 1024;

pub const CACHE_PROBE_WORKING_SETS_BYTES: [usize; 5] = [
    16_384,
    65_536,
    262_144,
    1_048_576,
    8_388_608,
];

pub const CACHE_KNEE_LATENCY_RATIO: f32 = 1.45;
pub const MIN_ADAPTIVE_ITERS: u32 = 1;
pub const MAX_ADAPTIVE_ITERS: u32 = 1_048_576;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CacheHierarchyEstimate {
    pub l1_est_bytes: usize,
    pub l2_est_bytes: usize,
    pub min_latency_ns: f32,
    pub dram_latency_ns: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Epoch1Report {
    pub effective_bandwidth_gbps: f32,
    pub measured_window_us: f64,
    pub calibrated_iterations: u32,
    pub cache: CacheHierarchyEstimate,
}

#[must_use]
pub fn adapt_iteration_count(
    prev_iters: u32,
    measured_us: f64,
    target_window_us: f64,
) -> u32 {
    let base = if prev_iters == 0 { 1u32 } else { prev_iters };
    if measured_us <= 1.0 || target_window_us <= 0.0 {
        let doubled = base.saturating_mul(2);
        return if doubled > MAX_ADAPTIVE_ITERS {
            MAX_ADAPTIVE_ITERS
        } else {
            doubled
        };
    }
    let ratio = target_window_us / measured_us;
    let clamped_ratio = if ratio < 0.25 {
        0.25
    } else if ratio > 8.0 {
        8.0
    } else {
        ratio
    };
    let next = ((base as f64) * clamped_ratio) as u32;
    if next < MIN_ADAPTIVE_ITERS {
        MIN_ADAPTIVE_ITERS
    } else if next > MAX_ADAPTIVE_ITERS {
        MAX_ADAPTIVE_ITERS
    } else {
        next
    }
}

#[must_use]
pub fn compute_effective_bandwidth_gbps(
    bytes_transferred: u64,
    floor_elapsed_us: f64,
    granularity_us: f32,
) -> f32 {
    let mid_us = midpoint_elapsed_us(floor_elapsed_us, granularity_us);
    if mid_us <= 0.0 || bytes_transferred == 0 {
        return 0.0;
    }
    let bytes_per_us = (bytes_transferred as f64) / mid_us;
    (bytes_per_us / 1_000.0) as f32
}

#[must_use]
pub fn detect_cache_knees(
    working_sets: &[usize; 5],
    latencies_ns: &[f32; 5],
) -> CacheHierarchyEstimate {
    let mut l1_bytes = working_sets[0];
    let mut l2_bytes = working_sets[2];
    let mut found_l1 = false;
    let mut found_l2 = false;

    let mut i = 1;
    while i < 5 {
        let prev = if latencies_ns[i - 1] > 0.1 {
            latencies_ns[i - 1]
        } else {
            0.1
        };
        let ratio = latencies_ns[i] / prev;
        if ratio >= CACHE_KNEE_LATENCY_RATIO {
            if !found_l1 {
                l1_bytes = working_sets[i - 1];
                found_l1 = true;
            } else if !found_l2 {
                l2_bytes = working_sets[i - 1];
                found_l2 = true;
            }
        }
        i += 1;
    }
    if found_l1 && !found_l2 {
        l2_bytes = working_sets[3];
    }

    CacheHierarchyEstimate {
        l1_est_bytes: l1_bytes,
        l2_est_bytes: l2_bytes,
        min_latency_ns: latencies_ns[0],
        dram_latency_ns: latencies_ns[4],
    }
}

#[must_use]
pub fn evaluate_epoch1(
    iterations: u32,
    bytes_per_iteration: u64,
    floor_elapsed_us: f64,
    granularity_us: f32,
    cache_latencies_ns: &[f32; 5],
) -> Epoch1Report {
    let total_bytes = (iterations as u64).saturating_mul(bytes_per_iteration);
    let mid_us = midpoint_elapsed_us(floor_elapsed_us, granularity_us);
    let gbps = compute_effective_bandwidth_gbps(total_bytes, floor_elapsed_us, granularity_us);
    let next_iters = adapt_iteration_count(iterations, mid_us, EPOCH1_BANDWIDTH_WINDOW_US as f64);
    let cache = detect_cache_knees(&CACHE_PROBE_WORKING_SETS_BYTES, cache_latencies_ns);

    Epoch1Report {
        effective_bandwidth_gbps: gbps,
        measured_window_us: mid_us,
        calibrated_iterations: next_iters,
        cache,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bandwidth_midpoint_and_cache_knee_detection() {
        let lats = [12.0f32, 13.0, 28.0, 32.0, 110.0];
        let rep = evaluate_epoch1(16, BANDWIDTH_PROBE_BYTES as u64, 2_500.0, 20.0, &lats);
        assert!(rep.effective_bandwidth_gbps > 100.0 && rep.effective_bandwidth_gbps < 115.0);
        assert_eq!(rep.cache.l1_est_bytes, 65_536);
        assert_eq!(rep.cache.l2_est_bytes, 1_048_576);
        assert_eq!(adapt_iteration_count(10, 500.0, 2_500.0), 50);
    }
}