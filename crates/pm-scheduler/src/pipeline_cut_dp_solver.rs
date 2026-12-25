pub const PIPELINE_MAX_LAYERS: usize = 64;
pub const PIPELINE_MAX_STAGES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PipelineCutError {
    InvalidLayerOrStageCount,
    InfeasibleVramAssignment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipelineLayerSpec {
    pub compute_flops_m: u64,
    pub vram_bytes: u64,
    pub output_activation_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipelineStageSpec {
    pub speed_mflops_per_ms: u64,
    pub vram_budget_bytes: u64,
    pub egress_bytes_per_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipelineCutPlan {
    pub stage_count: usize,
    pub layer_starts: [usize; PIPELINE_MAX_STAGES],
    pub layer_ends: [usize; PIPELINE_MAX_STAGES],
    pub bottleneck_ms: u64,
}

#[must_use]
pub fn solve_pipeline_cut_dp(
    layers: &[PipelineLayerSpec],
    stages: &[PipelineStageSpec],
) -> Result<PipelineCutPlan, PipelineCutError> {
    let l_count = layers.len();
    let s_count = stages.len();
    if l_count == 0
        || s_count == 0
        || s_count > l_count
        || l_count > PIPELINE_MAX_LAYERS
        || s_count > PIPELINE_MAX_STAGES
    {
        return Err(PipelineCutError::InvalidLayerOrStageCount);
    }

    let mut pref_flops = [0u128; PIPELINE_MAX_LAYERS + 1];
    let mut pref_vram = [0u128; PIPELINE_MAX_LAYERS + 1];
    let mut i = 0;
    while i < l_count {
        pref_flops[i + 1] = pref_flops[i] + (layers[i].compute_flops_m as u128);
        pref_vram[i + 1] = pref_vram[i] + (layers[i].vram_bytes as u128);
        i += 1;
    }

    let mut dp = [[u64::MAX; PIPELINE_MAX_LAYERS + 1]; PIPELINE_MAX_STAGES + 1];
    let mut parent = [[0usize; PIPELINE_MAX_LAYERS + 1]; PIPELINE_MAX_STAGES + 1];
    dp[0][0] = 0;

    let mut s = 1usize;
    while s <= s_count {
        let stage = stages[s - 1];
        let speed = stage.speed_mflops_per_ms.max(1) as u128;
        let egress = stage.egress_bytes_per_ms.max(1);

        let mut end = s;
        while end <= l_count {
            let mut start = s - 1;
            while start < end {
                let prev_cost = dp[s - 1][start];
                if prev_cost != u64::MAX {
                    let vram = pref_vram[end] - pref_vram[start];
                    if vram <= (stage.vram_budget_bytes as u128) {
                        let flops = pref_flops[end] - pref_flops[start];
                        let comp_ms_u128 = flops.div_ceil(speed);
                        let comp_ms = u64::try_from(comp_ms_u128).unwrap_or(u64::MAX);
                        let comm_ms = if s < s_count {
                            layers[end - 1].output_activation_bytes.div_ceil(egress)
                        } else {
                            0
                        };
                        let stage_ms = comp_ms.saturating_add(comm_ms);
                        let cand = if prev_cost > stage_ms {
                            prev_cost
                        } else {
                            stage_ms
                        };
                        if cand < dp[s][end] {
                            dp[s][end] = cand;
                            parent[s][end] = start;
                        }
                    }
                }
                start += 1;
            }
            end += 1;
        }
        s += 1;
    }

    let bottleneck = dp[s_count][l_count];
    if bottleneck == u64::MAX {
        return Err(PipelineCutError::InfeasibleVramAssignment);
    }

    let mut starts = [0usize; PIPELINE_MAX_STAGES];
    let mut ends = [0usize; PIPELINE_MAX_STAGES];
    let mut cur_end = l_count;
    let mut st = s_count;
    while st > 0 {
        let cur_start = parent[st][cur_end];
        starts[st - 1] = cur_start;
        ends[st - 1] = cur_end;
        cur_end = cur_start;
        st -= 1;
    }

    Ok(PipelineCutPlan {
        stage_count: s_count,
        layer_starts: starts,
        layer_ends: ends,
        bottleneck_ms: bottleneck,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipeline_dp_minimizes_bottleneck_under_heterogeneous_vram() {
        let layers = [
            PipelineLayerSpec { compute_flops_m: 100, vram_bytes: 50, output_activation_bytes: 10 },
            PipelineLayerSpec { compute_flops_m: 100, vram_bytes: 50, output_activation_bytes: 10 },
            PipelineLayerSpec { compute_flops_m: 200, vram_bytes: 50, output_activation_bytes: 10 },
            PipelineLayerSpec { compute_flops_m: 200, vram_bytes: 50, output_activation_bytes: 10 },
            PipelineLayerSpec { compute_flops_m: 400, vram_bytes: 50, output_activation_bytes: 10 },
            PipelineLayerSpec { compute_flops_m: 400, vram_bytes: 50, output_activation_bytes: 10 },
        ];
        let stages = [
            PipelineStageSpec { speed_mflops_per_ms: 10, vram_budget_bytes: 120, egress_bytes_per_ms: 10 },
            PipelineStageSpec { speed_mflops_per_ms: 20, vram_budget_bytes: 120, egress_bytes_per_ms: 10 },
            PipelineStageSpec { speed_mflops_per_ms: 40, vram_budget_bytes: 120, egress_bytes_per_ms: 10 },
        ];
        let Ok(plan) = solve_pipeline_cut_dp(&layers, &stages) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(plan.layer_starts[0], 0);
        assert_eq!(plan.layer_ends[0], 2);
        assert_eq!(plan.layer_starts[1], 2);
        assert_eq!(plan.layer_ends[1], 4);
        assert_eq!(plan.layer_starts[2], 4);
        assert_eq!(plan.layer_ends[2], 6);
        assert_eq!(plan.bottleneck_ms, 21);
        let huge_layers = [
            PipelineLayerSpec { compute_flops_m: 1, vram_bytes: u64::MAX, output_activation_bytes: 0 },
            PipelineLayerSpec { compute_flops_m: 1, vram_bytes: 100, output_activation_bytes: 0 },
            PipelineLayerSpec { compute_flops_m: 1, vram_bytes: 100, output_activation_bytes: 0 },
        ];
        let tiny_stages = [
            PipelineStageSpec { speed_mflops_per_ms: 1, vram_budget_bytes: u64::MAX, egress_bytes_per_ms: 1 },
            PipelineStageSpec { speed_mflops_per_ms: 1, vram_budget_bytes: 10, egress_bytes_per_ms: 1 },
        ];
        assert_eq!(solve_pipeline_cut_dp(&huge_layers, &tiny_stages), Err(PipelineCutError::InfeasibleVramAssignment));
    }
}