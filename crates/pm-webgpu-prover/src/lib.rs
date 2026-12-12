#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod fp61_u32_limbs;
pub mod gpu_merkle_batch;
pub mod gpu_ntt_sumcheck_plan;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_gpu_prover_dispatch.rs"]
mod kani_proofs;

pub const SAB_TOTAL_BYTES: usize = 5_115_904;
pub const SAB_CACHE_LINE_BYTES: usize = 128;
pub const SAB_CL18_BYTE_OFFSET: usize = 2_304;
pub const SAB_CL18_I32_BASE: usize = 576;
pub const SAB_CL18_I32_WORDS: usize = 32;
pub const SAB_CL18_MAGIC: u32 = 0x504D_4750;
pub const SAB_CL18_VERSION: u32 = 1;

pub const GPU_WORKGROUP_SIZE_NTT: u32 = 64;
pub const GPU_WORKGROUP_SIZE_SUMCHECK: u32 = 64;
pub const GPU_WORKGROUP_SIZE_MERKLE: u32 = 64;
pub const GPU_MAX_DISPATCH_X: u32 = 65_535;
pub const GPU_MAX_STAGING_BYTES: u64 = 134_217_728;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebGpuProverError {
    NonCanonicalLimb,
    InvalidPowerOfTwo,
    UnsupportedNttSize,
    InvalidTableLength,
    DispatchLimitExceeded,
    StagingBudgetExceeded,
    BlockTooLarge,
    InvalidMerkleLeafCount,
    InvalidTelemetrySlice,
    TelemetryMagicMismatch,
    TelemetryChecksumMismatch,
    Overflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SabCl18Telemetry {
    pub ntt_size: u32,
    pub ntt_stages: u32,
    pub ntt_workgroups: u32,
    pub sumcheck_rounds: u32,
    pub sumcheck_workgroups: u32,
    pub merkle_leaves: u32,
    pub merkle_levels: u32,
    pub merkle_workgroups: u32,
    pub staging_kib: u32,
    pub limbs_per_fp61: u32,
    pub gpu_prover_pass_count: u32,
    pub zero_diff_verified: u32,
    pub last_ntt_us: u32,
    pub last_sumcheck_us: u32,
    pub last_merkle_us: u32,
    pub root_word0: u32,
    pub root_word1: u32,
    pub root_word2: u32,
    pub root_word3: u32,
    pub epoch_id: u32,
}

impl SabCl18Telemetry {
    pub fn fnv1a_words(words: &[i32]) -> u32 {
        let mut hash: u32 = 0x811C_9DC5;
        for &w in words {
            for b in w.to_le_bytes() {
                hash ^= u32::from(b);
                hash = hash.wrapping_mul(0x0100_0193);
            }
        }
        hash
    }

    pub fn encode_to_cl18(&self, cl18: &mut [i32]) -> Result<(), WebGpuProverError> {
        if cl18.len() < SAB_CL18_I32_WORDS {
            return Err(WebGpuProverError::InvalidTelemetrySlice);
        }
        cl18[0] = SAB_CL18_MAGIC as i32;
        cl18[1] = SAB_CL18_VERSION as i32;
        cl18[2] = self.ntt_size as i32;
        cl18[3] = self.ntt_stages as i32;
        cl18[4] = self.ntt_workgroups as i32;
        cl18[5] = self.sumcheck_rounds as i32;
        cl18[6] = self.sumcheck_workgroups as i32;
        cl18[7] = self.merkle_leaves as i32;
        cl18[8] = self.merkle_levels as i32;
        cl18[9] = self.merkle_workgroups as i32;
        cl18[10] = self.staging_kib as i32;
        cl18[11] = self.limbs_per_fp61 as i32;
        cl18[12] = self.gpu_prover_pass_count as i32;
        cl18[13] = self.zero_diff_verified as i32;
        cl18[14] = self.last_ntt_us as i32;
        cl18[15] = self.last_sumcheck_us as i32;
        cl18[16] = self.last_merkle_us as i32;
        cl18[17] = self.root_word0 as i32;
        cl18[18] = self.root_word1 as i32;
        cl18[19] = self.root_word2 as i32;
        cl18[20] = self.root_word3 as i32;
        cl18[21] = self.epoch_id as i32;
        let checksum = Self::fnv1a_words(&cl18[0..22]);
        cl18[22] = checksum as i32;
        for slot in &mut cl18[23..SAB_CL18_I32_WORDS] {
            *slot = 0;
        }
        Ok(())
    }

    pub fn decode_from_cl18(cl18: &[i32]) -> Result<Self, WebGpuProverError> {
        if cl18.len() < SAB_CL18_I32_WORDS {
            return Err(WebGpuProverError::InvalidTelemetrySlice);
        }
        if (cl18[0] as u32) != SAB_CL18_MAGIC || (cl18[1] as u32) != SAB_CL18_VERSION {
            return Err(WebGpuProverError::TelemetryMagicMismatch);
        }
        if (cl18[22] as u32) != Self::fnv1a_words(&cl18[0..22]) {
            return Err(WebGpuProverError::TelemetryChecksumMismatch);
        }
        Ok(Self {
            ntt_size: cl18[2] as u32,
            ntt_stages: cl18[3] as u32,
            ntt_workgroups: cl18[4] as u32,
            sumcheck_rounds: cl18[5] as u32,
            sumcheck_workgroups: cl18[6] as u32,
            merkle_leaves: cl18[7] as u32,
            merkle_levels: cl18[8] as u32,
            merkle_workgroups: cl18[9] as u32,
            staging_kib: cl18[10] as u32,
            limbs_per_fp61: cl18[11] as u32,
            gpu_prover_pass_count: cl18[12] as u32,
            zero_diff_verified: cl18[13] as u32,
            last_ntt_us: cl18[14] as u32,
            last_sumcheck_us: cl18[15] as u32,
            last_merkle_us: cl18[16] as u32,
            root_word0: cl18[17] as u32,
            root_word1: cl18[18] as u32,
            root_word2: cl18[19] as u32,
            root_word3: cl18[20] as u32,
            epoch_id: cl18[21] as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sab_cl18_alignment_and_roundtrip() -> Result<(), WebGpuProverError> {
        assert!(SAB_CL18_BYTE_OFFSET.is_multiple_of(SAB_CACHE_LINE_BYTES));
        assert_eq!(SAB_CL18_I32_BASE * 4, SAB_CL18_BYTE_OFFSET);
        assert_eq!(SAB_CL18_MAGIC, 0x504D_4750);

        let sample = SabCl18Telemetry {
            ntt_size: 16_384,
            ntt_stages: 14,
            ntt_workgroups: 128,
            sumcheck_rounds: 14,
            sumcheck_workgroups: 128,
            merkle_leaves: 16_384,
            merkle_levels: 14,
            merkle_workgroups: 128,
            staging_kib: 1_024,
            limbs_per_fp61: 2,
            gpu_prover_pass_count: 1,
            zero_diff_verified: 1,
            last_ntt_us: 145,
            last_sumcheck_us: 82,
            last_merkle_us: 41,
            root_word0: 0x97B3_00CA,
            root_word1: 0xABAC_17C9,
            root_word2: 0x1122_3344,
            root_word3: 0x5566_7788,
            epoch_id: 40,
        };
        let mut words = [0i32; SAB_CL18_I32_WORDS];
        sample.encode_to_cl18(&mut words)?;
        let decoded = SabCl18Telemetry::decode_from_cl18(&words)?;
        assert_eq!(sample, decoded);

        words[22] ^= 1;
        assert_eq!(
            SabCl18Telemetry::decode_from_cl18(&words),
            Err(WebGpuProverError::TelemetryChecksumMismatch)
        );
        Ok(())
    }
}