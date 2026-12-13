pub const CANARY_MAX_BATCH_SLOTS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CanaryMixError {
    InvalidBatchSize,
    CanaryCountExceedsBatch { canaries: usize, total: usize },
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SlotRole {
    RealJobShard = 0,
    HiddenCanaryTrap = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanaryMixPlan {
    pub total_slots: usize,
    pub canary_count: usize,
    pub roles: [SlotRole; CANARY_MAX_BATCH_SLOTS],
    pub original_index: [u16; CANARY_MAX_BATCH_SLOTS],
}

#[must_use]
fn vrf_stream_u64(vrf_output: &[u8; 64], step: u64) -> u64 {
    let base = ((step as usize) * 8) & 56;
    let w = u64::from_le_bytes([
        vrf_output[base],
        vrf_output[(base + 1) & 63],
        vrf_output[(base + 2) & 63],
        vrf_output[(base + 3) & 63],
        vrf_output[(base + 4) & 63],
        vrf_output[(base + 5) & 63],
        vrf_output[(base + 6) & 63],
        vrf_output[(base + 7) & 63],
    ]);
    let mut z = w ^ step.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[must_use]
pub fn mix_canaries_with_vrf(
    real_shard_count: usize,
    canary_count: usize,
    vrf_output_64: &[u8; 64],
) -> Result<CanaryMixPlan, CanaryMixError> {
    let total = real_shard_count.saturating_add(canary_count);
    if total == 0 || total > CANARY_MAX_BATCH_SLOTS {
        return Err(CanaryMixError::InvalidBatchSize);
    }
    if canary_count > total {
        return Err(CanaryMixError::CanaryCountExceedsBatch {
            canaries: canary_count,
            total,
        });
    }

    let mut roles = [SlotRole::RealJobShard; CANARY_MAX_BATCH_SLOTS];
    let mut orig = [0u16; CANARY_MAX_BATCH_SLOTS];

    let mut i = 0;
    while i < real_shard_count {
        roles[i] = SlotRole::RealJobShard;
        orig[i] = i as u16;
        i += 1;
    }
    let mut c = 0;
    while c < canary_count {
        roles[real_shard_count + c] = SlotRole::HiddenCanaryTrap;
        orig[real_shard_count + c] = c as u16;
        c += 1;
    }

    let mut step = 0u64;
    let mut idx = total;
    while idx > 1 {
        idx -= 1;
        let bound = (idx + 1) as u64;
        let limit = u64::MAX - (u64::MAX % bound);
        let mut draw = vrf_stream_u64(vrf_output_64, step);
        step += 1;
        while draw >= limit {
            draw = vrf_stream_u64(vrf_output_64, step);
            step += 1;
        }
        let j = (draw % bound) as usize;
        roles.swap(idx, j);
        orig.swap(idx, j);
    }

    Ok(CanaryMixPlan {
        total_slots: total,
        canary_count,
        roles,
        original_index: orig,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fisher_yates_vrf_preserves_exact_canary_and_real_counts() {
        let vrf = [0x6Au8; 64];
        let Ok(plan) = mix_canaries_with_vrf(28, 4, &vrf) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(plan.total_slots, 32);
        let mut canaries = 0usize;
        let mut reals = 0usize;
        for i in 0..plan.total_slots {
            match plan.roles[i] {
                SlotRole::HiddenCanaryTrap => canaries += 1,
                SlotRole::RealJobShard => reals += 1,
            }
        }
        assert_eq!(canaries, 4);
        assert_eq!(reals, 28);
    }
}