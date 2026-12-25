use alloc::vec;
use alloc::vec::Vec;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ZbMode {
    ZbH1MemoryMatched,
    ZbH2ZeroBubble,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PipelineOpKind {
    Forward,
    BackwardInput,
    BackwardWeight,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ScheduledPipeOp {
    pub stage: usize,
    pub microbatch: usize,
    pub kind: PipelineOpKind,
    pub start_tick: u32,
    pub end_tick: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZbScheduleResult {
    pub stages: usize,
    pub microbatches: usize,
    pub mode: ZbMode,
    pub makespan_ticks: u32,
    pub useful_ticks_per_stage: u32,
    pub bubble_bps: u32,
    pub peak_inflight_activations: usize,
    pub stage_ops: Vec<Vec<ScheduledPipeOp>>,
}

pub fn synthesize_zb_pipeline_schedule(
    stages: usize,
    microbatches: usize,
    t_f: u32,
    t_b: u32,
    t_w: u32,
    mode: ZbMode,
) -> Option<ZbScheduleResult> {
    if stages == 0 || microbatches == 0 || t_f == 0 || t_b == 0 || t_w == 0 {
        return None;
    }
    let mut f_done = vec![vec![None::<u32>; microbatches]; stages];
    let mut b_done = vec![vec![None::<u32>; microbatches]; stages];
    let mut w_done = vec![vec![None::<u32>; microbatches]; stages];

    let mut next_f = vec![0usize; stages];
    let mut next_b = vec![0usize; stages];
    let mut next_w = vec![0usize; stages];
    let mut busy_until = vec![0u32; stages];
    let mut stage_ops = vec![Vec::<ScheduledPipeOp>::with_capacity(microbatches * 3); stages];
    let mut peak_mem = vec![0usize; stages];

    let mut max_cap = vec![0usize; stages];
    let mut warmup_target = vec![0usize; stages];
    for s in 0..stages {
        match mode {
            ZbMode::ZbH1MemoryMatched => {
                max_cap[s] = stages;
                warmup_target[s] = if stages - s < microbatches {
                    stages - s
                } else {
                    microbatches
                };
            }
            ZbMode::ZbH2ZeroBubble => {
                max_cap[s] = stages * 2;
                let w = (stages - s) * 2;
                warmup_target[s] = if w < microbatches { w } else { microbatches };
            }
        }
    }

    let total_target = stages.checked_mul(microbatches)?.checked_mul(3)?;
    let mut completed = 0usize;
    let mut tick = 0u32;
    let mb_u32 = u32::try_from(microbatches).ok()?;
    let st_u32 = u32::try_from(stages).ok()?;
    let sum_t = t_f.checked_add(t_b)?.checked_add(t_w)?;
    let max_ticks = mb_u32
        .checked_add(st_u32.checked_mul(4)?)?
        .checked_mul(sum_t)?
        .checked_add(64)?;

    while completed < total_target && tick <= max_ticks {
        for s in 0..stages {
            if busy_until[s] > tick {
                continue;
            }
            let inflight = next_f[s] - next_w[s];
            let f_ready = next_f[s] < microbatches
                && inflight < max_cap[s]
                && (s == 0
                    || match f_done[s - 1][next_f[s]] {
                        Some(ft) => ft <= tick,
                        None => false,
                    });
            let b_ready = next_b[s] < microbatches
                && match f_done[s][next_b[s]] {
                    Some(ft) => ft <= tick,
                    None => false,
                }
                && (s + 1 == stages
                    || match b_done[s + 1][next_b[s]] {
                        Some(bt) => bt <= tick,
                        None => false,
                    });
            let w_ready = next_w[s] < microbatches
                && match b_done[s][next_w[s]] {
                    Some(bt) => bt <= tick,
                    None => false,
                };

            let chosen = if next_f[s] < warmup_target[s] && f_ready {
                Some((PipelineOpKind::Forward, next_f[s], t_f))
            } else if b_ready {
                Some((PipelineOpKind::BackwardInput, next_b[s], t_b))
            } else if inflight >= max_cap[s] && w_ready {
                Some((PipelineOpKind::BackwardWeight, next_w[s], t_w))
            } else if f_ready {
                Some((PipelineOpKind::Forward, next_f[s], t_f))
            } else if w_ready {
                Some((PipelineOpKind::BackwardWeight, next_w[s], t_w))
            } else {
                None
            };

            if let Some((kind, mb, dur)) = chosen {
                let end = tick.checked_add(dur)?;
                stage_ops[s].push(ScheduledPipeOp {
                    stage: s,
                    microbatch: mb,
                    kind,
                    start_tick: tick,
                    end_tick: end,
                });
                busy_until[s] = end;
                match kind {
                    PipelineOpKind::Forward => {
                        f_done[s][mb] = Some(end);
                        next_f[s] += 1;
                        let cur_mem = next_f[s] - next_w[s];
                        if cur_mem > peak_mem[s] {
                            peak_mem[s] = cur_mem;
                        }
                    }
                    PipelineOpKind::BackwardInput => {
                        b_done[s][mb] = Some(end);
                        next_b[s] += 1;
                    }
                    PipelineOpKind::BackwardWeight => {
                        w_done[s][mb] = Some(end);
                        next_w[s] += 1;
                    }
                }
                completed += 1;
            }
        }
        tick = tick.checked_add(1)?;
    }

    if completed != total_target {
        return None;
    }

    let mut makespan = 0u32;
    let mut peak_all = 0usize;
    for s in 0..stages {
        if busy_until[s] > makespan {
            makespan = busy_until[s];
        }
        if peak_mem[s] > peak_all {
            peak_all = peak_mem[s];
        }
    }
    if makespan == 0 {
        return None;
    }
    let useful = mb_u32.checked_mul(sum_t)?;
    let bubble_ticks = makespan.saturating_sub(useful);
    let bubble_bps = ((bubble_ticks as u64 * 10_000) / (makespan as u64)) as u32;

    Some(ZbScheduleResult {
        stages,
        microbatches,
        mode,
        makespan_ticks: makespan,
        useful_ticks_per_stage: useful,
        bubble_bps,
        peak_inflight_activations: peak_all,
        stage_ops,
    })
}

pub fn verify_zb_dependencies(sched: &ZbScheduleResult) -> bool {
    let p = sched.stages;
    let m = sched.microbatches;
    if p == 0 || m == 0 || sched.stage_ops.len() != p {
        return false;
    }
    let mut f_start = vec![vec![None::<u32>; m]; p];
    let mut f_end = vec![vec![None::<u32>; m]; p];
    let mut b_start = vec![vec![None::<u32>; m]; p];
    let mut b_end = vec![vec![None::<u32>; m]; p];
    let mut w_start = vec![vec![None::<u32>; m]; p];

    for s in 0..p {
        let mut prev_end = 0u32;
        for op in sched.stage_ops[s].iter() {
            if op.stage != s || op.microbatch >= m || op.start_tick < prev_end || op.end_tick <= op.start_tick {
                return false;
            }
            prev_end = op.end_tick;
            match op.kind {
                PipelineOpKind::Forward => {
                    if f_start[s][op.microbatch].is_some() {
                        return false;
                    }
                    f_start[s][op.microbatch] = Some(op.start_tick);
                    f_end[s][op.microbatch] = Some(op.end_tick);
                }
                PipelineOpKind::BackwardInput => {
                    if b_start[s][op.microbatch].is_some() {
                        return false;
                    }
                    b_start[s][op.microbatch] = Some(op.start_tick);
                    b_end[s][op.microbatch] = Some(op.end_tick);
                }
                PipelineOpKind::BackwardWeight => {
                    if w_start[s][op.microbatch].is_some() {
                        return false;
                    }
                    w_start[s][op.microbatch] = Some(op.start_tick);
                }
            }
        }
    }

    for s in 0..p {
        for mb in 0..m {
            let (Some(fe), Some(bs), Some(be), Some(ws)) = (
                f_end[s][mb],
                b_start[s][mb],
                b_end[s][mb],
                w_start[s][mb],
            ) else {
                return false;
            };
            if s + 1 < p {
                let (Some(next_fs), Some(next_be)) = (f_start[s + 1][mb], b_end[s + 1][mb]) else {
                    return false;
                };
                if fe > next_fs || next_be > bs {
                    return false;
                }
            }
            if fe > bs || be > ws {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zb_h1_and_zb_h2_reduce_bubble_and_preserve_all_dependencies() {
        let Some(h1) = synthesize_zb_pipeline_schedule(16, 32, 1, 1, 1, ZbMode::ZbH1MemoryMatched) else {
            assert!(core::hint::black_box(false));
            return;
        };
        let Some(h2) = synthesize_zb_pipeline_schedule(16, 32, 1, 1, 1, ZbMode::ZbH2ZeroBubble) else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert!(verify_zb_dependencies(&h1));
        assert!(verify_zb_dependencies(&h2));
        assert!(h1.peak_inflight_activations <= 16);
        assert!(h1.bubble_bps < 1900);
        assert!(h2.bubble_bps < h1.bubble_bps);
        assert!(synthesize_zb_pipeline_schedule(1, 1, u32::MAX, 1, 1, ZbMode::ZbH1MemoryMatched).is_none());
        let empty = ZbScheduleResult {
            stages: 2,
            microbatches: 2,
            mode: ZbMode::ZbH1MemoryMatched,
            makespan_ticks: 0,
            useful_ticks_per_stage: 0,
            bubble_bps: 0,
            peak_inflight_activations: 0,
            stage_ops: vec![vec![], vec![]],
        };
        assert!(!verify_zb_dependencies(&empty));
    }

    #[test]
    fn prop_zb_schedule_dependencies_across_modes_and_shapes() {
        assert!(synthesize_zb_pipeline_schedule(0, 4, 1, 1, 1, ZbMode::ZbH1MemoryMatched).is_none());
        assert!(synthesize_zb_pipeline_schedule(4, 0, 1, 1, 1, ZbMode::ZbH2ZeroBubble).is_none());
        assert!(synthesize_zb_pipeline_schedule(4, 4, 0, 1, 1, ZbMode::ZbH1MemoryMatched).is_none());
        for stages in 1..=4usize {
            for microbatches in 1..=8usize {
                for mode in [ZbMode::ZbH1MemoryMatched, ZbMode::ZbH2ZeroBubble] {
                    let Some(sched) = synthesize_zb_pipeline_schedule(stages, microbatches, 2, 3, 1, mode) else {
                        assert!(core::hint::black_box(false));
                        return;
                    };
                    assert!(verify_zb_dependencies(&sched));
                    assert!(sched.bubble_bps <= 10_000);
                    assert!(sched.makespan_ticks >= sched.useful_ticks_per_stage);
                }
            }
        }
    }
}