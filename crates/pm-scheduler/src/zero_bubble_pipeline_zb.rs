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

    let total_target = stages * microbatches * 3;
    let mut completed = 0usize;
    let mut tick = 0u32;
    let max_ticks = (microbatches as u32 + stages as u32 * 4) * (t_f + t_b + t_w) + 64;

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
                let end = tick + dur;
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
        tick += 1;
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
    let useful = (microbatches as u32) * (t_f + t_b + t_w);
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
    let mut f_start = vec![vec![0u32; m]; p];
    let mut f_end = vec![vec![0u32; m]; p];
    let mut b_start = vec![vec![0u32; m]; p];
    let mut b_end = vec![vec![0u32; m]; p];
    let mut w_start = vec![vec![0u32; m]; p];

    for s in 0..p {
        let mut prev_end = 0u32;
        for op in sched.stage_ops[s].iter() {
            if op.start_tick < prev_end || op.end_tick <= op.start_tick {
                return false;
            }
            prev_end = op.end_tick;
            match op.kind {
                PipelineOpKind::Forward => {
                    f_start[s][op.microbatch] = op.start_tick;
                    f_end[s][op.microbatch] = op.end_tick;
                }
                PipelineOpKind::BackwardInput => {
                    b_start[s][op.microbatch] = op.start_tick;
                    b_end[s][op.microbatch] = op.end_tick;
                }
                PipelineOpKind::BackwardWeight => {
                    w_start[s][op.microbatch] = op.start_tick;
                }
            }
        }
    }

    for s in 0..p {
        for mb in 0..m {
            if s + 1 < p {
                if f_end[s][mb] > f_start[s + 1][mb] {
                    return false;
                }
                if b_end[s + 1][mb] > b_start[s][mb] {
                    return false;
                }
            }
            if f_end[s][mb] > b_start[s][mb] || b_end[s][mb] > w_start[s][mb] {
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
    }
}