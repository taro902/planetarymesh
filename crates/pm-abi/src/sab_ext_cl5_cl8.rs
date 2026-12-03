pub const SAB_TOTAL_BYTES_LOCKED: usize = 5_115_904;
pub const SAB_EXT_MAGIC: u32 = 0x504D_4532;

pub const SAB_CL5_OFFSET: usize = 640;
pub const SAB_CL6_OFFSET: usize = 768;
pub const SAB_CL7_OFFSET: usize = 896;
pub const SAB_CL8_OFFSET: usize = 1024;
pub const SAB_EXT_END_OFFSET: usize = 1152;
pub const SAB_CONTROL_PAGE_BYTES: usize = 4096;

pub const FEAT_ZK_EXT2: u32 = 1 << 0;
pub const FEAT_WGSL_JIT: u32 = 1 << 1;
pub const FEAT_DAG_BFT: u32 = 1 << 2;
pub const FEAT_SPEC_DECODE: u32 = 1 << 3;
pub const FEAT_LRC_8_4_2: u32 = 1 << 4;
pub const FEAT_OLIA_0RTT: u32 = 1 << 5;
pub const FEAT_ALL_EXT_CL5_CL8: u32 =
    FEAT_ZK_EXT2 | FEAT_WGSL_JIT | FEAT_DAG_BFT | FEAT_SPEC_DECODE | FEAT_LRC_8_4_2 | FEAT_OLIA_0RTT;

pub const WIRE_KIND_ZK_SUMCHECK: u8 = 10;
pub const WIRE_KIND_DAG_BFT_VERTEX: u8 = 11;
pub const WIRE_KIND_FROST_SIGN_ROUND: u8 = 12;
pub const WIRE_KIND_MICRO_IR_KERNEL: u8 = 13;
pub const WIRE_KIND_SPEC_DECODE_DRAFT: u8 = 14;
pub const WIRE_KIND_MIGRATION_0RTT: u8 = 15;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(C, align(128))]
pub struct SabExtCl5Zk {
    pub ext_magic: u32,
    pub feature_mask: u32,
    pub zk_proof_epoch: u32,
    pub zk_last_verdict: u32,
    pub zk_proof_bytes: u32,
    pub zk_logup_queries: u32,
    pub reserved: [u8; 104],
}

impl Default for SabExtCl5Zk {
    fn default() -> Self {
        Self {
            ext_magic: SAB_EXT_MAGIC,
            feature_mask: FEAT_ALL_EXT_CL5_CL8,
            zk_proof_epoch: 0,
            zk_last_verdict: 0,
            zk_proof_bytes: 0,
            zk_logup_queries: 0,
            reserved: [0u8; 104],
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(C, align(128))]
pub struct SabExtCl6Jit {
    pub jit_cache_key_lo: u32,
    pub jit_cache_key_hi: u32,
    pub jit_compile_us: u32,
    pub jit_cache_hits: u32,
    pub jit_cache_misses: u32,
    pub jit_active_tile_k: u32,
    pub reserved: [u8; 104],
}

impl Default for SabExtCl6Jit {
    fn default() -> Self {
        Self {
            jit_cache_key_lo: 0,
            jit_cache_key_hi: 0,
            jit_compile_us: 0,
            jit_cache_hits: 0,
            jit_cache_misses: 0,
            jit_active_tile_k: 16,
            reserved: [0u8; 104],
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(C, align(128))]
pub struct SabExtCl7Dag {
    pub dag_epoch: u32,
    pub dag_committed_wave: u32,
    pub dag_committed_vertices: u32,
    pub frost_quorum_signers: u32,
    pub dag_equivocations_slashed: u32,
    pub reserved: [u8; 108],
}

impl Default for SabExtCl7Dag {
    fn default() -> Self {
        Self {
            dag_epoch: 0,
            dag_committed_wave: 0,
            dag_committed_vertices: 0,
            frost_quorum_signers: 0,
            dag_equivocations_slashed: 0,
            reserved: [0u8; 108],
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(C, align(128))]
pub struct SabExtCl8Transport {
    pub spec_accept_rate_q824: u32,
    pub spec_tokens_committed: u32,
    pub olia_active_path: u32,
    pub olia_cwnd_bytes: u32,
    pub remat_slabs_used: u32,
    pub lrc_repairs_local: u32,
    pub reserved: [u8; 104],
}

impl Default for SabExtCl8Transport {
    fn default() -> Self {
        Self {
            spec_accept_rate_q824: 0,
            spec_tokens_committed: 0,
            olia_active_path: 0,
            olia_cwnd_bytes: 0,
            remat_slabs_used: 0,
            lrc_repairs_local: 0,
            reserved: [0u8; 104],
        }
    }
}

pub fn init_sab_ext_region(sab: &mut [u8], feature_mask: u32) -> bool {
    if sab.len() < SAB_TOTAL_BYTES_LOCKED {
        return false;
    }
    for byte in sab[SAB_CL5_OFFSET..SAB_EXT_END_OFFSET].iter_mut() {
        *byte = 0;
    }
    sab[SAB_CL5_OFFSET..SAB_CL5_OFFSET + 4].copy_from_slice(&SAB_EXT_MAGIC.to_le_bytes());
    sab[SAB_CL5_OFFSET + 4..SAB_CL5_OFFSET + 8].copy_from_slice(&feature_mask.to_le_bytes());
    sab[SAB_CL6_OFFSET + 20..SAB_CL6_OFFSET + 24].copy_from_slice(&16u32.to_le_bytes());
    true
}

pub fn validate_sab_ext_region(sab: &[u8]) -> bool {
    if sab.len() < SAB_TOTAL_BYTES_LOCKED {
        return false;
    }
    let magic = u32::from_le_bytes([
        sab[SAB_CL5_OFFSET],
        sab[SAB_CL5_OFFSET + 1],
        sab[SAB_CL5_OFFSET + 2],
        sab[SAB_CL5_OFFSET + 3],
    ]);
    magic == SAB_EXT_MAGIC
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{align_of, size_of};

    #[test]
    fn sab_ext_cl5_cl8_layout_and_alignment_exact() {
        assert_eq!(size_of::<SabExtCl5Zk>(), 128);
        assert_eq!(align_of::<SabExtCl5Zk>(), 128);
        assert_eq!(size_of::<SabExtCl6Jit>(), 128);
        assert_eq!(align_of::<SabExtCl6Jit>(), 128);
        assert_eq!(size_of::<SabExtCl7Dag>(), 128);
        assert_eq!(align_of::<SabExtCl7Dag>(), 128);
        assert_eq!(size_of::<SabExtCl8Transport>(), 128);
        assert_eq!(align_of::<SabExtCl8Transport>(), 128);
        assert_eq!(SAB_CL5_OFFSET, 640);
        assert_eq!(SAB_CL6_OFFSET, 768);
        assert_eq!(SAB_CL7_OFFSET, 896);
        assert_eq!(SAB_CL8_OFFSET, 1024);
        assert_eq!(SAB_EXT_END_OFFSET, 1152);
        const { assert!(SAB_EXT_END_OFFSET <= SAB_CONTROL_PAGE_BYTES); }
    }
}