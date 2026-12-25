pub const QUARTZ_MAX_SKEW_PPM: f64 = 100.0;
pub const RLS_FORGETTING_LAMBDA: f64 = 0.98;
pub const RLS_WINDOW_COUNT: usize = 10;
pub const RLS_WINDOW_DURATION_US: u64 = 6_000_000;
pub const NTP_JUMP_RESET_US: i64 = 500_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OwdFilterOutput {
    pub raw_owd_us: i64,
    pub corrected_owd_us: f64,
    pub queuing_delay_us: i64,
    pub estimated_skew_ppm: f64,
    pub ntp_jump_detected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RlsQuartzSkewOwdFilter {
    initialized: bool,
    epoch_start_us: u64,
    last_corrected_owd_us: f64,
    theta_beta_us: f64,
    theta_alpha_ppm: f64,
    p00: f64,
    p01: f64,
    p10: f64,
    p11: f64,
    window_mins: [f64; RLS_WINDOW_COUNT],
    window_valid: [bool; RLS_WINDOW_COUNT],
    current_window_idx: usize,
    current_window_start_us: u64,
    ntp_reset_count: u32,
}

impl RlsQuartzSkewOwdFilter {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            initialized: false,
            epoch_start_us: 0,
            last_corrected_owd_us: 0.0,
            theta_beta_us: 0.0,
            theta_alpha_ppm: 0.0,
            p00: 1.0e6,
            p01: 0.0,
            p10: 0.0,
            p11: 1.0e2,
            window_mins: [0.0; RLS_WINDOW_COUNT],
            window_valid: [false; RLS_WINDOW_COUNT],
            current_window_idx: 0,
            current_window_start_us: 0,
            ntp_reset_count: 0,
        }
    }

    #[must_use]
    pub const fn estimated_skew_ppm(&self) -> f64 {
        self.theta_alpha_ppm
    }

    #[must_use]
    pub const fn ntp_reset_count(&self) -> u32 {
        self.ntp_reset_count
    }

    fn reset_state(&mut self, now_us: u64, initial_owd_us: f64) {
        self.initialized = true;
        self.epoch_start_us = now_us;
        self.last_corrected_owd_us = initial_owd_us;
        self.theta_beta_us = initial_owd_us;
        self.theta_alpha_ppm = 0.0;
        self.p00 = 1.0e6;
        self.p01 = 0.0;
        self.p10 = 0.0;
        self.p11 = 1.0e2;
        self.window_mins = [initial_owd_us; RLS_WINDOW_COUNT];
        self.window_valid = [false; RLS_WINDOW_COUNT];
        self.current_window_idx = 0;
        self.window_valid[0] = true;
        self.current_window_start_us = now_us;
    }

    fn advance_windows(&mut self, now_us: u64, corrected_owd_us: f64) {
        let elapsed = now_us.saturating_sub(self.current_window_start_us);
        if elapsed >= RLS_WINDOW_DURATION_US {
            let steps = (elapsed / RLS_WINDOW_DURATION_US) as usize;
            let clamped = steps.min(RLS_WINDOW_COUNT);
            let mut s = 0;
            while s < clamped {
                self.current_window_idx = (self.current_window_idx + 1) % RLS_WINDOW_COUNT;
                self.window_valid[self.current_window_idx] = false;
                s += 1;
            }
            self.current_window_start_us = now_us;
        }
        let idx = self.current_window_idx;
        if !self.window_valid[idx] || corrected_owd_us < self.window_mins[idx] {
            self.window_mins[idx] = corrected_owd_us;
            self.window_valid[idx] = true;
        }
    }

    #[must_use]
    fn base_delay_us(&self) -> f64 {
        let mut found = false;
        let mut min_val = 0.0;
        let mut i = 0;
        while i < RLS_WINDOW_COUNT {
            if self.window_valid[i] && (!found || self.window_mins[i] < min_val) {
                min_val = self.window_mins[i];
                found = true;
            }
            i += 1;
        }
        min_val
    }

    #[must_use]
    pub fn observe(&mut self, now_us: u64, raw_owd_us: i64) -> OwdFilterOutput {
        let y = raw_owd_us as f64;
        if !self.initialized {
            self.reset_state(now_us, y);
            return OwdFilterOutput {
                raw_owd_us,
                corrected_owd_us: y,
                queuing_delay_us: 0,
                estimated_skew_ppm: 0.0,
                ntp_jump_detected: false,
            };
        }

        let t_s = (now_us.saturating_sub(self.epoch_start_us) as f64) * 1.0e-6;
        let predicted = self.theta_beta_us + self.theta_alpha_ppm * t_s;
        let innovation = y - predicted;
        let abs_innov = if innovation < 0.0 {
            -innovation
        } else {
            innovation
        };

        if abs_innov > (NTP_JUMP_RESET_US as f64) {
            self.ntp_reset_count = self.ntp_reset_count.saturating_add(1);
            self.reset_state(now_us, y);
            return OwdFilterOutput {
                raw_owd_us,
                corrected_owd_us: y,
                queuing_delay_us: 0,
                estimated_skew_ppm: 0.0,
                ntp_jump_detected: true,
            };
        }

        let px0 = self.p00 + self.p01 * t_s;
        let px1 = self.p10 + self.p11 * t_s;
        let denom = RLS_FORGETTING_LAMBDA + px0 + t_s * px1;
        if denom.is_finite() && denom > 1.0e-12 {
            let k0 = px0 / denom;
            let k1 = px1 / denom;
            let next_beta = self.theta_beta_us + k0 * innovation;
            let next_alpha = self.theta_alpha_ppm + k1 * innovation;
            if !next_beta.is_finite() || !next_alpha.is_finite() {
                self.ntp_reset_count = self.ntp_reset_count.saturating_add(1);
                self.reset_state(now_us, y);
                return OwdFilterOutput {
                    raw_owd_us,
                    corrected_owd_us: y,
                    queuing_delay_us: 0,
                    estimated_skew_ppm: 0.0,
                    ntp_jump_detected: true,
                };
            }
            self.theta_beta_us = next_beta;
            self.theta_alpha_ppm = if next_alpha < -QUARTZ_MAX_SKEW_PPM {
                -QUARTZ_MAX_SKEW_PPM
            } else if next_alpha > QUARTZ_MAX_SKEW_PPM {
                QUARTZ_MAX_SKEW_PPM
            } else {
                next_alpha
            };

            let xp0 = self.p00 + t_s * self.p10;
            let xp1 = self.p01 + t_s * self.p11;
            let np00 = ((self.p00 - k0 * xp0) / RLS_FORGETTING_LAMBDA).clamp(-1.0e8, 1.0e8);
            let np01 = ((self.p01 - k0 * xp1) / RLS_FORGETTING_LAMBDA).clamp(-1.0e8, 1.0e8);
            let np10 = ((self.p10 - k1 * xp0) / RLS_FORGETTING_LAMBDA).clamp(-1.0e8, 1.0e8);
            let np11 = ((self.p11 - k1 * xp1) / RLS_FORGETTING_LAMBDA).clamp(-1.0e8, 1.0e8);
            if !np00.is_finite() || !np01.is_finite() || !np10.is_finite() || !np11.is_finite() {
                self.ntp_reset_count = self.ntp_reset_count.saturating_add(1);
                self.reset_state(now_us, y);
                return OwdFilterOutput {
                    raw_owd_us,
                    corrected_owd_us: y,
                    queuing_delay_us: 0,
                    estimated_skew_ppm: 0.0,
                    ntp_jump_detected: true,
                };
            }
            self.p00 = np00;
            self.p01 = np01;
            self.p10 = np10;
            self.p11 = np11;
        }

        let corrected = y - self.theta_alpha_ppm * t_s;
        self.last_corrected_owd_us = corrected;
        self.advance_windows(now_us, corrected);

        let base = self.base_delay_us();
        let queue_delay = if corrected > base {
            (corrected - base) as i64
        } else {
            0
        };

        OwdFilterOutput {
            raw_owd_us,
            corrected_owd_us: corrected,
            queuing_delay_us: queue_delay,
            estimated_skew_ppm: self.theta_alpha_ppm,
            ntp_jump_detected: false,
        }
    }
}

