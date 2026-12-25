use alloc::vec;
use alloc::vec::Vec;

use crate::{
    MoeError, EXP2_REMEZ_DEG5_Q824, LOG2_E_Q824, LOG2_S_REMEZ_DEG5_Q824, NUM_EXPERTS, Q824_ONE,
    Q824_SHIFT, TOP_K,
};

const NEG_INF_Q824: i64 = -(60i64 << Q824_SHIFT);
const EXP_MIN_Q824: i64 = -(24i64 << Q824_SHIFT);
const EXP_MAX_Q824: i64 = 30i64 << Q824_SHIFT;
const LOG2_TWO_Q824: i64 = Q824_ONE;

pub const fn mul_q824(a: i64, b: i64) -> i64 {
    (((a as i128) * (b as i128)) >> Q824_SHIFT) as i64
}

pub const fn div_q824(num: i64, den: i64) -> i64 {
    if den == 0 {
        return 0;
    }
    (((num as i128) << Q824_SHIFT) / (den as i128)) as i64
}

pub const fn exp2_q824(x: i64) -> i64 {
    if x <= EXP_MIN_Q824 {
        return 0;
    }
    if x >= EXP_MAX_Q824 {
        return 1i64 << 54;
    }
    let k = x >> Q824_SHIFT;
    let f = x & (Q824_ONE - 1);
    let mut acc = EXP2_REMEZ_DEG5_Q824[5];
    let mut i = 4usize;
    loop {
        acc = EXP2_REMEZ_DEG5_Q824[i] + mul_q824(acc, f);
        if i == 0 {
            break;
        }
        i -= 1;
    }
    if acc <= 0 {
        return 0;
    }
    if k >= 0 {
        acc << (k as u32)
    } else {
        acc >> ((-k) as u32)
    }
}

pub const fn log2_q824(x: i64) -> i64 {
    if x <= 0 {
        return NEG_INF_Q824;
    }
    let ux = x as u64;
    let msb = 63u32 - ux.leading_zeros();
    let k = (msb as i64) - (Q824_SHIFT as i64);
    let base = 1u128 << msb;
    let ux128 = ux as u128;
    let s = (((ux128 - base) << Q824_SHIFT) / (ux128 + base)) as i64;
    let mut acc = LOG2_S_REMEZ_DEG5_Q824[5];
    let mut i = 4usize;
    loop {
        acc = LOG2_S_REMEZ_DEG5_Q824[i] + mul_q824(acc, s);
        if i == 0 {
            break;
        }
        i -= 1;
    }
    (k << Q824_SHIFT) + acc
}

