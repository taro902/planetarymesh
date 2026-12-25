use pm_numerics::{exp_f32_det, ftz_canonical_f32};

pub const HMM_ENTER_THROTTLE_PROB: f32 = 0.70;
pub const HMM_EXIT_THROTTLE_PROB: f32 = 0.30;

const TRANS_NOM_TO_NOM: f32 = 0.96;
const TRANS_NOM_TO_THR: f32 = 0.04;
const TRANS_THR_TO_NOM: f32 = 0.08;
const TRANS_THR_TO_THR: f32 = 0.92;

const EMISS_NOM_MEAN: f32 = 1.00;
const EMISS_NOM_STD: f32 = 0.12;
const EMISS_THR_MEAN: f32 = 1.65;
const EMISS_THR_STD: f32 = 0.30;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThermalHiddenState {
    Nominal = 0,
    Throttled = 1,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HmmThrottleOutput {
    pub state: ThermalHiddenState,
    pub prob_throttled: f32,
    pub observed_ratio: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HmmTwoStateThrottleFilter {
    prob_nominal: f32,
    prob_throttled: f32,
    classified_state: ThermalHiddenState,
    observations: u64,
}

#[must_use]
fn gaussian_likelihood(x: f32, mean: f32, std: f32) -> f32 {
    let z = (x - mean) / std;
    let neg_half_z2 = -0.5 * z * z;
    let clamped = if neg_half_z2 < -30.0 {
        -30.0
    } else {
        neg_half_z2
    };
    let e = exp_f32_det(clamped);
    let val = e / std;
    if val < 1e-12 { 1e-12 } else { val }
}

impl HmmTwoStateThrottleFilter {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            prob_nominal: 0.95,
            prob_throttled: 0.05,
            classified_state: ThermalHiddenState::Nominal,
            observations: 0,
        }
    }

    #[must_use]
    pub const fn state(&self) -> ThermalHiddenState {
        self.classified_state
    }

    #[must_use]
    pub const fn prob_throttled(&self) -> f32 {
        self.prob_throttled
    }

    #[must_use]
    pub fn observe_cadence(&mut self, observed_us: f32, baseline_tbase_us: f32) -> HmmThrottleOutput {
        if !observed_us.is_finite() || !baseline_tbase_us.is_finite() {
            return HmmThrottleOutput {
                state: self.classified_state,
                prob_throttled: self.prob_throttled,
                observed_ratio: 1.0,
            };
        }
        let base = if baseline_tbase_us < 1.0 {
            1.0
        } else {
            baseline_tbase_us
        };
        let raw_ratio = ftz_canonical_f32(observed_us / base);
        let ratio = if !raw_ratio.is_finite() || raw_ratio < 0.5 {
            0.5
        } else if raw_ratio > 4.0 {
            4.0
        } else {
            raw_ratio
        };

        let pred_nom = self.prob_nominal * TRANS_NOM_TO_NOM + self.prob_throttled * TRANS_THR_TO_NOM;
        let pred_thr = self.prob_nominal * TRANS_NOM_TO_THR + self.prob_throttled * TRANS_THR_TO_THR;

        let lik_nom = pred_nom * gaussian_likelihood(ratio, EMISS_NOM_MEAN, EMISS_NOM_STD);
        let lik_thr = pred_thr * gaussian_likelihood(ratio, EMISS_THR_MEAN, EMISS_THR_STD);
        let norm = lik_nom + lik_thr;

        if norm > 0.0 {
            self.prob_nominal = ftz_canonical_f32(lik_nom / norm);
            self.prob_throttled = ftz_canonical_f32(lik_thr / norm);
        }
        self.observations += 1;

        match self.classified_state {
            ThermalHiddenState::Nominal => {
                if self.prob_throttled >= HMM_ENTER_THROTTLE_PROB {
                    self.classified_state = ThermalHiddenState::Throttled;
                }
            }
            ThermalHiddenState::Throttled => {
                if self.prob_throttled <= HMM_EXIT_THROTTLE_PROB {
                    self.classified_state = ThermalHiddenState::Nominal;
                }
            }
        }

        HmmThrottleOutput {
            state: self.classified_state,
            prob_throttled: self.prob_throttled,
            observed_ratio: ratio,
        }
    }
}

impl Default for HmmTwoStateThrottleFilter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmm_filter_detects_sustained_throttle_and_ignores_single_spike() {
        let mut hmm = HmmTwoStateThrottleFilter::new();
        let spike = hmm.observe_cadence(1_550.0, 1_000.0);
        let _ = spike;
        let _ = hmm.observe_cadence(1_010.0, 1_000.0);
        let _ = hmm.observe_cadence(1_000.0, 1_000.0);
        assert_eq!(hmm.state(), ThermalHiddenState::Nominal);

        for _ in 0..5 {
            let _ = hmm.observe_cadence(1_750.0, 1_000.0);
        }
        assert_eq!(hmm.state(), ThermalHiddenState::Throttled);
        assert!(hmm.prob_throttled() > 0.90);

        for _ in 0..6 {
            let _ = hmm.observe_cadence(1_000.0, 1_000.0);
        }
        assert_eq!(hmm.state(), ThermalHiddenState::Nominal);
        let nan_out = hmm.observe_cadence(f32::NAN, 1_000.0);
        assert!(nan_out.prob_throttled.is_finite());
        assert!(nan_out.observed_ratio.is_finite());
    }
}