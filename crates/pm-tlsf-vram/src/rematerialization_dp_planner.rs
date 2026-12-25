use alloc::vec;
use alloc::vec::Vec;

pub const SLAB_BYTES_16MIB: u64 = 16 * 1024 * 1024;
pub const MAX_REMATERIALIZATION_LAYERS: usize = 128;
pub const VRAM_SAFE_WATERMARK_PCT: u64 = 85;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LayerActivationPolicy {
    KeepInVram,
    RecomputeOnBackward,
    AsyncOffloadStaging,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LayerCostProfile {
    pub activation_slabs: usize,
    pub recompute_cost_us: u32,
    pub staging_offload_us: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RematerializationPlan {
    pub policies: Vec<LayerActivationPolicy>,
    pub total_overhead_us: u64,
    pub vram_slabs_used: usize,
    pub vram_slab_ceiling: usize,
}

pub fn plan_optimal_rematerialization(
    layers: &[LayerCostProfile],
    total_vram_bytes: u64,
    reserved_weights_bytes: u64,
) -> Option<RematerializationPlan> {
    let n = layers.len();
    if n == 0 || n > MAX_REMATERIALIZATION_LAYERS {
        return None;
    }
    let safe_total = (((total_vram_bytes as u128) * (VRAM_SAFE_WATERMARK_PCT as u128)) / 100u128) as u64;
    let avail_bytes = safe_total.saturating_sub(reserved_weights_bytes);
    let cap_slabs = avail_bytes / SLAB_BYTES_16MIB;
    let max_dp_slabs = if cap_slabs > 256 {
        256
    } else {
        cap_slabs as usize
    };

    let inf = u64::MAX / 4;
    let mut dp = vec![vec![inf; max_dp_slabs + 1]; n + 1];
    let mut choice = vec![vec![LayerActivationPolicy::RecomputeOnBackward; max_dp_slabs + 1]; n];
    let mut prev_slab = vec![vec![0usize; max_dp_slabs + 1]; n];
    dp[0][0] = 0;

    for i in 0..n {
        let layer = layers[i];
        let alt_policy = if layer.staging_offload_us < layer.recompute_cost_us {
            LayerActivationPolicy::AsyncOffloadStaging
        } else {
            LayerActivationPolicy::RecomputeOnBackward
        };
        let alt_cost = if layer.staging_offload_us < layer.recompute_cost_us {
            layer.staging_offload_us as u64
        } else {
            layer.recompute_cost_us as u64
        };

        for s in 0..=max_dp_slabs {
            let cur_cost = dp[i][s];
            if cur_cost >= inf {
                continue;
            }
            let cand_alt = cur_cost + alt_cost;
            if cand_alt < dp[i + 1][s] {
                dp[i + 1][s] = cand_alt;
                choice[i][s] = alt_policy;
                prev_slab[i][s] = s;
            }
            if let Some(next_s) = s.checked_add(layer.activation_slabs)
                && next_s <= max_dp_slabs
                && cur_cost < dp[i + 1][next_s]
            {
                dp[i + 1][next_s] = cur_cost;
                choice[i][next_s] = LayerActivationPolicy::KeepInVram;
                prev_slab[i][next_s] = s;
            }
        }
    }

    let mut best_s = 0usize;
    let mut best_cost = inf;
    for s in 0..=max_dp_slabs {
        if dp[n][s] < best_cost {
            best_cost = dp[n][s];
            best_s = s;
        }
    }
    if best_cost >= inf {
        return None;
    }

    let mut policies = vec![LayerActivationPolicy::RecomputeOnBackward; n];
    let mut cur_s = best_s;
    let mut idx = n;
    while idx > 0 {
        idx -= 1;
        policies[idx] = choice[idx][cur_s];
        cur_s = prev_slab[idx][cur_s];
    }

    Some(RematerializationPlan {
        policies,
        total_overhead_us: best_cost,
        vram_slabs_used: best_s,
        vram_slab_ceiling: max_dp_slabs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rematerialization_dp_respects_85pct_vram_ceiling_on_4gib_mobile() {
        let mut layers = Vec::new();
        for i in 0..24 {
            layers.push(LayerCostProfile {
                activation_slabs: 2,
                recompute_cost_us: 1200 + (i * 50),
                staging_offload_us: if i % 2 == 0 { 900 } else { 1800 },
            });
        }
        let total_vram = 4 * 1024 * 1024 * 1024u64;
        let weights = 3072 * 1024 * 1024u64;
        let Some(plan) = plan_optimal_rematerialization(&layers, total_vram, weights) else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert!(plan.vram_slabs_used <= plan.vram_slab_ceiling);
        assert_eq!(plan.policies.len(), 24);
        assert!(plan.policies.contains(&LayerActivationPolicy::KeepInVram));
        assert!(plan.policies.contains(&LayerActivationPolicy::AsyncOffloadStaging));
    }

    #[test]
    fn rematerialization_dp_handles_u64_max_vram_without_overflow() {
        let layers = [LayerCostProfile {
            activation_slabs: 1,
            recompute_cost_us: 500,
            staging_offload_us: 700,
        }];
        let Some(plan) = plan_optimal_rematerialization(&layers, u64::MAX, 0) else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert_eq!(plan.vram_slab_ceiling, 256);
        assert_eq!(plan.policies, vec![LayerActivationPolicy::KeepInVram]);
    }
}