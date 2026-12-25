use pm_numerics::{exp_f32_det, ln_f32_det};

pub const WEIBULL_DEFAULT_SHAPE_K: f32 = 0.65;
pub const WEIBULL_DEFAULT_LAMBDA_SECS: f32 = 1_800.0;
pub const WEIBULL_MIN_PROBE_SECS: u32 = 5;
pub const WEIBULL_MAX_PROBE_SECS: u32 = 60;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeibullProbeDecision {
    pub hazard_rate_per_sec: f32,
    pub survival_prob: f32,
    pub next_probe_interval_secs: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeibullChurnProber {
    shape_k: f32,
    scale_lambda_secs: f32,
    target_miss_prob: f32,
}

impl WeibullChurnProber {
    #[must_use]
    pub const fn new(shape_k: f32, scale_lambda_secs: f32, target_miss_prob: f32) -> Self {
        let k = if !shape_k.is_finite() || shape_k <= 0.1 {
            0.1
        } else {
            shape_k
        };
        let lam = if !scale_lambda_secs.is_finite() || scale_lambda_secs < 60.0 {
            60.0
        } else {
            scale_lambda_secs
        };
        let target = if !target_miss_prob.is_finite() || target_miss_prob < 0.005 {
            0.005
        } else if target_miss_prob > 0.25 {
            0.25
        } else {
            target_miss_prob
        };
        Self {
            shape_k: k,
            scale_lambda_secs: lam,
            target_miss_prob: target,
        }
    }

    pub const DEFAULT: Self = Self::new(
        WEIBULL_DEFAULT_SHAPE_K,
        WEIBULL_DEFAULT_LAMBDA_SECS,
        0.02,
    );

    #[must_use]
    pub fn evaluate_session_age(&self, session_age_secs: u64) -> WeibullProbeDecision {
        let t = if session_age_secs == 0 {
            1.0f32
        } else {
            session_age_secs as f32
        };
        let ratio = t / self.scale_lambda_secs;
        let ln_ratio = ln_f32_det(ratio);
        let t_over_lam_k = exp_f32_det(self.shape_k * ln_ratio);
        let survival = exp_f32_det(-t_over_lam_k);

        let t_over_lam_km1 = exp_f32_det((self.shape_k - 1.0) * ln_ratio);
        let hazard = (self.shape_k / self.scale_lambda_secs) * t_over_lam_km1;

        let raw_interval = if hazard.is_finite() && hazard > 1e-9 {
            self.target_miss_prob / hazard
        } else {
            WEIBULL_MAX_PROBE_SECS as f32
        };
        let clamped = if !raw_interval.is_finite() {
            WEIBULL_MAX_PROBE_SECS
        } else if raw_interval < (WEIBULL_MIN_PROBE_SECS as f32) {
            WEIBULL_MIN_PROBE_SECS
        } else if raw_interval > (WEIBULL_MAX_PROBE_SECS as f32) {
            WEIBULL_MAX_PROBE_SECS
        } else {
            raw_interval as u32
        };

        WeibullProbeDecision {
            hazard_rate_per_sec: hazard,
            survival_prob: survival,
            next_probe_interval_secs: clamped,
        }
    }
}

impl Default for WeibullChurnProber {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weibull_k_lt_1_probes_new_tabs_faster_than_veteran_tabs() {
        let prober = WeibullChurnProber::DEFAULT;
        let fresh = prober.evaluate_session_age(10);
        let veteran = prober.evaluate_session_age(7_200);
        assert!(fresh.hazard_rate_per_sec > veteran.hazard_rate_per_sec);
        assert!(fresh.next_probe_interval_secs <= veteran.next_probe_interval_secs);
        assert!(fresh.survival_prob > veteran.survival_prob);
    }
}