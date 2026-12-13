#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HypergeometricError {
    EmptyBatch,
    CorruptExceedsBatch,
    InvalidTargetMissProb,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HypergeometricPlan {
    pub batch_size: u32,
    pub assumed_corrupt_shards: u32,
    pub required_audits: u32,
    pub achieved_miss_probability: f64,
}

#[must_use]
pub fn hypergeometric_miss_probability(
    batch_size: u32,
    corrupt_shards: u32,
    audit_samples: u32,
) -> f64 {
    if batch_size == 0 || corrupt_shards == 0 {
        return 1.0;
    }
    if corrupt_shards >= batch_size || audit_samples > batch_size - corrupt_shards {
        return 0.0;
    }
    let mut prob = 1.0f64;
    let mut i = 0u32;
    while i < audit_samples {
        let num = (batch_size - corrupt_shards - i) as f64;
        let den = (batch_size - i) as f64;
        prob *= num / den;
        i += 1;
    }
    prob
}

#[must_use]
pub fn plan_hypergeometric_audits(
    batch_size: u32,
    assumed_corrupt_shards: u32,
    target_miss_prob: f64,
) -> Result<HypergeometricPlan, HypergeometricError> {
    if batch_size == 0 {
        return Err(HypergeometricError::EmptyBatch);
    }
    if assumed_corrupt_shards == 0 || assumed_corrupt_shards > batch_size {
        return Err(HypergeometricError::CorruptExceedsBatch);
    }
    if target_miss_prob <= 0.0 || target_miss_prob >= 1.0 || !target_miss_prob.is_finite() {
        return Err(HypergeometricError::InvalidTargetMissProb);
    }

    let mut prob = 1.0f64;
    let mut m = 0u32;
    let max_clean = batch_size - assumed_corrupt_shards;
    while m <= max_clean && prob > target_miss_prob {
        let num = (max_clean - m) as f64;
        let den = (batch_size - m) as f64;
        prob *= num / den;
        m += 1;
    }

    Ok(HypergeometricPlan {
        batch_size,
        assumed_corrupt_shards,
        required_audits: m.min(batch_size),
        achieved_miss_probability: prob,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hypergeometric_planner_computes_exact_59_samples_for_n100_k5_delta1pct() {
        let Ok(plan) = plan_hypergeometric_audits(100, 5, 0.01) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(plan.required_audits, 59);
        assert!(plan.achieved_miss_probability <= 0.01);
        assert!(hypergeometric_miss_probability(100, 5, 58) > 0.01);
    }
}