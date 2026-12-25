use pm_numerics::ftz_canonical_f32;

pub const DILOCO_OUTER_ROUNDS_PER_REP_EPOCH: u32 = 5;
pub const OUTER_ROUND_DURATION_SECS: u32 = 60;
pub const FEDNOVA_MAX_WORKERS: usize = 64;
pub const FEDNOVA_WEIGHT_SCALE: u64 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FedNovaError {
    EmptyWorkerCohort,
    TooManyWorkers { actual: usize, max: usize },
    ZeroLocalSteps { worker_index: usize },
    ZeroDataWeight { worker_index: usize },
    InvalidMomentum,
    DimensionMismatch { expected: usize, actual: usize },
    ArithmeticOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FedNovaWorkerReport {
    pub worker_id: u32,
    pub data_weight: u64,
    pub local_steps_tau: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FedNovaExactWeight {
    pub worker_id: u32,
    pub data_weight: u64,
    pub local_steps_tau: u32,
    pub weight_numerator: u128,
    pub weight_denominator: u128,
    pub scaled_weight_q9: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FedNovaWeightPlan {
    pub worker_count: usize,
    pub total_data_weight: u64,
    pub tau_eff_numerator: u128,
    pub tau_eff_denominator: u128,
    pub weights: [FedNovaExactWeight; FEDNOVA_MAX_WORKERS],
}

impl FedNovaWeightPlan {
    #[must_use]
    pub fn tau_eff_f32(&self) -> f32 {
        if self.tau_eff_denominator == 0 {
            return 0.0;
        }
        ((self.tau_eff_numerator as f64) / (self.tau_eff_denominator as f64)) as f32
    }
}

#[must_use]
pub fn effective_local_steps(tau: u32, local_momentum_rho: f32) -> Result<f32, FedNovaError> {
    if tau == 0 {
        return Err(FedNovaError::ZeroLocalSteps { worker_index: 0 });
    }
    if local_momentum_rho < 0.0 || local_momentum_rho >= 1.0 || !local_momentum_rho.is_finite() {
        return Err(FedNovaError::InvalidMomentum);
    }
    if local_momentum_rho == 0.0 {
        return Ok(tau as f32);
    }
    let mut rho_pow = 1.0f64;
    let rho64 = local_momentum_rho as f64;
    let mut exp = tau;
    let mut base = rho64;
    while exp > 0 {
        if (exp & 1) != 0 {
            rho_pow *= base;
        }
        base *= base;
        exp >>= 1;
    }
    let one_m_rho = 1.0 - rho64;
    let a_i = ((tau as f64) - rho64 * (1.0 - rho_pow) / one_m_rho) / one_m_rho;
    Ok(ftz_canonical_f32(a_i as f32))
}

#[must_use]
pub fn compute_fednova_exact_weights(
    reports: &[FedNovaWorkerReport],
) -> Result<FedNovaWeightPlan, FedNovaError> {
    if reports.is_empty() {
        return Err(FedNovaError::EmptyWorkerCohort);
    }
    if reports.len() > FEDNOVA_MAX_WORKERS {
        return Err(FedNovaError::TooManyWorkers {
            actual: reports.len(),
            max: FEDNOVA_MAX_WORKERS,
        });
    }

    let mut total_data: u64 = 0;
    let mut tau_eff_num: u128 = 0;
    let mut i = 0;
    while i < reports.len() {
        if reports[i].local_steps_tau == 0 {
            return Err(FedNovaError::ZeroLocalSteps { worker_index: i });
        }
        if reports[i].data_weight == 0 {
            return Err(FedNovaError::ZeroDataWeight { worker_index: i });
        }
        total_data = match total_data.checked_add(reports[i].data_weight) {
            Some(v) => v,
            None => return Err(FedNovaError::ArithmeticOverflow),
        };
        let term = (reports[i].data_weight as u128)
            .checked_mul(reports[i].local_steps_tau as u128)
            .ok_or(FedNovaError::ArithmeticOverflow)?;
        tau_eff_num = tau_eff_num
            .checked_add(term)
            .ok_or(FedNovaError::ArithmeticOverflow)?;
        i += 1;
    }

    let total_data_u128 = total_data as u128;
    let empty_w = FedNovaExactWeight {
        worker_id: 0,
        data_weight: 0,
        local_steps_tau: 1,
        weight_numerator: 0,
        weight_denominator: 1,
        scaled_weight_q9: 0,
    };
    let mut weights = [empty_w; FEDNOVA_MAX_WORKERS];

    let mut k = 0;
    while k < reports.len() {
        let p_i = reports[k].data_weight as u128;
        let tau_i = reports[k].local_steps_tau as u128;
        let num = if tau_eff_num <= (u64::MAX as u128) {
            match reports[k].data_weight.checked_mul(tau_eff_num as u64) {
                Some(v) => v as u128,
                None => p_i
                    .checked_mul(tau_eff_num)
                    .ok_or(FedNovaError::ArithmeticOverflow)?,
            }
        } else {
            p_i.checked_mul(tau_eff_num)
                .ok_or(FedNovaError::ArithmeticOverflow)?
        };
        let den = match total_data
            .checked_mul(total_data)
            .and_then(|d| d.checked_mul(reports[k].local_steps_tau as u64))
        {
            Some(v) => v as u128,
            None => total_data_u128
                .checked_mul(total_data_u128)
                .and_then(|d| d.checked_mul(tau_i))
                .ok_or(FedNovaError::ArithmeticOverflow)?,
        };

        let scaled = match reports[k].data_weight.checked_mul(FEDNOVA_WEIGHT_SCALE) {
            Some(p_scaled) => p_scaled / total_data,
            None => ((p_i.saturating_mul(FEDNOVA_WEIGHT_SCALE as u128)) / total_data_u128) as u64,
        };
        weights[k] = FedNovaExactWeight {
            worker_id: reports[k].worker_id,
            data_weight: reports[k].data_weight,
            local_steps_tau: reports[k].local_steps_tau,
            weight_numerator: num,
            weight_denominator: den,
            scaled_weight_q9: scaled,
        };
        k += 1;
    }

    Ok(FedNovaWeightPlan {
        worker_count: reports.len(),
        total_data_weight: total_data,
        tau_eff_numerator: tau_eff_num,
        tau_eff_denominator: total_data_u128,
        weights,
    })
}

pub struct StreamingFedNovaRound<const PARAM_DIM: usize> {
    local_momentum_rho: f32,
    total_data_weight: f64,
    tau_eff_weighted_sum: f64,
    normalized_grad_acc: [f64; PARAM_DIM],
    contributors: usize,
}

impl<const PARAM_DIM: usize> StreamingFedNovaRound<PARAM_DIM> {
    #[must_use]
    pub fn try_new(local_momentum_rho: f32) -> Result<Self, FedNovaError> {
        if local_momentum_rho < 0.0 || local_momentum_rho >= 1.0 || !local_momentum_rho.is_finite() {
            return Err(FedNovaError::InvalidMomentum);
        }
        Ok(Self {
            local_momentum_rho,
            total_data_weight: 0.0,
            tau_eff_weighted_sum: 0.0,
            normalized_grad_acc: [0.0; PARAM_DIM],
            contributors: 0,
        })
    }

    #[must_use]
    pub const fn contributors(&self) -> usize {
        self.contributors
    }

    #[must_use]
    pub fn absorb_worker_delta(
        &mut self,
        data_weight: u64,
        local_steps_tau: u32,
        staleness_scale: f32,
        pseudo_grad_delta: &[f32],
    ) -> Result<(), FedNovaError> {
        if data_weight == 0 {
            return Err(FedNovaError::ZeroDataWeight {
                worker_index: self.contributors,
            });
        }
        if local_steps_tau == 0 {
            return Err(FedNovaError::ZeroLocalSteps {
                worker_index: self.contributors,
            });
        }
        if pseudo_grad_delta.len() != PARAM_DIM {
            return Err(FedNovaError::DimensionMismatch {
                expected: PARAM_DIM,
                actual: pseudo_grad_delta.len(),
            });
        }

        if !staleness_scale.is_finite() || staleness_scale <= 0.0 {
            return Err(FedNovaError::ZeroDataWeight {
                worker_index: self.contributors,
            });
        }
        let a_i = effective_local_steps(local_steps_tau, self.local_momentum_rho)? as f64;
        let w_data = (data_weight as f64) * (staleness_scale as f64);
        let inv_a = 1.0 / a_i;

        self.total_data_weight += w_data;
        self.tau_eff_weighted_sum += w_data * a_i;

        let mut i = 0;
        while i < PARAM_DIM {
            let d = ftz_canonical_f32(pseudo_grad_delta[i]) as f64;
            self.normalized_grad_acc[i] += w_data * d * inv_a;
            i += 1;
        }
        self.contributors += 1;
        Ok(())
    }

    #[must_use]
    pub fn finalize_outer_delta(&self, out_delta: &mut [f32]) -> Result<f32, FedNovaError> {
        if self.contributors == 0
            || !self.total_data_weight.is_finite()
            || self.total_data_weight <= 0.0
        {
            return Err(FedNovaError::EmptyWorkerCohort);
        }
        if out_delta.len() != PARAM_DIM {
            return Err(FedNovaError::DimensionMismatch {
                expected: PARAM_DIM,
                actual: out_delta.len(),
            });
        }

        let tau_eff = self.tau_eff_weighted_sum / self.total_data_weight;
        let scale = tau_eff / self.total_data_weight;
        let mut i = 0;
        while i < PARAM_DIM {
            out_delta[i] = ftz_canonical_f32((self.normalized_grad_acc[i] * scale) as f32);
            i += 1;
        }
        Ok(ftz_canonical_f32(tau_eff as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaming_fednova_eliminates_heterogeneous_step_objective_drift() {
        let Ok(mut round) = StreamingFedNovaRound::<4>::try_new(0.0) else {
            assert_eq!(0, 1);
            return;
        };
        let true_g = [2.0f32, -1.5, 0.5, 4.0];
        let delta_fast = [true_g[0] * 500.0, true_g[1] * 500.0, true_g[2] * 500.0, true_g[3] * 500.0];
        let delta_slow = [true_g[0] * 10.0, true_g[1] * 10.0, true_g[2] * 10.0, true_g[3] * 10.0];

        assert_eq!(round.absorb_worker_delta(500, 500, 1.0, &delta_fast), Ok(()));
        assert_eq!(round.absorb_worker_delta(500, 10, 1.0, &delta_slow), Ok(()));

        let mut out = [0.0f32; 4];
        let Ok(tau_eff) = round.finalize_outer_delta(&mut out) else {
            assert_eq!(0, 1);
            return;
        };
        assert!((tau_eff - 255.0).abs() < 1e-3);
        for i in 0..4 {
            assert!((out[i] - true_g[i] * tau_eff).abs() < 1e-2);
        }
        assert!(round.absorb_worker_delta(10, 1, f32::NAN, &delta_slow).is_err());
    }
}