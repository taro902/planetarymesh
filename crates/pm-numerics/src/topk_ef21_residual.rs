use crate::subnormal_ftz_nan::{f32_abs_bits, ftz_canonical_f32};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TopKError {
    LengthMismatch,
    InvalidK { k: usize, dim: usize },
    NonFiniteValue { index: usize },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TopKQuantizedSummary {
    pub k: usize,
    pub scale: f32,
}

#[must_use]
const fn heap_entry_less(abs_a: u32, idx_a: u32, abs_b: u32, idx_b: u32) -> bool {
    if abs_a != abs_b {
        abs_a < abs_b
    } else {
        idx_a > idx_b
    }
}

fn sift_down_min(indices: &mut [u32], values: &mut [f32], mut root: usize, len: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= len {
            break;
        }
        let right = left + 1;
        let mut smallest = root;
        let small_abs = f32_abs_bits(values[smallest]);
        let left_abs = f32_abs_bits(values[left]);
        if heap_entry_less(left_abs, indices[left], small_abs, indices[smallest]) {
            smallest = left;
        }
        if right < len {
            let cur_abs = f32_abs_bits(values[smallest]);
            let right_abs = f32_abs_bits(values[right]);
            if heap_entry_less(right_abs, indices[right], cur_abs, indices[smallest]) {
                smallest = right;
            }
        }
        if smallest == root {
            break;
        }
        indices.swap(root, smallest);
        values.swap(root, smallest);
        root = smallest;
    }
}

fn sift_down_max_by_index(indices: &mut [u32], values: &mut [f32], mut root: usize, len: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= len {
            break;
        }
        let right = left + 1;
        let mut largest = root;
        if indices[left] > indices[largest] {
            largest = left;
        }
        if right < len && indices[right] > indices[largest] {
            largest = right;
        }
        if largest == root {
            break;
        }
        indices.swap(root, largest);
        values.swap(root, largest);
        root = largest;
    }
}

fn heapsort_by_index_asc(indices: &mut [u32], values: &mut [f32]) {
    let n = indices.len();
    if n <= 1 {
        return;
    }
    let mut start = n / 2;
    while start > 0 {
        start -= 1;
        sift_down_max_by_index(indices, values, start, n);
    }
    let mut end = n;
    while end > 1 {
        end -= 1;
        indices.swap(0, end);
        values.swap(0, end);
        sift_down_max_by_index(indices, values, 0, end);
    }
}

#[must_use]
pub fn select_topk_ascending_indices(
    input: &[f32],
    k: usize,
    out_indices: &mut [u32],
    out_values: &mut [f32],
) -> Result<(), TopKError> {
    if out_indices.len() < k || out_values.len() < k {
        return Err(TopKError::LengthMismatch);
    }
    if k == 0 || k > input.len() {
        return Err(TopKError::InvalidK {
            k,
            dim: input.len(),
        });
    }

    let mut i = 0;
    while i < k {
        let v = ftz_canonical_f32(input[i]);
        if !v.is_finite() {
            return Err(TopKError::NonFiniteValue { index: i });
        }
        out_indices[i] = i as u32;
        out_values[i] = v;
        i += 1;
    }

    let mut build = k / 2;
    while build > 0 {
        build -= 1;
        sift_down_min(out_indices, out_values, build, k);
    }

    while i < input.len() {
        let v = ftz_canonical_f32(input[i]);
        if !v.is_finite() {
            return Err(TopKError::NonFiniteValue { index: i });
        }
        let cand_abs = f32_abs_bits(v);
        let root_abs = f32_abs_bits(out_values[0]);
        if heap_entry_less(root_abs, out_indices[0], cand_abs, i as u32) {
            out_indices[0] = i as u32;
            out_values[0] = v;
            sift_down_min(out_indices, out_values, 0, k);
        }
        i += 1;
    }

    heapsort_by_index_asc(&mut out_indices[..k], &mut out_values[..k]);
    Ok(())
}

