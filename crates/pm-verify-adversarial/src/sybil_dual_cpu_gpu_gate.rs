use pm_overlay_p2p::count_leading_zero_bits;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SybilGateError {
    InsufficientArgon2idWork { achieved: u32, required: u8 },
    GpuGoldenDeterminismFailed,
    ImpossibleGpuSolveLatency,
    ZeroHardwareProfile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SybilGateConfig {
    pub required_argon2id_zero_bits: u8,
    pub min_gpu_probe_us: u32,
    pub max_gpu_probe_us: u32,
}

impl SybilGateConfig {
    pub const DEFAULT: Self = Self {
        required_argon2id_zero_bits: 12,
        min_gpu_probe_us: 100,
        max_gpu_probe_us: 5_000_000,
    };
}

impl Default for SybilGateConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DualSybilAttestation {
    pub argon2id_64mib_digest: [u8; 32],
    pub gpu_golden_passed: bool,
    pub gpu_probe_elapsed_us: u32,
    pub compute_tier: u8,
    pub asn: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SybilGateVerdict {
    pub admitted: bool,
    pub achieved_pow_bits: u32,
    pub assigned_tier: u8,
}

#[must_use]
pub fn verify_dual_cpu_gpu_admission(
    att: &DualSybilAttestation,
    cfg: SybilGateConfig,
) -> Result<SybilGateVerdict, SybilGateError> {
    let achieved = count_leading_zero_bits(&att.argon2id_64mib_digest);
    if achieved < (cfg.required_argon2id_zero_bits as u32) {
        return Err(SybilGateError::InsufficientArgon2idWork {
            achieved,
            required: cfg.required_argon2id_zero_bits,
        });
    }
    if !att.gpu_golden_passed {
        return Err(SybilGateError::GpuGoldenDeterminismFailed);
    }
    if att.gpu_probe_elapsed_us < cfg.min_gpu_probe_us
        || att.gpu_probe_elapsed_us > cfg.max_gpu_probe_us
    {
        return Err(SybilGateError::ImpossibleGpuSolveLatency);
    }
    if att.compute_tier > 7 {
        return Err(SybilGateError::ZeroHardwareProfile);
    }

    Ok(SybilGateVerdict {
        admitted: true,
        achieved_pow_bits: achieved,
        assigned_tier: att.compute_tier,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dual_sybil_gate_requires_both_argon2id_and_gpu_golden_attestation() {
        let mut digest = [0xFFu8; 32];
        digest[0] = 0x00;
        digest[1] = 0x0F;

        let ok_att = DualSybilAttestation {
            argon2id_64mib_digest: digest,
            gpu_golden_passed: true,
            gpu_probe_elapsed_us: 1_500,
            compute_tier: 5,
            asn: 13335,
        };
        assert!(verify_dual_cpu_gpu_admission(&ok_att, SybilGateConfig::DEFAULT).is_ok());

        let mut no_gpu = ok_att;
        no_gpu.gpu_golden_passed = false;
        assert_eq!(
            verify_dual_cpu_gpu_admission(&no_gpu, SybilGateConfig::DEFAULT),
            Err(SybilGateError::GpuGoldenDeterminismFailed)
        );
    }
}