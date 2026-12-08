#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod ajtai_ring_commit;
pub mod latticefold_16ary;
pub mod wire_lattice_pcd;

pub const SAB_TOTAL_BYTES: usize = pm_abi::SAB_TOTAL_BYTES;
pub const SAB_CACHE_LINE_BYTES: usize = pm_abi::CACHE_LINE_BYTES;
pub const SAB_CL23_BYTE_OFFSET: usize = 2_944;
pub const SAB_CL23_I32_BASE: usize = 736;
pub const SAB_CL23_I32_WORDS: usize = 32;
pub const SAB_CL23_MAGIC: u32 = 0x504D_4C46;
pub const SAB_CL23_VERSION: u32 = 1;

pub const WIRE_HEADER_BYTES: usize = pm_abi::WIRE_HEADER_BYTES;
pub const WIRE_MAX_PAYLOAD_BYTES: usize = pm_abi::WIRE_MAX_PAYLOAD_BYTES;
pub const WIRE_MAX_FRAME_BYTES: usize = pm_abi::WIRE_MAX_PACKET_BYTES;
pub const IPV6_MIN_MTU_BYTES: usize = pm_abi::WIRE_IPV6_MIN_MTU_BYTES;
pub const WIRE_KIND_CONSENSUS_PROOF: u8 = 10;
pub const WIRE_SUBKIND_LATTICEFOLD_PCD: u8 = 0x05;

pub const RING_Q: u32 = 3_329;
pub const RING_N: usize = 256;
pub const AJTAI_ROWS: usize = 4;
pub const AJTAI_COLS: usize = 8;
pub const DECOMP_BASIS_B: u32 = 16;
pub const DECOMP_DIGITS: usize = 3;
pub const FOLD_ARITY_16: usize = 16;
pub const LEAVES_DEPTH_4: u64 = 65_536;
pub const LEAVES_DEPTH_5: u64 = 1_048_576;
pub const GAIN_VS_4ARY_D4: u64 = 256;
pub const GAIN_VS_4ARY_D5: u64 = 1_024;

