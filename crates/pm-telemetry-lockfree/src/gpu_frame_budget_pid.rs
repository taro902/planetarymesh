use pm_abi::{GPU_FRAME_BUDGET_US as ABI_BUDGET_US, RESOLUTION_SCALE_ONE_Q12};

pub const GPU_FRAME_BUDGET_US: u32 = ABI_BUDGET_US;
pub const GPU_BUDGET_STAGE_US: [u32; 7] = [10, 22, 48, 52, 78, 72, 18];
pub const GPU_SCALE_ONE_Q12: u16 = RESOLUTION_SCALE_ONE_Q12;
pub const GPU_MIN_SCALE_Q12: u16 = 1_024;
pub const GPU_MAX_HEIGHT_PX: u32 = 1_080;
pub const GPU_MAX_DPR_Q8: u16 = 384;
pub const GPU_BASE_MAX_ARCS: u32 = 16_384;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuFrameDirective {
    pub should_render: bool,
    pub budget_us: u32,
    pub target_width_px: u32,
    pub target_height_px: u32,
    pub resolution_scale_q12: u16,
    pub effective_dpr_q8: u16,
    pub lod_level: u8,
    pub max_visible_arcs: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpuFrameBudgetPid {
    setpoint_us: f32,
    kp: f32,
    ki: f32,
    kd: f32,
    integral: f32,
    prev_error: f32,
    scale_f32: f32,
    lod_level: u8,
    over_budget_streak: u32,
    under_budget_streak: u32,
}

impl GpuFrameBudgetPid {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            setpoint_us: (GPU_FRAME_BUDGET_US as f32) * 0.92,
            kp: 0.000_8,
            ki: 0.000_2,
            kd: 0.000_15,
            integral: 0.0,
            prev_error: 0.0,
            scale_f32: 1.0,
            lod_level: 0,
            over_budget_streak: 0,
            under_budget_streak: 0,
        }
    }

    #[must_use]
    pub fn update(
        &mut self,
        visibility_hidden: bool,
        measured_gpu_us: u32,
        css_width_px: u32,
        css_height_px: u32,
        native_dpr_q8: u16,
    ) -> GpuFrameDirective {
        if visibility_hidden {
            return GpuFrameDirective {
                should_render: false,
                budget_us: 0,
                target_width_px: 0,
                target_height_px: 0,
                resolution_scale_q12: GPU_MIN_SCALE_Q12,
                effective_dpr_q8: 256,
                lod_level: 3,
                max_visible_arcs: 0,
            };
        }

        let err = self.setpoint_us - (measured_gpu_us as f32);
        let next_int = self.integral + err;
        self.integral = if next_int < -500.0 {
            -500.0
        } else if next_int > 500.0 {
            500.0
        } else {
            next_int
        };
        let deriv = err - self.prev_error;
        self.prev_error = err;

        let u = self.kp * err + self.ki * self.integral + self.kd * deriv;
        let next_scale = self.scale_f32 + u;
        self.scale_f32 = if next_scale < 0.25 {
            0.25
        } else if next_scale > 1.0 {
            1.0
        } else {
            next_scale
        };

        if measured_gpu_us > GPU_FRAME_BUDGET_US {
            self.over_budget_streak = self.over_budget_streak.saturating_add(1);
            self.under_budget_streak = 0;
            if self.over_budget_streak >= 3 && self.lod_level < 3 {
                self.lod_level += 1;
                self.over_budget_streak = 0;
            }
        } else if measured_gpu_us < 220 {
            self.under_budget_streak = self.under_budget_streak.saturating_add(1);
            self.over_budget_streak = 0;
            if self.under_budget_streak >= 15 && self.lod_level > 0 {
                self.lod_level -= 1;
                self.under_budget_streak = 0;
            }
        } else {
            self.over_budget_streak = 0;
            self.under_budget_streak = 0;
        }

        let eff_dpr = if native_dpr_q8 > GPU_MAX_DPR_Q8 {
            GPU_MAX_DPR_Q8
        } else if native_dpr_q8 < 256 {
            256
        } else {
            native_dpr_q8
        };

        let raw_w = ((css_width_px as u64) * (eff_dpr as u64)) >> 8;
        let raw_h = ((css_height_px as u64) * (eff_dpr as u64)) >> 8;

        let cap_scale_q12: u16 = if raw_h > (GPU_MAX_HEIGHT_PX as u64) && raw_h > 0 {
            (((GPU_MAX_HEIGHT_PX as u64) * (GPU_SCALE_ONE_Q12 as u64)) / raw_h) as u16
        } else {
            GPU_SCALE_ONE_Q12
        };

        let pid_scale_q12 =
            ((self.scale_f32 * (GPU_SCALE_ONE_Q12 as f32)) as u16).clamp(GPU_MIN_SCALE_Q12, GPU_SCALE_ONE_Q12);
        let final_scale_q12 = pid_scale_q12.min(cap_scale_q12).max(GPU_MIN_SCALE_Q12);

        let target_w = (((raw_w * (final_scale_q12 as u64)) >> 12).min(u32::MAX as u64) as u32)
            .max(160);
        let target_h = (((raw_h * (final_scale_q12 as u64)) >> 12) as u32)
            .min(GPU_MAX_HEIGHT_PX)
            .max(90);

        let max_arcs = GPU_BASE_MAX_ARCS >> (self.lod_level as u32);

        GpuFrameDirective {
            should_render: true,
            budget_us: GPU_FRAME_BUDGET_US,
            target_width_px: target_w,
            target_height_px: target_h,
            resolution_scale_q12: final_scale_q12,
            effective_dpr_q8: eff_dpr,
            lod_level: self.lod_level,
            max_visible_arcs: max_arcs,
        }
    }
}

impl Default for GpuFrameBudgetPid {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_pid_clamps_4k_dpi_to_1080p_zeros_hidden_and_sheds_lod_above_300us() {
        let mut pid = GpuFrameBudgetPid::new();
        let hidden = pid.update(true, 0, 3_840, 2_160, 512);
        assert!(!hidden.should_render);
        assert_eq!(hidden.budget_us, 0);

        let high_dpi = pid.update(false, 250, 2_560, 1_440, 512);
        assert!(high_dpi.should_render);
        assert_eq!(high_dpi.effective_dpr_q8, GPU_MAX_DPR_Q8);
        assert!(high_dpi.target_height_px <= GPU_MAX_HEIGHT_PX);

        let mut last = high_dpi;
        for _ in 0..8 {
            last = pid.update(false, 480, 1_920, 1_080, 256);
        }
        assert!(last.lod_level >= 1);
        assert!(last.resolution_scale_q12 < GPU_SCALE_ONE_Q12);
        assert!(last.max_visible_arcs < GPU_BASE_MAX_ARCS);
    }

    #[test]
    fn gpu_pid_saturates_extreme_width_without_wrapping() {
        let mut pid = GpuFrameBudgetPid::new();
        let dir = pid.update(false, 250, u32::MAX, 100, GPU_MAX_DPR_Q8);
        assert!(dir.should_render);
        assert_eq!(dir.target_width_px, u32::MAX);
    }
}