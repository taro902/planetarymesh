use pm_numerics::ftz_canonical_f32;

pub const VIVALDI_DIM: usize = 4;
pub const VIVALDI_CC: f32 = 0.25;
pub const VIVALDI_CE: f32 = 0.25;
pub const VIVALDI_MIN_ERROR: f32 = 0.05;
pub const VIVALDI_MAX_ERROR: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VivaldiCoord {
    pub vec4: [f32; VIVALDI_DIM],
    pub height_ms: f32,
    pub error: f32,
}

impl VivaldiCoord {
    #[must_use]
    pub const fn origin() -> Self {
        Self {
            vec4: [0.0; VIVALDI_DIM],
            height_ms: 1.0,
            error: 1.0,
        }
    }

    pub fn update_from_rtt_sample(
        &mut self,
        remote: VivaldiCoord,
        measured_rtt_ms: f32,
        tie_break_seed: u32,
    ) {
        let rtt = ftz_canonical_f32(measured_rtt_ms);
        if !rtt.is_finite() || rtt <= 0.0 {
            return;
        }
        if !remote.height_q824_ok() {
            return;
        }
        let d_hat = vivaldi_distance_ms(*self, remote);
        if !d_hat.is_finite() {
            return;
        }
        let err_sum = self.error + remote.error;
        let w = if err_sum.is_finite() && err_sum > 1e-6 {
            self.error / err_sum
        } else {
            0.5
        };

        let diff_rtt = rtt - d_hat;
        let abs_diff = if diff_rtt < 0.0 { -diff_rtt } else { diff_rtt };
        let denom = if rtt > 1.0 { rtt } else { 1.0 };
        let es = abs_diff / denom;

        let next_err = es * VIVALDI_CE * w + self.error * (1.0 - VIVALDI_CE * w);
        let next_err_clamped = if !next_err.is_finite() || next_err < VIVALDI_MIN_ERROR {
            VIVALDI_MIN_ERROR
        } else if next_err > VIVALDI_MAX_ERROR {
            VIVALDI_MAX_ERROR
        } else {
            ftz_canonical_f32(next_err)
        };

        let delta = VIVALDI_CC * w;
        let force = delta * diff_rtt;
        if !force.is_finite() {
            return;
        }

        let mut d = [0.0f32; VIVALDI_DIM];
        let mut sq_sum = 0.0f32;
        let mut i = 0;
        while i < VIVALDI_DIM {
            let di = self.vec4[i] - remote.vec4[i];
            if !di.is_finite() {
                return;
            }
            d[i] = di;
            sq_sum += di * di;
            i += 1;
        }
        if !sq_sum.is_finite() {
            return;
        }

        let norm = det_sqrt_f32(sq_sum);
        if !norm.is_finite() {
            return;
        }
        let mut unit = [0.0f32; VIVALDI_DIM];
        if norm < 1e-4 {
            unit[(tie_break_seed as usize) & 3] = 1.0;
        } else {
            let inv_n = 1.0 / norm;
            let mut k = 0;
            while k < VIVALDI_DIM {
                unit[k] = d[k] * inv_n;
                k += 1;
            }
        }

        let mut next_vec = [0.0f32; VIVALDI_DIM];
        let mut m = 0;
        while m < VIVALDI_DIM {
            let v = ftz_canonical_f32(self.vec4[m] + force * unit[m]);
            if !v.is_finite() {
                return;
            }
            next_vec[m] = v;
            m += 1;
        }
        let next_h = self.height_ms + force * 0.5;
        if !next_h.is_finite() {
            return;
        }
        self.error = next_err_clamped;
        self.vec4 = next_vec;
        self.height_ms = if next_h < 0.0 {
            0.0
        } else {
            ftz_canonical_f32(next_h)
        };
    }

    #[must_use]
    const fn height_q824_ok(self) -> bool {
        self.vec4[0].is_finite()
            && self.vec4[1].is_finite()
            && self.vec4[2].is_finite()
            && self.vec4[3].is_finite()
            && self.height_ms.is_finite()
            && self.error.is_finite()
    }
}

impl Default for VivaldiCoord {
    fn default() -> Self {
        Self::origin()
    }
}

#[must_use]
pub const fn det_sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let mut y = f32::from_bits((bits >> 1) + 0x1FC0_0000);
    let mut i = 0;
    while i < 5 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    ftz_canonical_f32(y)
}

#[must_use]
pub const fn vivaldi_distance_ms(a: VivaldiCoord, b: VivaldiCoord) -> f32 {
    let d0 = a.vec4[0] - b.vec4[0];
    let d1 = a.vec4[1] - b.vec4[1];
    let d2 = a.vec4[2] - b.vec4[2];
    let d3 = a.vec4[3] - b.vec4[3];
    let euc = det_sqrt_f32(d0 * d0 + d1 * d1 + d2 * d2 + d3 * d3);
    let h = a.height_ms + b.height_ms;
    ftz_canonical_f32(euc + h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vivaldi_r4_height_converges_below_5_percent() {
        let true_pos = [
            VivaldiCoord { vec4: [0.0, 0.0, 0.0, 0.0], height_ms: 5.0, error: 0.1 },
            VivaldiCoord { vec4: [40.0, 0.0, 0.0, 0.0], height_ms: 10.0, error: 0.1 },
            VivaldiCoord { vec4: [0.0, 60.0, 0.0, 0.0], height_ms: 8.0, error: 0.1 },
            VivaldiCoord { vec4: [40.0, 60.0, 0.0, 0.0], height_ms: 12.0, error: 0.1 },
        ];
        let mut est = [VivaldiCoord::origin(); 4];

        for step in 0..300u32 {
            for i in 0..4usize {
                let j = (i + 1 + ((step as usize) % 3)) % 4;
                let rtt = vivaldi_distance_ms(true_pos[i], true_pos[j]);
                let rem = est[j];
                est[i].update_from_rtt_sample(rem, rtt, step.wrapping_add(i as u32));
            }
        }

        for i in 0..4 {
            for j in (i + 1)..4 {
                let rt = vivaldi_distance_ms(true_pos[i], true_pos[j]);
                let rh = vivaldi_distance_ms(est[i], est[j]);
                let rel = (rt - rh).abs() / rt;
                assert!(rel < 0.05);
            }
        }
    }
}