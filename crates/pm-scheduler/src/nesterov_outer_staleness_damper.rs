use pm_numerics::ftz_canonical_f32;

pub const DILOCO_OUTER_LR: f32 = 0.7;
pub const DILOCO_OUTER_MOMENTUM: f32 = 0.9;
pub const MAX_ALLOWED_STALENESS: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StalenessError {
    StaleDeltaDropped { staleness: u32, max_allowed: u32 },
    DimensionMismatch { expected: usize, actual: usize },
}

#[must_use]
pub const fn staleness_damping_factor(staleness_rounds: u32) -> Result<f32, StalenessError> {
    if staleness_rounds > MAX_ALLOWED_STALENESS {
        return Err(StalenessError::StaleDeltaDropped {
            staleness: staleness_rounds,
            max_allowed: MAX_ALLOWED_STALENESS,
        });
    }
    Ok(1.0 / ((1 + staleness_rounds) as f32))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NesterovOuterStalenessDamper<const PARAM_DIM: usize> {
    outer_lr: f32,
    outer_momentum: f32,
    velocity: [f32; PARAM_DIM],
    outer_round: u64,
    dropped_stale_updates: u64,
}

impl<const PARAM_DIM: usize> NesterovOuterStalenessDamper<PARAM_DIM> {
    #[must_use]
    pub const fn new(outer_lr: f32, outer_momentum: f32) -> Self {
        Self {
            outer_lr,
            outer_momentum,
            velocity: [0.0; PARAM_DIM],
            outer_round: 0,
            dropped_stale_updates: 0,
        }
    }

    #[must_use]
    pub const fn outer_round(&self) -> u64 {
        self.outer_round
    }

    #[must_use]
    pub const fn dropped_stale_updates(&self) -> u64 {
        self.dropped_stale_updates
    }

    #[must_use]
    pub fn apply_outer_step(
        &mut self,
        weights: &mut [f32],
        outer_pseudo_grad: &[f32],
        staleness_rounds: u32,
    ) -> Result<f32, StalenessError> {
        if weights.len() != PARAM_DIM || outer_pseudo_grad.len() != PARAM_DIM {
            return Err(StalenessError::DimensionMismatch {
                expected: PARAM_DIM,
                actual: weights.len(),
            });
        }

        let damp = match staleness_damping_factor(staleness_rounds) {
            Ok(d) => d,
            Err(e) => {
                self.dropped_stale_updates += 1;
                return Err(e);
            }
        };

        let eff_momentum = self.outer_momentum * damp;
        let eff_lr = self.outer_lr * damp;
        let mut i = 0;
        while i < PARAM_DIM {
            let g = ftz_canonical_f32(outer_pseudo_grad[i]);
            let v_next = ftz_canonical_f32(eff_momentum * self.velocity[i] + g);
            let nesterov_step = ftz_canonical_f32(g + eff_momentum * v_next);
            self.velocity[i] = v_next;
            weights[i] = ftz_canonical_f32(weights[i] - eff_lr * nesterov_step);
            i += 1;
        }
        self.outer_round += 1;
        Ok(damp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nesterov_outer_damps_stale_and_drops_excessive_lag() {
        let mut opt = NesterovOuterStalenessDamper::<2>::new(DILOCO_OUTER_LR, DILOCO_OUTER_MOMENTUM);
        let mut w = [10.0f32, -10.0];
        let g = [1.0f32, -1.0];

        assert_eq!(opt.apply_outer_step(&mut w, &g, 0), Ok(1.0));
        assert!(w[0] < 10.0 && w[1] > -10.0);

        assert_eq!(opt.apply_outer_step(&mut w, &g, 3), Ok(0.25));
        assert_eq!(
            opt.apply_outer_step(&mut w, &g, MAX_ALLOWED_STALENESS + 1),
            Err(StalenessError::StaleDeltaDropped {
                staleness: 5,
                max_allowed: 4,
            })
        );
        assert_eq!(opt.dropped_stale_updates(), 1);
    }
}