pub fn log2sumexp_q824(vals: &[i64]) -> i64 {
    if vals.is_empty() {
        return NEG_INF_Q824;
    }
    let mut mx = vals[0];
    for &v in &vals[1..] {
        if v > mx {
            mx = v;
        }
    }
    if mx <= NEG_INF_Q824 {
        return NEG_INF_Q824;
    }
    let mut acc = 0i128;
    for &v in vals {
        let diff = v.saturating_sub(mx);
        if diff > EXP_MIN_Q824 {
            acc += exp2_q824(diff) as i128;
        }
    }
    if acc <= 0 {
        return mx;
    }
    let capped = if acc > (i64::MAX as i128) {
        i64::MAX
    } else {
        acc as i64
    };
    mx.saturating_add(log2_q824(capped))
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SinkhornConfig {
    pub inv_temp_q824: i64,
    pub lambda_rtt_q824: i64,
    pub lambda_queue_q824: i64,
    pub iterations: usize,
}

impl SinkhornConfig {
    pub const fn default_balanced() -> Self {
        Self {
            inv_temp_q824: Q824_ONE,
            lambda_rtt_q824: Q824_ONE / 16,
            lambda_queue_q824: Q824_ONE / 8,
            iterations: 12,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TokenTop2Assignment {
    pub token_idx: u16,
    pub expert_0: u8,
    pub expert_1: u8,
    pub weight_0_q824: i64,
    pub weight_1_q824: i64,
    pub assigned_count: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchRoutingPlan {
    pub batch_size: usize,
    pub assignments: Vec<TokenTop2Assignment>,
    pub expert_loads: [u32; NUM_EXPERTS],
    pub expert_caps: [u32; NUM_EXPERTS],
    pub dropped_slots: u32,
    pub max_expert_load: u32,
}

pub fn uniform_feasible_caps(batch_size: usize, capacity_factor_num: u32, capacity_factor_den: u32) -> [u32; NUM_EXPERTS] {
    let den = if capacity_factor_den == 0 { 1 } else { capacity_factor_den };
    let num = if capacity_factor_num < den { den } else { capacity_factor_num };
    let total_needed = (batch_size as u64).saturating_mul(TOP_K as u64);
    let scaled = total_needed
        .saturating_mul(u64::from(num))
        .div_ceil(u64::from(den));
    let min_cap = total_needed.div_ceil(NUM_EXPERTS as u64);
    let cap = scaled
        .div_ceil(NUM_EXPERTS as u64)
        .max(min_cap)
        .min(u64::from(u32::MAX)) as u32;
    [cap; NUM_EXPERTS]
}

pub fn check_top2_capacity_feasible(batch_size: usize, caps: &[u32; NUM_EXPERTS]) -> bool {
    let b = batch_size as u64;
    let mut effective_sum = 0u64;
    for &c in caps {
        effective_sum = effective_sum.saturating_add(u64::from(c).min(b));
    }
    effective_sum >= b.saturating_mul(TOP_K as u64)
}

pub fn solve_sinkhorn_inequality_q824(
    logits_q824: &[i64],
    batch_size: usize,
    rtt_cost_q824: &[i64; NUM_EXPERTS],
    queue_cost_q824: &[i64; NUM_EXPERTS],
    expert_caps: &[u32; NUM_EXPERTS],
    cfg: &SinkhornConfig,
) -> Result<Vec<i64>, MoeError> {
    if batch_size == 0 {
        return Err(MoeError::EmptyBatch);
    }
    if logits_q824.len() != batch_size.saturating_mul(NUM_EXPERTS) {
        return Err(MoeError::InvalidLogitShape);
    }
    if cfg.inv_temp_q824 <= 0 {
        return Err(MoeError::InvalidTemperature);
    }

    let mut scores = vec![NEG_INF_Q824; batch_size * NUM_EXPERTS];
    for b in 0..batch_size {
        let row_off = b * NUM_EXPERTS;
        for e in 0..NUM_EXPERTS {
            if expert_caps[e] == 0 {
                scores[row_off + e] = NEG_INF_Q824;
            } else {
                let raw = logits_q824[row_off + e]
                    .saturating_sub(mul_q824(cfg.lambda_rtt_q824, rtt_cost_q824[e]))
                    .saturating_sub(mul_q824(cfg.lambda_queue_q824, queue_cost_q824[e]));
                let scaled_ln = mul_q824(raw, cfg.inv_temp_q824);
                scores[row_off + e] = mul_q824(scaled_ln, LOG2_E_Q824);
            }
        }
    }

    let mut log2_caps = [NEG_INF_Q824; NUM_EXPERTS];
    for e in 0..NUM_EXPERTS {
        if expert_caps[e] > 0 {
            log2_caps[e] = log2_q824((i64::from(expert_caps[e])) << Q824_SHIFT);
        }
    }

    let mut u = vec![0i64; batch_size];
    let mut v = [0i64; NUM_EXPERTS];
    let mut row_buf = [0i64; NUM_EXPERTS];
    let mut col_buf = vec![0i64; batch_size];

    let iters = if cfg.iterations == 0 { 1 } else { cfg.iterations };
    for _ in 0..iters {
        for b in 0..batch_size {
            let row_off = b * NUM_EXPERTS;
            for e in 0..NUM_EXPERTS {
                row_buf[e] = scores[row_off + e].saturating_add(v[e]);
            }
            u[b] = LOG2_TWO_Q824.saturating_sub(log2sumexp_q824(&row_buf));
        }

        for e in 0..NUM_EXPERTS {
            if expert_caps[e] == 0 {
                v[e] = NEG_INF_Q824;
            } else {
                for b in 0..batch_size {
                    col_buf[b] = scores[b * NUM_EXPERTS + e].saturating_add(u[b]);
                }
                let cand = log2_caps[e].saturating_sub(log2sumexp_q824(&col_buf));
                v[e] = if cand < 0 { cand } else { 0 };
            }
        }
    }

    let mut plan = vec![0i64; batch_size * NUM_EXPERTS];
    for b in 0..batch_size {
        let row_off = b * NUM_EXPERTS;
        for e in 0..NUM_EXPERTS {
            if expert_caps[e] > 0 {
                let log2_p = scores[row_off + e]
                    .saturating_add(u[b])
                    .saturating_add(v[e]);
                plan[row_off + e] = exp2_q824(log2_p);
            }
        }
    }
    Ok(plan)
}

fn normalize_top2_weights(p0: i64, p1: i64) -> (i64, i64) {
    let s0 = if p0 > 0 { p0 as i128 } else { 0i128 };
    let s1 = if p1 > 0 { p1 as i128 } else { 0i128 };
    let sum = s0 + s1;
    if sum <= 0 {
        let half = Q824_ONE / 2;
        return (half, Q824_ONE - half);
    }
    let mut w0 = ((s0 << Q824_SHIFT) / sum) as i64;
    if w0 < 0 {
        w0 = 0;
    }
    if w0 > Q824_ONE {
        w0 = Q824_ONE;
    }
    (w0, Q824_ONE - w0)
}

pub fn route_batch_top2_sinkhorn(
    logits_q824: &[i64],
    batch_size: usize,
    rtt_cost_q824: &[i64; NUM_EXPERTS],
    queue_cost_q824: &[i64; NUM_EXPERTS],
    expert_caps: &[u32; NUM_EXPERTS],
    cfg: &SinkhornConfig,
) -> Result<BatchRoutingPlan, MoeError> {
    let transport = solve_sinkhorn_inequality_q824(
        logits_q824,
        batch_size,
        rtt_cost_q824,
        queue_cost_q824,
        expert_caps,
        cfg,
    )?;

    let mut candidates: Vec<(i64, usize, usize)> = Vec::with_capacity(batch_size * NUM_EXPERTS);
    for b in 0..batch_size {
        let off = b * NUM_EXPERTS;
        for e in 0..NUM_EXPERTS {
            if expert_caps[e] > 0 {
                candidates.push((transport[off + e], b, e));
            }
        }
    }
    candidates.sort_unstable_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
    });

    let mut loads = [0u32; NUM_EXPERTS];
    let mut slots: Vec<[Option<usize>; TOP_K]> = vec![[None, None]; batch_size];
    let mut counts: Vec<usize> = vec![0usize; batch_size];

    for &(_score, b, e) in &candidates {
        if counts[b] < TOP_K && loads[e] < expert_caps[e] {
            let already = (counts[b] == 1) && (slots[b][0] == Some(e));
            if !already {
                slots[b][counts[b]] = Some(e);
                counts[b] += 1;
                loads[e] += 1;
            }
        }
    }

    for b in 0..batch_size {
        while counts[b] < TOP_K {
            let mut best_e: Option<usize> = None;
            let mut best_score = i64::MIN;
            let off = b * NUM_EXPERTS;
            for e in 0..NUM_EXPERTS {
                if loads[e] < expert_caps[e] {
                    let already = (counts[b] == 1) && (slots[b][0] == Some(e));
                    if !already {
                        let sc = transport[off + e];
                        if sc > best_score {
                            best_score = sc;
                            best_e = Some(e);
                        }
                    }
                }
            }
            if let Some(e) = best_e {
                slots[b][counts[b]] = Some(e);
                counts[b] += 1;
                loads[e] += 1;
            } else {
                break;
            }
        }
    }

    for b in 0..batch_size {
        while counts[b] < TOP_K {
            let mut best_swap: Option<(i64, usize, usize, usize)> = None;
            let b_off = b * NUM_EXPERTS;
            for e_free in 0..NUM_EXPERTS {
                if loads[e_free] >= expert_caps[e_free] {
                    continue;
                }
                for b2 in 0..batch_size {
                    if b2 == b || counts[b2] == 0 {
                        continue;
                    }
                    let b2_has_free =
                        slots[b2][0] == Some(e_free) || slots[b2][1] == Some(e_free);
                    if b2_has_free {
                        continue;
                    }
                    let b2_off = b2 * NUM_EXPERTS;
                    for slot_idx in 0..counts[b2] {
                        if let Some(e_other) = slots[b2][slot_idx] {
                            let b_has_other =
                                slots[b][0] == Some(e_other) || slots[b][1] == Some(e_other);
                            if !b_has_other {
                                let delta = transport[b_off + e_other]
                                    .saturating_add(transport[b2_off + e_free])
                                    .saturating_sub(transport[b2_off + e_other]);
                                let replace = match best_swap {
                                    None => true,
                                    Some((cur_d, _, _, _)) => delta > cur_d,
                                };
                                if replace {
                                    best_swap = Some((delta, b2, slot_idx, e_free));
                                }
                            }
                        }
                    }
                }
            }
            if let Some((_, b2, slot_idx, e_free)) = best_swap {
                if let Some(e_other) = slots[b2][slot_idx] {
                    slots[b2][slot_idx] = Some(e_free);
                    loads[e_free] += 1;
                    slots[b][counts[b]] = Some(e_other);
                    counts[b] += 1;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
    }

    let mut assignments = Vec::with_capacity(batch_size);
    let mut dropped_slots = 0u32;
    for b in 0..batch_size {
        let off = b * NUM_EXPERTS;
        let c = counts[b];
        dropped_slots = dropped_slots.saturating_add((TOP_K - c) as u32);
        let (e0, e1, w0, w1) = match (slots[b][0], slots[b][1]) {
            (Some(a), Some(d)) => {
                let pa = transport[off + a];
                let pd = transport[off + d];
                if pd > pa {
                    let (wa, wb) = normalize_top2_weights(pd, pa);
                    (d as u8, a as u8, wa, wb)
                } else {
                    let (wa, wb) = normalize_top2_weights(pa, pd);
                    (a as u8, d as u8, wa, wb)
                }
            }
            (Some(a), None) => (a as u8, a as u8, Q824_ONE, 0),
            _ => (0, 0, 0, 0),
        };
        assignments.push(TokenTop2Assignment {
            token_idx: b as u16,
            expert_0: e0,
            expert_1: e1,
            weight_0_q824: w0,
            weight_1_q824: w1,
            assigned_count: c as u8,
        });
    }

    let mut max_expert_load = 0u32;
    for &ld in &loads {
        if ld > max_expert_load {
            max_expert_load = ld;
        }
    }

    Ok(BatchRoutingPlan {
        batch_size,
        assignments,
        expert_loads: loads,
        expert_caps: *expert_caps,
        dropped_slots,
        max_expert_load,
    })
}