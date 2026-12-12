#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod mla_q2_compressor;
pub mod ring_torus_2d_overlap;
pub mod sub1bit_e8p_codec;

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_mla_and_e8p_bounds.rs"]
mod kani_proofs;

pub const SAB_TOTAL_BYTES: usize = 5_115_904;
pub const SAB_CACHE_LINE_BYTES: usize = 128;
pub const SAB_CL17_BYTE_OFFSET: usize = 2_176;
pub const SAB_CL17_I32_BASE: usize = 544;
pub const SAB_CL17_I32_WORDS: usize = 32;
pub const SAB_CL17_MAGIC: u32 = 0x504D_4D4C;
pub const SAB_CL17_VERSION: u32 = 1;

pub const WIRE_HEADER_BYTES: usize = 32;
pub const WIRE_MAX_PAYLOAD_BYTES: usize = 1_120;
pub const WIRE_MAX_FRAME_BYTES: usize = 1_152;
pub const IPV6_MIN_MTU_BYTES: usize = 1_280;
pub const WIRE_KIND_EXTENSION: u8 = 14;
pub const WIRE_SUBKIND_MLA_Q2_TORUS: u8 = 0x07;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MlaLatentError {
    InvalidDimension,
    InvalidStepScale,
    BufferTooSmall,
    InvalidTelemetrySlice,
    TelemetryChecksumMismatch,
    TelemetryMagicMismatch,
    PayloadExceedsMtu,
    ZeroBandwidth,
    InvalidRingTopology,
    InvalidWireHeader,
    Overflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SabCl17Telemetry {
    pub active_context_k_tokens: u32,
    pub mla_latent_dim: u32,
    pub mla_rope_dim: u32,
    pub compressed_bytes_per_token_layer: u32,
    pub compression_ratio_num: u32,
    pub compression_ratio_den: u32,
    pub e8p_bits_per_weight_x100: u32,
    pub e8p_ratio_vs_fp16: u32,
    pub moe_total_params_b: u32,
    pub moe_active_params_b: u32,
    pub moe_required_512mib_tabs: u32,
    pub block_tokens: u32,
    pub block_bytes: u32,
    pub t_comm_us: u32,
    pub t_comp_us: u32,
    pub overlap_headroom_x100: u32,
    pub overlap_hidden_flag: u32,
    pub torus_rows: u32,
    pub torus_cols: u32,
    pub packets_in_flight: u32,
}

impl SabCl17Telemetry {
    pub fn fnv1a_words(words: &[i32]) -> u32 {
        let mut hash: u32 = 0x811C_9DC5;
        for &w in words {
            let bytes = w.to_le_bytes();
            for b in bytes {
                hash ^= u32::from(b);
                hash = hash.wrapping_mul(0x0100_0193);
            }
        }
        hash
    }

    pub fn encode_to_cl17(&self, cl17: &mut [i32]) -> Result<(), MlaLatentError> {
        if cl17.len() < SAB_CL17_I32_WORDS {
            return Err(MlaLatentError::InvalidTelemetrySlice);
        }
        cl17[0] = SAB_CL17_MAGIC as i32;
        cl17[1] = SAB_CL17_VERSION as i32;
        cl17[2] = self.active_context_k_tokens as i32;
        cl17[3] = self.mla_latent_dim as i32;
        cl17[4] = self.mla_rope_dim as i32;
        cl17[5] = self.compressed_bytes_per_token_layer as i32;
        cl17[6] = self.compression_ratio_num as i32;
        cl17[7] = self.compression_ratio_den as i32;
        cl17[8] = self.e8p_bits_per_weight_x100 as i32;
        cl17[9] = self.e8p_ratio_vs_fp16 as i32;
        cl17[10] = self.moe_total_params_b as i32;
        cl17[11] = self.moe_active_params_b as i32;
        cl17[12] = self.moe_required_512mib_tabs as i32;
        cl17[13] = self.block_tokens as i32;
        cl17[14] = self.block_bytes as i32;
        cl17[15] = self.t_comm_us as i32;
        cl17[16] = self.t_comp_us as i32;
        cl17[17] = self.overlap_headroom_x100 as i32;
        cl17[18] = self.overlap_hidden_flag as i32;
        cl17[19] = self.torus_rows as i32;
        cl17[20] = self.torus_cols as i32;
        cl17[21] = self.packets_in_flight as i32;
        let checksum = Self::fnv1a_words(&cl17[0..22]);
        cl17[22] = checksum as i32;
        for slot in &mut cl17[23..SAB_CL17_I32_WORDS] {
            *slot = 0;
        }
        Ok(())
    }

    pub fn decode_from_cl17(cl17: &[i32]) -> Result<Self, MlaLatentError> {
        if cl17.len() < SAB_CL17_I32_WORDS {
            return Err(MlaLatentError::InvalidTelemetrySlice);
        }
        if (cl17[0] as u32) != SAB_CL17_MAGIC || (cl17[1] as u32) != SAB_CL17_VERSION {
            return Err(MlaLatentError::TelemetryMagicMismatch);
        }
        let computed = Self::fnv1a_words(&cl17[0..22]);
        if (cl17[22] as u32) != computed {
            return Err(MlaLatentError::TelemetryChecksumMismatch);
        }
        Ok(Self {
            active_context_k_tokens: cl17[2] as u32,
            mla_latent_dim: cl17[3] as u32,
            mla_rope_dim: cl17[4] as u32,
            compressed_bytes_per_token_layer: cl17[5] as u32,
            compression_ratio_num: cl17[6] as u32,
            compression_ratio_den: cl17[7] as u32,
            e8p_bits_per_weight_x100: cl17[8] as u32,
            e8p_ratio_vs_fp16: cl17[9] as u32,
            moe_total_params_b: cl17[10] as u32,
            moe_active_params_b: cl17[11] as u32,
            moe_required_512mib_tabs: cl17[12] as u32,
            block_tokens: cl17[13] as u32,
            block_bytes: cl17[14] as u32,
            t_comm_us: cl17[15] as u32,
            t_comp_us: cl17[16] as u32,
            overlap_headroom_x100: cl17[17] as u32,
            overlap_hidden_flag: cl17[18] as u32,
            torus_rows: cl17[19] as u32,
            torus_cols: cl17[20] as u32,
            packets_in_flight: cl17[21] as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sab_cl17_alignment_and_roundtrip() -> Result<(), MlaLatentError> {
        assert!(SAB_CL17_BYTE_OFFSET.is_multiple_of(SAB_CACHE_LINE_BYTES));
        assert_eq!(SAB_CL17_I32_BASE * 4, SAB_CL17_BYTE_OFFSET);
        assert_eq!(WIRE_HEADER_BYTES + WIRE_MAX_PAYLOAD_BYTES, WIRE_MAX_FRAME_BYTES);
        const { assert!(WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES); }

        let sample = SabCl17Telemetry {
            active_context_k_tokens: 1_024,
            mla_latent_dim: 512,
            mla_rope_dim: 64,
            compressed_bytes_per_token_layer: 144,
            compression_ratio_num: 256,
            compression_ratio_den: 9,
            e8p_bits_per_weight_x100: 100,
            e8p_ratio_vs_fp16: 16,
            moe_total_params_b: 1_200,
            moe_active_params_b: 48,
            moe_required_512mib_tabs: 280,
            block_tokens: 4_096,
            block_bytes: 589_824,
            t_comm_us: 119_372,
            t_comp_us: 1_099_511,
            overlap_headroom_x100: 921,
            overlap_hidden_flag: 1,
            torus_rows: 16,
            torus_cols: 18,
            packets_in_flight: 586,
        };
        let mut buf = [0i32; SAB_CL17_I32_WORDS];
        sample.encode_to_cl17(&mut buf)?;
        let decoded = SabCl17Telemetry::decode_from_cl17(&buf)?;
        assert_eq!(sample, decoded);

        buf[22] ^= 1;
        assert_eq!(
            SabCl17Telemetry::decode_from_cl17(&buf),
            Err(MlaLatentError::TelemetryChecksumMismatch)
        );
        Ok(())
    }
}