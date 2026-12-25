use pm_numerics::ftz_canonical_f32;

pub const AGG_MAX_WORKERS: usize = 32;
pub const AGG_MAX_DIM: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AggregationError {
    EmptyWorkers,
    TooManyWorkers(usize),
    DimensionOutOfBounds(usize),
    InvalidByzantineBound { n: usize, f: usize },
    InvalidTrimCount { n: usize, trim_each_side: usize },
    NonFiniteGradient,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultiKrumResult {
    pub selected_indices: [usize; AGG_MAX_WORKERS],
    pub selected_count: usize,
    pub best_krum_score: f32,
}

#[must_use]
pub fn aggregate_trimmed_mean(
    worker_grads: &[&[f32]],
    trim_each_side: usize,
    out_grad: &mut [f32],
) -> Result<(), AggregationError> {
    let n = worker_grads.len();
    let d = out_grad.len();
    if n == 0 {
        return Err(AggregationError::EmptyWorkers);
    }
    if n > AGG_MAX_WORKERS {
        return Err(AggregationError::TooManyWorkers(n));
    }
    if d == 0 || d > AGG_MAX_DIM {
        return Err(AggregationError::DimensionOutOfBounds(d));
    }
    if trim_each_side.saturating_mul(2) >= n {
        return Err(AggregationError::InvalidTrimCount { n, trim_each_side });
    }

    let mut w = 0;
    while w < n {
        if worker_grads[w].len() != d {
            return Err(AggregationError::DimensionOutOfBounds(worker_grads[w].len()));
        }
        w += 1;
    }

    let kept = (n - 2 * trim_each_side) as f64;
    let mut col = [0.0f32; AGG_MAX_WORKERS];

    let mut dim = 0;
    while dim < d {
        let mut i = 0;
        while i < n {
            let v = ftz_canonical_f32(worker_grads[i][dim]);
            if !v.is_finite() {
                return Err(AggregationError::NonFiniteGradient);
            }
            col[i] = v;
            i += 1;
        }

        let mut a = 1;
        while a < n {
            let key = col[a];
            let mut b = a;
            while b > 0 && col[b - 1] > key {
                col[b] = col[b - 1];
                b -= 1;
            }
            col[b] = key;
            a += 1;
        }

        let mut sum = 0.0f64;
        let mut k = trim_each_side;
        while k < n - trim_each_side {
            sum += col[k] as f64;
            k += 1;
        }
        out_grad[dim] = ftz_canonical_f32((sum / kept) as f32);
        dim += 1;
    }
    Ok(())
}

#[must_use]
pub fn select_multikrum_and_average(
    worker_grads: &[&[f32]],
    max_byzantine_f: usize,
    select_m: usize,
    out_grad: &mut [f32],
) -> Result<MultiKrumResult, AggregationError> {
    let n = worker_grads.len();
    let d = out_grad.len();
    if n == 0 {
        return Err(AggregationError::EmptyWorkers);
    }
    if n > AGG_MAX_WORKERS {
        return Err(AggregationError::TooManyWorkers(n));
    }
    if d == 0 || d > AGG_MAX_DIM {
        return Err(AggregationError::DimensionOutOfBounds(d));
    }
    if max_byzantine_f.saturating_mul(2).saturating_add(2) >= n
        || select_m == 0
        || select_m > n - max_byzantine_f
    {
        return Err(AggregationError::InvalidByzantineBound {
            n,
            f: max_byzantine_f,
        });
    }

    let mut w = 0;
    while w < n {
        if worker_grads[w].len() != d {
            return Err(AggregationError::DimensionOutOfBounds(worker_grads[w].len()));
        }
        w += 1;
    }

    let neighbors_to_sum = n - max_byzantine_f - 2;
    let mut scores = [0.0f64; AGG_MAX_WORKERS];
    let mut dists = [0.0f64; AGG_MAX_WORKERS];

    let mut i = 0;
    while i < n {
        let mut d_cnt = 0usize;
        let mut j = 0;
        while j < n {
            if i != j {
                let mut sq = 0.0f64;
                let mut dim = 0;
                while dim < d {
                    let gi = ftz_canonical_f32(worker_grads[i][dim]);
                    let gj = ftz_canonical_f32(worker_grads[j][dim]);
                    if !gi.is_finite() || !gj.is_finite() {
                        return Err(AggregationError::NonFiniteGradient);
                    }
                    let diff = (gi as f64) - (gj as f64);
                    sq += diff * diff;
                    dim += 1;
                }
                dists[d_cnt] = sq;
                d_cnt += 1;
            }
            j += 1;
        }

        let mut a = 1;
        while a < d_cnt {
            let key = dists[a];
            let mut b = a;
            while b > 0 && dists[b - 1] > key {
                dists[b] = dists[b - 1];
                b -= 1;
            }
            dists[b] = key;
            a += 1;
        }

        let mut score = 0.0f64;
        let mut k = 0;
        while k < neighbors_to_sum {
            score += dists[k];
            k += 1;
        }
        scores[i] = score;
        i += 1;
    }

    let mut order = [0usize; AGG_MAX_WORKERS];
    let mut idx = 0;
    while idx < n {
        order[idx] = idx;
        idx += 1;
    }
    let mut p = 1;
    while p < n {
        let key_idx = order[p];
        let key_score = scores[key_idx];
        let mut q = p;
        while q > 0 && scores[order[q - 1]] > key_score {
            order[q] = order[q - 1];
            q -= 1;
        }
        order[q] = key_idx;
        p += 1;
    }

    let mut acc = [0.0f64; AGG_MAX_DIM];
    let mut s = 0;
    while s < select_m {
        let wi = order[s];
        let mut dim = 0;
        while dim < d {
            acc[dim] += ftz_canonical_f32(worker_grads[wi][dim]) as f64;
            dim += 1;
        }
        s += 1;
    }
    let inv_m = 1.0 / (select_m as f64);
    let mut dim = 0;
    while dim < d {
        out_grad[dim] = ftz_canonical_f32((acc[dim] * inv_m) as f32);
        dim += 1;
    }

    Ok(MultiKrumResult {
        selected_indices: order,
        selected_count: select_m,
        best_krum_score: scores[order[0]] as f32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multikrum_and_trimmed_mean_reject_extreme_byzantine_poison() {
        let g0 = [1.0f32, 1.0, 1.0, 1.0];
        let g1 = [1.1f32, 0.9, 1.0, 1.05];
        let g2 = [0.95f32, 1.05, 0.98, 1.02];
        let g3 = [1.02f32, 0.99, 1.01, 0.97];
        let g_byz = [100_000.0f32, -100_000.0, 50_000.0, -50_000.0];
        let grads: [&[f32]; 5] = [&g0, &g1, &g2, &g3, &g_byz];

        let mut tm = [0.0f32; 4];
        assert_eq!(aggregate_trimmed_mean(&grads, 1, &mut tm), Ok(()));
        for &v in &tm {
            assert!((v - 1.0).abs() < 0.15);
        }

        let mut mk = [0.0f32; 4];
        let Ok(res) = select_multikrum_and_average(&grads, 1, 3, &mut mk) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(res.selected_count, 3);
        for i in 0..3 {
            assert_ne!(res.selected_indices[i], 4);
        }
        for &v in &mk {
            assert!((v - 1.0).abs() < 0.15);
        }
        assert!(aggregate_trimmed_mean(&grads[..3], (usize::MAX / 2) + 1, &mut tm).is_err());
        assert!(select_multikrum_and_average(&grads, usize::MAX / 2, 1, &mut mk).is_err());
    }
}