pub const EPOCH0_BUDGET_US: u32 = 1_000;
pub const OOM_PROBE_SLAB_BYTES: usize = 16 * 1024 * 1024;
pub const MIN_PORTABLE_SMEM_BYTES: u32 = 16_384;
pub const MIN_PORTABLE_WG_INVOCATIONS: u32 = 256;
pub const MIN_PORTABLE_STORAGE_BUFFER_BYTES: u64 = 134_217_728;

pub const TIMER_MIN_GRANULARITY_US: f32 = 5.0;
pub const TIMER_STANDARD_CEILING_US: f32 = 100.0;
pub const TIMER_RFP_THRESHOLD_US: f32 = 500.0;
pub const TIMER_RFP_GRANULARITY_US: f32 = 1_000.0;
pub const PRIMARY_WINDOW_US: f32 = 2_500.0;
pub const RFP_COARSE_WINDOW_US: f32 = 4_000.0;
pub const ASYNC_RFP_FINE_WINDOWS: u32 = 4;
pub const ASYNC_RFP_WINDOW_US: f32 = 20_000.0;
pub const ASYNC_RFP_FINE_TOTAL_US: u32 = 80_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Epoch0Error {
    OomProbe16MiBFailed,
    InsufficientWorkgroupStorage { actual: u32, minimum: u32 },
    InsufficientWorkgroupInvocations { actual: u32, minimum: u32 },
    InsufficientStorageBufferSize { actual: u64, minimum: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdapterLimitsInput {
    pub max_storage_buffer_binding_size: u64,
    pub max_buffer_size: u64,
    pub max_compute_workgroup_storage_size: u32,
    pub max_compute_invocations_per_workgroup: u32,
    pub max_compute_workgroup_size_x: u32,
    pub max_compute_workgroup_size_y: u32,
    pub max_compute_workgroup_size_z: u32,
    pub min_storage_buffer_offset_alignment: u32,
    pub oom_probe_16mib_passed: bool,
    pub has_shader_f16: bool,
    pub has_subgroups: bool,
    pub has_timestamp_query: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimerPrecisionProfile {
    pub observed_granularity_us: f32,
    pub requires_async_rfp_fine_pass: bool,
    pub primary_window_us: f32,
    pub boot_worst_case_rel_error: f32,
    pub fine_pass_worst_case_rel_error: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Epoch0Report {
    pub effective_smem_bytes: u32,
    pub effective_max_invocations: u32,
    pub max_storage_binding_bytes: u64,
    pub storage_offset_alignment: u32,
    pub has_shader_f16: bool,
    pub has_subgroups: bool,
    pub has_timestamp_query: bool,
    pub timer: TimerPrecisionProfile,
}

#[must_use]
pub fn measure_timer_granularity_us(monotonic_samples_us: &[f64]) -> f32 {
    let mut min_positive_delta: f64 = TIMER_RFP_GRANULARITY_US as f64;
    let mut found_step = false;
    let mut i = 1;
    while i < monotonic_samples_us.len() {
        let delta = monotonic_samples_us[i] - monotonic_samples_us[i - 1];
        if delta > 0.0 && (!found_step || delta < min_positive_delta) {
            min_positive_delta = delta;
            found_step = true;
        }
        i += 1;
    }
    if !found_step {
        return TIMER_STANDARD_CEILING_US;
    }
    let dt = min_positive_delta as f32;
    if dt < TIMER_MIN_GRANULARITY_US {
        TIMER_MIN_GRANULARITY_US
    } else if dt > TIMER_RFP_GRANULARITY_US {
        TIMER_RFP_GRANULARITY_US
    } else {
        dt
    }
}

#[must_use]
pub const fn midpoint_elapsed_us(floor_elapsed_us: f64, granularity_us: f32) -> f64 {
    let safe_floor = if floor_elapsed_us < 0.0 {
        0.0
    } else {
        floor_elapsed_us
    };
    safe_floor + (granularity_us as f64) * 0.5
}

#[must_use]
pub const fn relative_timer_error(window_us: f64, granularity_us: f32) -> f32 {
    if window_us <= 0.0 {
        return 1.0;
    }
    (((granularity_us as f64) * 0.5) / window_us) as f32
}

#[must_use]
pub fn evaluate_epoch0(
    limits: AdapterLimitsInput,
    timer_samples_us: &[f64],
) -> Result<Epoch0Report, Epoch0Error> {
    if !limits.oom_probe_16mib_passed {
        return Err(Epoch0Error::OomProbe16MiBFailed);
    }
    if limits.max_compute_workgroup_storage_size < MIN_PORTABLE_SMEM_BYTES {
        return Err(Epoch0Error::InsufficientWorkgroupStorage {
            actual: limits.max_compute_workgroup_storage_size,
            minimum: MIN_PORTABLE_SMEM_BYTES,
        });
    }
    if limits.max_compute_invocations_per_workgroup < MIN_PORTABLE_WG_INVOCATIONS {
        return Err(Epoch0Error::InsufficientWorkgroupInvocations {
            actual: limits.max_compute_invocations_per_workgroup,
            minimum: MIN_PORTABLE_WG_INVOCATIONS,
        });
    }
    if limits.max_storage_buffer_binding_size < MIN_PORTABLE_STORAGE_BUFFER_BYTES {
        return Err(Epoch0Error::InsufficientStorageBufferSize {
            actual: limits.max_storage_buffer_binding_size,
            minimum: MIN_PORTABLE_STORAGE_BUFFER_BYTES,
        });
    }

    let dt = measure_timer_granularity_us(timer_samples_us);
    let rfp = dt >= TIMER_RFP_THRESHOLD_US;
    let boot_window = if rfp {
        RFP_COARSE_WINDOW_US
    } else {
        PRIMARY_WINDOW_US
    };
    let boot_err = relative_timer_error(boot_window as f64, dt);
    let fine_err = if rfp {
        relative_timer_error(ASYNC_RFP_WINDOW_US as f64, dt)
    } else {
        boot_err
    };

    let alignment = if limits.min_storage_buffer_offset_alignment < 256 {
        256
    } else {
        limits.min_storage_buffer_offset_alignment
    };

    Ok(Epoch0Report {
        effective_smem_bytes: limits.max_compute_workgroup_storage_size,
        effective_max_invocations: limits.max_compute_invocations_per_workgroup,
        max_storage_binding_bytes: limits.max_storage_buffer_binding_size,
        storage_offset_alignment: alignment,
        has_shader_f16: limits.has_shader_f16,
        has_subgroups: limits.has_subgroups,
        has_timestamp_query: limits.has_timestamp_query,
        timer: TimerPrecisionProfile {
            observed_granularity_us: dt,
            requires_async_rfp_fine_pass: rfp,
            primary_window_us: boot_window,
            boot_worst_case_rel_error: boot_err,
            fine_pass_worst_case_rel_error: fine_err,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_coarsening_midpoint_and_rfp_fine_pass_bounds() {
        let samples_5us = [0.0, 0.0, 5.0, 5.0, 10.0, 15.0];
        assert_eq!(measure_timer_granularity_us(&samples_5us), 5.0);
        assert!((relative_timer_error(2_500.0, 5.0) - 0.001).abs() < 1e-6);
        assert!((relative_timer_error(2_500.0, 20.0) - 0.004).abs() < 1e-6);
        assert!((relative_timer_error(2_500.0, 100.0) - 0.02).abs() < 1e-6);

        let samples_rfp = [1000.0, 1000.0, 2000.0, 3000.0];
        let limits = AdapterLimitsInput {
            max_storage_buffer_binding_size: 256 * 1024 * 1024,
            max_buffer_size: 512 * 1024 * 1024,
            max_compute_workgroup_storage_size: 16_384,
            max_compute_invocations_per_workgroup: 256,
            max_compute_workgroup_size_x: 256,
            max_compute_workgroup_size_y: 256,
            max_compute_workgroup_size_z: 64,
            min_storage_buffer_offset_alignment: 256,
            oom_probe_16mib_passed: true,
            has_shader_f16: true,
            has_subgroups: false,
            has_timestamp_query: false,
        };
        let Ok(rep) = evaluate_epoch0(limits, &samples_rfp) else {
            assert_eq!(0, 1);
            return;
        };
        assert!(rep.timer.requires_async_rfp_fine_pass);
        assert!((rep.timer.boot_worst_case_rel_error - 0.125).abs() < 1e-6);
        assert!((rep.timer.fine_pass_worst_case_rel_error - 0.025).abs() < 1e-6);
        assert!((midpoint_elapsed_us(2_000.0, 100.0) - 2_050.0).abs() < 1e-9);
    }
}