const _: () = {
    assert!(SAB_TOTAL_BYTES == 5_115_904);
    assert!(SAB_CACHE_LINE_BYTES == 128);
    assert!(SAB_CL23_BYTE_OFFSET == 23 * SAB_CACHE_LINE_BYTES);
    assert!(SAB_CL23_I32_BASE * 4 == SAB_CL23_BYTE_OFFSET);
    assert!(WIRE_HEADER_BYTES == 32);
    assert!(WIRE_MAX_PAYLOAD_BYTES == 1_120);
    assert!(WIRE_MAX_FRAME_BYTES == 1_152);
    assert!(WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES);
    assert!(DECOMP_BASIS_B * DECOMP_BASIS_B * DECOMP_BASIS_B > RING_Q);
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatticePcdError {
    NonCanonicalCoeff,
    NormBoundExceeded,
    InvalidDecomposition,
    InvalidDagInterval,
    InvalidDepth,
    InvalidChildCount,
    FoldCommitmentMismatch,
    FoldProofInvalid,
    PayloadExceedsMtu,
    InvalidWireHeader,
    InvalidTelemetrySlice,
    TelemetryMagicMismatch,
    TelemetryChecksumMismatch,
    ArithmeticOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SabCl23Telemetry {
    pub fused_pipeline_stages: u32,
    pub fused_dispatch_count: u32,
    pub launch_reduction_bps: u32,
    pub megakernel_shmem_bytes: u32,
    pub megakernel_wg_size: u32,
    pub coop_tile_m: u32,
    pub coop_tile_n: u32,
    pub coop_tile_k: u32,
    pub xor_swizzle_banks: u32,
    pub ring_q: u32,
    pub ring_n: u32,
    pub ajtai_rows: u32,
    pub ajtai_cols: u32,
    pub fold_arity: u32,
    pub leaves_depth_4: u32,
    pub gain_vs_4ary_d4: u32,
    pub last_wire_frame_bytes: u32,
    pub wire_kind: u32,
    pub wire_subkind: u32,
    pub epoch_id: u32,
}

impl SabCl23Telemetry {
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

    pub fn encode_to_cl23(&self, cl23: &mut [i32]) -> Result<(), LatticePcdError> {
        if cl23.len() < SAB_CL23_I32_WORDS {
            return Err(LatticePcdError::InvalidTelemetrySlice);
        }
        cl23[0] = SAB_CL23_MAGIC as i32;
        cl23[1] = SAB_CL23_VERSION as i32;
        cl23[2] = self.fused_pipeline_stages as i32;
        cl23[3] = self.fused_dispatch_count as i32;
        cl23[4] = self.launch_reduction_bps as i32;
        cl23[5] = self.megakernel_shmem_bytes as i32;
        cl23[6] = self.megakernel_wg_size as i32;
        cl23[7] = self.coop_tile_m as i32;
        cl23[8] = self.coop_tile_n as i32;
        cl23[9] = self.coop_tile_k as i32;
        cl23[10] = self.xor_swizzle_banks as i32;
        cl23[11] = self.ring_q as i32;
        cl23[12] = self.ring_n as i32;
        cl23[13] = self.ajtai_rows as i32;
        cl23[14] = self.ajtai_cols as i32;
        cl23[15] = self.fold_arity as i32;
        cl23[16] = self.leaves_depth_4 as i32;
        cl23[17] = self.gain_vs_4ary_d4 as i32;
        cl23[18] = self.last_wire_frame_bytes as i32;
        cl23[19] = self.wire_kind as i32;
        cl23[20] = self.wire_subkind as i32;
        cl23[21] = self.epoch_id as i32;
        let checksum = Self::fnv1a_words(&cl23[0..22]);
        cl23[22] = checksum as i32;
        for slot in &mut cl23[23..SAB_CL23_I32_WORDS] {
            *slot = 0;
        }
        Ok(())
    }

    pub fn decode_from_cl23(cl23: &[i32]) -> Result<Self, LatticePcdError> {
        if cl23.len() < SAB_CL23_I32_WORDS {
            return Err(LatticePcdError::InvalidTelemetrySlice);
        }
        if (cl23[0] as u32) != SAB_CL23_MAGIC || (cl23[1] as u32) != SAB_CL23_VERSION {
            return Err(LatticePcdError::TelemetryMagicMismatch);
        }
        if (cl23[22] as u32) != Self::fnv1a_words(&cl23[0..22]) {
            return Err(LatticePcdError::TelemetryChecksumMismatch);
        }
        Ok(Self {
            fused_pipeline_stages: cl23[2] as u32,
            fused_dispatch_count: cl23[3] as u32,
            launch_reduction_bps: cl23[4] as u32,
            megakernel_shmem_bytes: cl23[5] as u32,
            megakernel_wg_size: cl23[6] as u32,
            coop_tile_m: cl23[7] as u32,
            coop_tile_n: cl23[8] as u32,
            coop_tile_k: cl23[9] as u32,
            xor_swizzle_banks: cl23[10] as u32,
            ring_q: cl23[11] as u32,
            ring_n: cl23[12] as u32,
            ajtai_rows: cl23[13] as u32,
            ajtai_cols: cl23[14] as u32,
            fold_arity: cl23[15] as u32,
            leaves_depth_4: cl23[16] as u32,
            gain_vs_4ary_d4: cl23[17] as u32,
            last_wire_frame_bytes: cl23[18] as u32,
            wire_kind: cl23[19] as u32,
            wire_subkind: cl23[20] as u32,
            epoch_id: cl23[21] as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sab_cl23_alignment_and_roundtrip() -> Result<(), LatticePcdError> {
        const {
            assert!(SAB_CL23_BYTE_OFFSET == 2_944);
            assert!(SAB_CL23_I32_BASE == 736);
            assert!(SAB_CL23_I32_WORDS == 32);
            assert!(SAB_CL23_MAGIC == 0x504D_4C46);
            assert!(WIRE_KIND_CONSENSUS_PROOF == 10);
            assert!(WIRE_SUBKIND_LATTICEFOLD_PCD == 0x05);
            assert!(WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES);
        }
        assert!(SAB_CL23_BYTE_OFFSET.is_multiple_of(SAB_CACHE_LINE_BYTES));

        let sample = SabCl23Telemetry {
            fused_pipeline_stages: 5,
            fused_dispatch_count: 1,
            launch_reduction_bps: 8_000,
            megakernel_shmem_bytes: 6_468,
            megakernel_wg_size: 128,
            coop_tile_m: 16,
            coop_tile_n: 16,
            coop_tile_k: 32,
            xor_swizzle_banks: 8,
            ring_q: RING_Q,
            ring_n: RING_N as u32,
            ajtai_rows: AJTAI_ROWS as u32,
            ajtai_cols: AJTAI_COLS as u32,
            fold_arity: FOLD_ARITY_16 as u32,
            leaves_depth_4: LEAVES_DEPTH_4 as u32,
            gain_vs_4ary_d4: GAIN_VS_4ARY_D4 as u32,
            last_wire_frame_bytes: 168,
            wire_kind: u32::from(WIRE_KIND_CONSENSUS_PROOF),
            wire_subkind: u32::from(WIRE_SUBKIND_LATTICEFOLD_PCD),
            epoch_id: 46,
        };
        let mut buf = [0i32; SAB_CL23_I32_WORDS];
        sample.encode_to_cl23(&mut buf)?;
        assert_eq!(buf[0] as u32, SAB_CL23_MAGIC);
        assert_eq!(buf[1] as u32, SAB_CL23_VERSION);
        for &w in &buf[23..SAB_CL23_I32_WORDS] {
            assert_eq!(w, 0);
        }
        let decoded = SabCl23Telemetry::decode_from_cl23(&buf)?;
        assert_eq!(sample, decoded);

        buf[22] ^= 1;
        assert_eq!(
            SabCl23Telemetry::decode_from_cl23(&buf),
            Err(LatticePcdError::TelemetryChecksumMismatch)
        );
        Ok(())
    }
}

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_lattice_pcd_bounds.rs"]
mod kani_proofs;
