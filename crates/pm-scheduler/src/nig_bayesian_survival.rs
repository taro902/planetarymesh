use pm_numerics::{exp_f32_det, ftz_canonical_f32, ln_f32_det};
use pm_overlay_p2p::vivaldi_r4_height_coords::det_sqrt_f32;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NigPosteriorEstimate {
    pub log_mean: f32,
    pub pred_log_std: f32,
    pub median_latency_ms: f32,
    pub p95_latency_ms: f32,
    pub sample_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NigBayesianSurvival {
    mu: f64,
    kappa: f64,
    alpha: f64,
    beta: f64,
    sample_count: u64,
}

impl NigBayesianSurvival {
    #[must_use]
    pub const fn new(prior_log_mean: f64, prior_kappa: f64, prior_alpha: f64, prior_beta: f64) -> Self {
        let k = if prior_kappa < 0.1 { 0.1 } else { prior_kappa };
        let a = if prior_alpha < 1.5 { 1.5 } else { prior_alpha };
        let b = if prior_beta < 0.05 { 0.05 } else { prior_beta };
        Self {
            mu: prior_log_mean,
            kappa: k,
            alpha: a,
            beta: b,
            sample_count: 0,
        }
    }

    pub const DEFAULT: Self = Self::new(4.0, 1.0, 2.0, 0.5);

    pub fn observe_completion_ms(&mut self, elapsed_ms: f32) {
        if !elapsed_ms.is_finite() {
            return;
        }
        let safe_ms = if elapsed_ms < 0.5 { 0.5 } else { elapsed_ms };
        let y = ln_f32_det(safe_ms) as f64;

        let kappa_new = self.kappa + 1.0;
        let diff = y - self.mu;
        let mu_new = (self.kappa * self.mu + y) / kappa_new;
        let alpha_new = self.alpha + 0.5;
        let beta_new = self.beta + 0.5 * (self.kappa / kappa_new) * diff * diff;

        self.mu = mu_new;
        self.kappa = kappa_new;
        self.alpha = alpha_new;
        self.beta = beta_new;
        self.sample_count += 1;
    }

    #[must_use]
    pub fn estimate(&self) -> NigPosteriorEstimate {
        let pred_var = (self.beta * (self.kappa + 1.0)) / (self.alpha * self.kappa);
        let pred_std = det_sqrt_f32(pred_var as f32);
        let log_mean = ftz_canonical_f32(self.mu as f32);
        let median = exp_f32_det(log_mean);
        let p95 = exp_f32_det(log_mean + 1.645 * pred_std);

        NigPosteriorEstimate {
            log_mean,
            pred_log_std: pred_std,
            median_latency_ms: median,
            p95_latency_ms: p95,
            sample_count: self.sample_count,
        }
    }

    #[must_use]
    pub fn probability_exceeds_ms(&self, deadline_ms: f32) -> f32 {
        if deadline_ms.is_nan() {
            return 0.0;
        }
        let est = self.estimate();
        let safe_dl = if deadline_ms < 0.5 { 0.5 } else { deadline_ms };
        let z = (ln_f32_det(safe_dl) - est.log_mean) / est.pred_log_std.max(0.05);
        let logistic = 1.0 / (1.0 + exp_f32_det(1.702 * z));
        ftz_canonical_f32(logistic)
    }
}

impl Default for NigBayesianSurvival {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nig_conjugate_updates_converge_to_true_p95_bound() {
        let mut nig = NigBayesianSurvival::DEFAULT;
        for _ in 0..16 {
            nig.observe_completion_ms(100.0);
        }
        let est = nig.estimate();
        assert!(est.median_latency_ms > 85.0 && est.median_latency_ms < 115.0);
        assert!(est.p95_latency_ms > est.median_latency_ms);
        assert!(nig.probability_exceeds_ms(300.0) < 0.10);
        nig.observe_completion_ms(f32::NAN);
        assert!(nig.estimate().median_latency_ms.is_finite());
        assert_eq!(nig.probability_exceeds_ms(f32::NAN), 0.0);
    }
}