#[must_use]
pub fn ef21_step(
    grad: &[f32],
    predictor_h: &mut [f32],
    k: usize,
    scratch_diff: &mut [f32],
    out_indices: &mut [u32],
    out_values: &mut [f32],
) -> Result<(), TopKError> {
    if grad.len() != predictor_h.len() || grad.len() != scratch_diff.len() {
        return Err(TopKError::LengthMismatch);
    }
    let mut i = 0;
    while i < grad.len() {
        let g = ftz_canonical_f32(grad[i]);
        let h = ftz_canonical_f32(predictor_h[i]);
        let diff = ftz_canonical_f32(g - h);
        if !diff.is_finite() {
            return Err(TopKError::NonFiniteValue { index: i });
        }
        scratch_diff[i] = diff;
        i += 1;
    }

    select_topk_ascending_indices(scratch_diff, k, out_indices, out_values)?;

    let mut m = 0;
    while m < k {
        let idx = out_indices[m] as usize;
        predictor_h[idx] = ftz_canonical_f32(predictor_h[idx] + out_values[m]);
        m += 1;
    }
    Ok(())
}

#[must_use]
pub fn ef_residual_step(
    grad: &[f32],
    residual: &mut [f32],
    k: usize,
    out_indices: &mut [u32],
    out_values: &mut [f32],
) -> Result<(), TopKError> {
    if grad.len() != residual.len() {
        return Err(TopKError::LengthMismatch);
    }
    let mut i = 0;
    while i < grad.len() {
        let combined = ftz_canonical_f32(ftz_canonical_f32(grad[i]) + ftz_canonical_f32(residual[i]));
        if !combined.is_finite() {
            return Err(TopKError::NonFiniteValue { index: i });
        }
        residual[i] = combined;
        i += 1;
    }

    select_topk_ascending_indices(residual, k, out_indices, out_values)?;

    let mut m = 0;
    while m < k {
        let idx = out_indices[m] as usize;
        residual[idx] = 0.0;
        m += 1;
    }
    Ok(())
}

#[must_use]
pub fn quantize_symmetric_i8(
    values: &[f32],
    out_q: &mut [i8],
) -> Result<TopKQuantizedSummary, TopKError> {
    if values.len() != out_q.len() {
        return Err(TopKError::LengthMismatch);
    }
    let mut max_abs = 0.0f32;
    let mut i = 0;
    while i < values.len() {
        let v = ftz_canonical_f32(values[i]);
        if !v.is_finite() {
            return Err(TopKError::NonFiniteValue { index: i });
        }
        let a = f32::from_bits(f32_abs_bits(v));
        if a > max_abs {
            max_abs = a;
        }
        i += 1;
    }

    if max_abs == 0.0 {
        out_q.fill(0);
        return Ok(TopKQuantizedSummary {
            k: values.len(),
            scale: 0.0,
        });
    }

    let scale = max_abs / 127.0;
    let inv_scale = 127.0 / max_abs;
    let mut j = 0;
    while j < values.len() {
        let scaled = ftz_canonical_f32(values[j]) * inv_scale;
        let q = if scaled >= 0.0 {
            let t = (scaled + 0.5) as i32;
            if t > 127 { 127i8 } else { t as i8 }
        } else {
            let t = (scaled - 0.5) as i32;
            if t < -127 { -127i8 } else { t as i8 }
        };
        out_q[j] = q;
        j += 1;
    }
    Ok(TopKQuantizedSummary {
        k: values.len(),
        scale,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_tie_break_and_ef21_conservation() {
        let grad = [1.0f32, -3.0, 3.0, 0.5, -2.0, 3.0, 0.25, -4.0];
        let mut idx = [0u32; 3];
        let mut val = [0.0f32; 3];
        assert_eq!(select_topk_ascending_indices(&grad, 3, &mut idx, &mut val), Ok(()));
        assert_eq!(idx, [1, 2, 7]);
        assert_eq!(val, [-3.0, 3.0, -4.0]);

        let mut h = [0.0f32; 8];
        let mut diff = [0.0f32; 8];
        assert_eq!(ef21_step(&grad, &mut h, 3, &mut diff, &mut idx, &mut val), Ok(()));
        assert_eq!(h[1], -3.0);
        assert_eq!(h[2], 3.0);
        assert_eq!(h[7], -4.0);
        assert_eq!(h[0], 0.0);

        let mut q = [0i8; 3];
        let Ok(summary) = quantize_symmetric_i8(&val, &mut q) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(q[2], -127);
        assert!((summary.scale - (4.0 / 127.0)).abs() < 1e-6);
    }
}
