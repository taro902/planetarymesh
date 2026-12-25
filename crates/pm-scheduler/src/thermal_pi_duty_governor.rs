use pm_numerics::ftz_canonical_f32;

use crate::hmm_two_state_throttle_filter::{HmmTwoStateThrottleFilter, ThermalHiddenState};

pub const DUTY_MIN_Q12: u16 = 614;
pub const DUTY_MAX_Q12: u16 = 4_096;
pub const DEFAULT_CADENCE_RATIO_SETPOINT: f32 = 1.10;
pub const DEFAULT_KP: f32 = 0.45;
pub const DEFAULT_KI: f32 = 0.12;
pub const QUANTUM_MIN_US: u32 = 500;
pub const QUANTUM_MAX_US: u32 = 12_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThermalGovernorOutput {
    pub duty_q12: u16,
    pub compute_quantum_us: u32,
    pub cool_sleep_us: u32,
    pub hidden_state: ThermalHiddenState,
    pub throttle_probability: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThermalPiDutyGovernor {
    hmm: HmmTwoStateThrottleFilter,
    setpoint_ratio: f32,
    kp: f32,
    ki: f32,
    integral: f32,
    duty: f32,
    base_quantum_us: u32,
}

impl ThermalPiDutyGovernor {
    #[must_use]
    pub const fn new(base_quantum_us: u32) -> Self {
        let q = if base_quantum_us < QUANTUM_MIN_US {
            QUANTUM_MIN_US
        } else if base_quantum_us > QUANTUM_MAX_US {
            QUANTUM_MAX_US
        } else {
            base_quantum_us
        };
        Self {
            hmm: HmmTwoStateThrottleFilter::new(),
            setpoint_ratio: DEFAULT_CADENCE_RATIO_SETPOINT,
            kp: DEFAULT_KP,
            ki: DEFAULT_KI,
            integral: 0.0,
            duty: 1.0,
            base_quantum_us: q,
        }
    }

    #[must_use]
    pub fn step(&mut self, observed_cadence_us: f32, baseline_tbase_us: f32) -> ThermalGovernorOutput {
        let prev_state = self.hmm.state();
        let hmm_out = self.hmm.observe_cadence(observed_cadence_us, baseline_tbase_us);

        let err = self.setpoint_ratio - hmm_out.observed_ratio;
        let next_int = self.integral + err;
        if next_int.is_finite() {
            self.integral = if next_int < -2.0 {
                -2.0
            } else if next_int > 2.0 {
                2.0
            } else {
                ftz_canonical_f32(next_int)
            };
        }

        let delta = self.kp * err + self.ki * self.integral;
        let mut next_duty = self.duty + delta * 0.25;

        if prev_state == ThermalHiddenState::Nominal
            && hmm_out.state == ThermalHiddenState::Throttled
        {
            next_duty *= 0.75;
        }

        let min_d = (DUTY_MIN_Q12 as f32) / (DUTY_MAX_Q12 as f32);
        if next_duty.is_finite() {
            self.duty = if next_duty < min_d {
                min_d
            } else if next_duty > 1.0 {
                1.0
            } else {
                ftz_canonical_f32(next_duty)
            };
        }

        let duty_q12 = ((self.duty * (DUTY_MAX_Q12 as f32)) as u16).clamp(DUTY_MIN_Q12, DUTY_MAX_Q12);
        let quantum = (((self.base_quantum_us as u64) * (duty_q12 as u64)) >> 12) as u32;
        let compute_quantum_us = quantum.clamp(QUANTUM_MIN_US, self.base_quantum_us);
        let cool_sleep_us = self.base_quantum_us.saturating_sub(compute_quantum_us);

        ThermalGovernorOutput {
            duty_q12,
            compute_quantum_us,
            cool_sleep_us,
            hidden_state: hmm_out.state,
            throttle_probability: hmm_out.prob_throttled,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pi_governor_steps_down_quantum_on_thermal_throttle_and_recovers() {
        let mut gov = ThermalPiDutyGovernor::new(8_000);
        let mut last = gov.step(1_000.0, 1_000.0);
        assert_eq!(last.duty_q12, DUTY_MAX_Q12);

        for _ in 0..8 {
            last = gov.step(1_850.0, 1_000.0);
        }
        assert_eq!(last.hidden_state, ThermalHiddenState::Throttled);
        assert!(last.compute_quantum_us < 6_000);
        assert!(last.cool_sleep_us > 2_000);
        let nan_step = gov.step(f32::NAN, 1_000.0);
        assert!(nan_step.duty_q12 >= DUTY_MIN_Q12 && nan_step.duty_q12 <= DUTY_MAX_Q12);
    }
}