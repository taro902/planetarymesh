use pm_numerics::{f32_abs_bits, ftz_canonical_f32};

pub const ADAM8_BLOCK_SIZE: usize = 256;
pub const ADAM8_FP32_EQUIV_BYTES: usize = ADAM8_BLOCK_SIZE * 8;
pub const ADAM8_BLOCK_BYTES: usize = ADAM8_BLOCK_SIZE * 2 + 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Adam8Error {
    InvalidBlockLength { actual: usize, expected: usize },
    NonFiniteInput { index: usize },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Adam8HyperParams {
    pub lr: f32,
    pub beta1: f32,
    pub beta2: f32,
    pub eps: f32,
    pub weight_decay: f32,
    pub bias_corr1_inv: f32,
    pub bias_corr2_sqrt_inv: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Adam8BlockState {
    pub m_q8: [i8; ADAM8_BLOCK_SIZE],
    pub v_q8: [u8; ADAM8_BLOCK_SIZE],
    pub m_scale: f32,
    pub v_scale: f32,
}

impl Adam8BlockState {
    #[must_use]
    pub const fn zeroed() -> Self {
        Self {
            m_q8: [0; ADAM8_BLOCK_SIZE],
            v_q8: [0; ADAM8_BLOCK_SIZE],
            m_scale: 0.0,
            v_scale: 0.0,
        }
    }
}

impl Default for Adam8BlockState {
    fn default() -> Self {
        Self::zeroed()
    }
}

#[must_use]
const fn round_clamp_i8(x: f32) -> i8 {
    let v = if x >= 0.0 {
        (x + 0.5) as i32
    } else {
        (x - 0.5) as i32
    };
    if v < -127 {
        -127
    } else if v > 127 {
        127
    } else {
        v as i8
    }
}

#[must_use]
const fn round_clamp_u8(x: f32) -> u8 {
    if x <= 0.0 {
        return 0;
    }
    let v = (x + 0.5) as i32;
    if v > 255 { 255 } else { v as u8 }
}

#[must_use]
const fn fast_det_sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + 0x1FC0_0000;
    let mut y = f32::from_bits(guess_bits);
    let mut i = 0;
    while i < 5 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    ftz_canonical_f32(y)
}

#[must_use]
pub fn quantize_m_block(m_fp32: &[f32; ADAM8_BLOCK_SIZE], out_q: &mut [i8; ADAM8_BLOCK_SIZE]) -> f32 {
    let mut max_abs = 0.0f32;
    let mut i = 0;
    while i < ADAM8_BLOCK_SIZE {
        let a = f32::from_bits(f32_abs_bits(m_fp32[i]));
        if !a.is_finite() {
            out_q.fill(0);
            return 0.0;
        }
        if a > max_abs {
            max_abs = a;
        }
        i += 1;
    }
    if max_abs == 0.0 || !max_abs.is_finite() {
        out_q.fill(0);
        return 0.0;
    }
    let inv_scale = 127.0 / max_abs;
    let mut j = 0;
    while j < ADAM8_BLOCK_SIZE {
        out_q[j] = round_clamp_i8(ftz_canonical_f32(m_fp32[j]) * inv_scale);
        j += 1;
    }
    max_abs
}

pub fn dequantize_m_block(q: &[i8; ADAM8_BLOCK_SIZE], scale: f32, out: &mut [f32; ADAM8_BLOCK_SIZE]) {
    let factor = scale / 127.0;
    let mut i = 0;
    while i < ADAM8_BLOCK_SIZE {
        out[i] = ftz_canonical_f32((q[i] as f32) * factor);
        i += 1;
    }
}

#[must_use]
pub fn quantize_v_block(v_fp32: &[f32; ADAM8_BLOCK_SIZE], out_q: &mut [u8; ADAM8_BLOCK_SIZE]) -> f32 {
    let mut max_val = 0.0f32;
    let mut i = 0;
    while i < ADAM8_BLOCK_SIZE {
        let v = ftz_canonical_f32(v_fp32[i]);
        if !v.is_finite() {
            out_q.fill(0);
            return 0.0;
        }
        if v > max_val {
            max_val = v;
        }
        i += 1;
    }
    if max_val == 0.0 || !max_val.is_finite() {
        out_q.fill(0);
        return 0.0;
    }
    let inv_scale = 255.0 / max_val;
    let mut j = 0;
    while j < ADAM8_BLOCK_SIZE {
        out_q[j] = round_clamp_u8(ftz_canonical_f32(v_fp32[j]) * inv_scale);
        j += 1;
    }
    max_val
}

pub fn dequantize_v_block(q: &[u8; ADAM8_BLOCK_SIZE], scale: f32, out: &mut [f32; ADAM8_BLOCK_SIZE]) {
    let factor = scale / 255.0;
    let mut i = 0;
    while i < ADAM8_BLOCK_SIZE {
        out[i] = ftz_canonical_f32((q[i] as f32) * factor);
        i += 1;
    }
}

#[must_use]
pub fn adam8_step_block(
    weights: &mut [f32],
    grads: &[f32],
    state: &mut Adam8BlockState,
    hp: Adam8HyperParams,
) -> Result<(), Adam8Error> {
    if weights.len() != ADAM8_BLOCK_SIZE {
        return Err(Adam8Error::InvalidBlockLength {
            actual: weights.len(),
            expected: ADAM8_BLOCK_SIZE,
        });
    }
    if grads.len() != ADAM8_BLOCK_SIZE {
        return Err(Adam8Error::InvalidBlockLength {
            actual: grads.len(),
            expected: ADAM8_BLOCK_SIZE,
        });
    }

    let mut m_next = [0.0f32; ADAM8_BLOCK_SIZE];
    let mut v_next = [0.0f32; ADAM8_BLOCK_SIZE];
    let mut w_next = [0.0f32; ADAM8_BLOCK_SIZE];
    let m_factor = state.m_scale / 127.0;
    let v_factor = state.v_scale / 255.0;

    let mut i = 0;
    while i < ADAM8_BLOCK_SIZE {
        let w = ftz_canonical_f32(weights[i]);
        let g = ftz_canonical_f32(grads[i]);
        if !w.is_finite() || !g.is_finite() {
            return Err(Adam8Error::NonFiniteInput { index: i });
        }
        let m_prev = (state.m_q8[i] as f32) * m_factor;
        let v_prev = (state.v_q8[i] as f32) * v_factor;

        let m_n = ftz_canonical_f32(hp.beta1 * m_prev + (1.0 - hp.beta1) * g);
        let v_n = ftz_canonical_f32(hp.beta2 * v_prev + (1.0 - hp.beta2) * g * g);
        if !m_n.is_finite() || !v_n.is_finite() {
            return Err(Adam8Error::NonFiniteInput { index: i });
        }
        m_next[i] = m_n;
        v_next[i] = v_n;

        let m_hat = m_n * hp.bias_corr1_inv;
        let v_hat_sqrt = fast_det_sqrt_f32(v_n) * hp.bias_corr2_sqrt_inv;
        let w_decayed = w * (1.0 - hp.lr * hp.weight_decay);
        let next_w = ftz_canonical_f32(w_decayed - hp.lr * (m_hat / (v_hat_sqrt + hp.eps)));
        if !next_w.is_finite() {
            return Err(Adam8Error::NonFiniteInput { index: i });
        }
        w_next[i] = next_w;
        i += 1;
    }

    weights.copy_from_slice(&w_next);
    state.m_scale = quantize_m_block(&m_next, &mut state.m_q8);
    state.v_scale = quantize_v_block(&v_next, &mut state.v_q8);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adam8_block_256_descends_loss_and_compresses_state() {
        let mut weights = [1.0f32; ADAM8_BLOCK_SIZE];
        let grads = [0.5f32; ADAM8_BLOCK_SIZE];
        let mut state = Adam8BlockState::zeroed();
        let hp = Adam8HyperParams {
            lr: 1e-2,
            beta1: 0.9,
            beta2: 0.999,
            eps: 1e-8,
            weight_decay: 0.01,
            bias_corr1_inv: 1.0 / (1.0 - 0.9),
            bias_corr2_sqrt_inv: 1.0 / fast_det_sqrt_f32(1.0 - 0.999),
        };
        assert_eq!(adam8_step_block(&mut weights, &grads, &mut state, hp), Ok(()));
        assert!(weights[0] < 1.0 && weights[0] > 0.95);
        assert!(state.m_scale > 0.0 && state.v_scale > 0.0);
        assert_eq!(state.m_q8[0], 127);
        assert_eq!(state.v_q8[0], 255);
    }

    #[test]
    fn adam8_rejects_overflow_and_zero_eps_nan_atomically() {
        let mut weights = [1.0f32; ADAM8_BLOCK_SIZE];
        let grads = [f32::MAX; ADAM8_BLOCK_SIZE];
        let mut state = Adam8BlockState::zeroed();
        let hp = Adam8HyperParams {
            lr: 1e-2,
            beta1: 0.9,
            beta2: 0.999,
            eps: 1e-8,
            weight_decay: 0.0,
            bias_corr1_inv: 10.0,
            bias_corr2_sqrt_inv: 30.0,
        };
        assert_eq!(
            adam8_step_block(&mut weights, &grads, &mut state, hp),
            Err(Adam8Error::NonFiniteInput { index: 0 })
        );
        assert_eq!(weights[0], 1.0);
        assert_eq!(state.v_scale, 0.0);

        let zero_grads = [0.0f32; ADAM8_BLOCK_SIZE];
        let zero_eps_hp = Adam8HyperParams { eps: 0.0, ..hp };
        assert_eq!(
            adam8_step_block(&mut weights, &zero_grads, &mut state, zero_eps_hp),
            Err(Adam8Error::NonFiniteInput { index: 0 })
        );
        assert_eq!(weights[0], 1.0);
    }
}