impl Default for RlsQuartzSkewOwdFilter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rls_tracks_75ppm_quartz_drift_and_resets_on_ntp_jump() {
        let mut filter = RlsQuartzSkewOwdFilter::new();
        for sec in 0..45u64 {
            let now_us = sec * 1_000_000;
            let raw_owd = 25_000i64 + (75 * sec) as i64;
            let out = filter.observe(now_us, raw_owd);
            assert!(!out.ntp_jump_detected);
        }
        let est = filter.estimated_skew_ppm();
        assert!((est - 75.0) < 1.0 && (75.0 - est) < 1.0);

        let jump = filter.observe(46_000_000, 900_000);
        assert!(jump.ntp_jump_detected);
        assert_eq!(filter.ntp_reset_count(), 1);
        assert_eq!(filter.estimated_skew_ppm(), 0.0);
    }

    #[test]
    fn rls_survives_40k_constant_timestamp_samples_without_nan() {
        let mut filter = RlsQuartzSkewOwdFilter::new();
        for _ in 0..40_000 {
            let out = filter.observe(0, 25_000);
            assert!(out.estimated_skew_ppm.is_finite());
        }
        let next = filter.observe(1_000_000, 25_050);
        assert!(next.estimated_skew_ppm.is_finite());
        assert!(next.corrected_owd_us.is_finite());
    }
}