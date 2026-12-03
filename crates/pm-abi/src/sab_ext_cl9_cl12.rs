pub const SAB_TOTAL_BYTES: usize = 5_115_904;
pub const SAB_CONTROL_PAGE_BYTES: usize = 4_096;
pub const SAB_CACHE_LINE_BYTES: usize = 128;
pub const SAB_WORDS_PER_CL: usize = 32;

pub const SAB_CL9_BYTE_OFFSET: usize = 1_152;
pub const SAB_CL10_BYTE_OFFSET: usize = 1_280;
pub const SAB_CL11_BYTE_OFFSET: usize = 1_408;
pub const SAB_CL12_BYTE_OFFSET: usize = 1_536;
pub const SAB_CL13_FREE_BYTE_OFFSET: usize = 1_664;
pub const SAB_CL13_FREE_BYTES: usize = 2_432;

pub const SAB_CL9_WORD_BASE: usize = 288;
pub const SAB_CL10_WORD_BASE: usize = 320;
pub const SAB_CL11_WORD_BASE: usize = 352;
pub const SAB_CL12_WORD_BASE: usize = 384;
pub const SAB_CL13_WORD_BASE: usize = 416;

pub const SAB_EXT_CL9_MAGIC: i32 = 0x504D_4533;
pub const SAB_EXT_CL9_VERSION: i32 = 1;

pub const CL9_IDX_EXT_MAGIC: usize = SAB_CL9_WORD_BASE;
pub const CL9_IDX_EXT_VERSION: usize = SAB_CL9_WORD_BASE + 1;
pub const CL9_IDX_MPC_ACTIVE_SESSIONS: usize = SAB_CL9_WORD_BASE + 2;
pub const CL9_IDX_MPC_RESHARE_ROUNDS: usize = SAB_CL9_WORD_BASE + 3;
pub const CL9_IDX_MPC_MATMULS_AUTH: usize = SAB_CL9_WORD_BASE + 4;
pub const CL9_IDX_MPC_MAC_CHECKS_PASSED: usize = SAB_CL9_WORD_BASE + 5;
pub const CL9_IDX_MPC_MAC_FORGERIES: usize = SAB_CL9_WORD_BASE + 6;
pub const CL9_IDX_MPC_REPLICATION_MISMATCH: usize = SAB_CL9_WORD_BASE + 7;
pub const CL9_IDX_MPC_TX_BYTES_LO: usize = SAB_CL9_WORD_BASE + 8;
pub const CL9_IDX_MPC_TX_BYTES_HI: usize = SAB_CL9_WORD_BASE + 9;
pub const CL9_IDX_MPC_BEAVER_SAVINGS_X: usize = SAB_CL9_WORD_BASE + 10;

pub const CL10_IDX_IVC_LEAF_PROOFS: usize = SAB_CL10_WORD_BASE;
pub const CL10_IDX_IVC_TREE_FOLDS: usize = SAB_CL10_WORD_BASE + 1;
pub const CL10_IDX_IVC_VERIF_PASSED: usize = SAB_CL10_WORD_BASE + 2;
pub const CL10_IDX_IVC_VERIF_FAILED: usize = SAB_CL10_WORD_BASE + 3;
pub const CL10_IDX_IVC_HIGHEST_EPOCH_LO: usize = SAB_CL10_WORD_BASE + 4;
pub const CL10_IDX_IVC_HIGHEST_EPOCH_HI: usize = SAB_CL10_WORD_BASE + 5;
pub const CL10_IDX_IVC_LAST_PROOF_BYTES: usize = SAB_CL10_WORD_BASE + 6;
pub const CL10_IDX_IVC_LAST_TREE_DEPTH: usize = SAB_CL10_WORD_BASE + 7;

pub const CL11_IDX_MOE_BATCHES_ROUTED: usize = SAB_CL11_WORD_BASE;
pub const CL11_IDX_MOE_TOKENS_DISPATCHED: usize = SAB_CL11_WORD_BASE + 1;
pub const CL11_IDX_MOE_DROPPED_SLOTS: usize = SAB_CL11_WORD_BASE + 2;
pub const CL11_IDX_MOE_HEDGES_FIRED: usize = SAB_CL11_WORD_BASE + 3;
pub const CL11_IDX_MOE_FAILOVER_RECOVERIES: usize = SAB_CL11_WORD_BASE + 4;
pub const CL11_IDX_MOE_BYZ_SLASHES: usize = SAB_CL11_WORD_BASE + 5;
pub const CL11_IDX_MOE_LATE_DUPS_IGNORED: usize = SAB_CL11_WORD_BASE + 6;
pub const CL11_IDX_MOE_MAX_EXPERT_LOAD: usize = SAB_CL11_WORD_BASE + 7;
pub const CL11_IDX_MOE_AVG_VIVALDI_RTT_US: usize = SAB_CL11_WORD_BASE + 8;

pub const CL12_IDX_INDIRECT_QUEUE_HEAD: usize = SAB_CL12_WORD_BASE;
pub const CL12_IDX_INDIRECT_QUEUE_TAIL: usize = SAB_CL12_WORD_BASE + 1;
pub const CL12_IDX_INDIRECT_DISPATCHED: usize = SAB_CL12_WORD_BASE + 2;
pub const CL12_IDX_INDIRECT_COMPLETED: usize = SAB_CL12_WORD_BASE + 3;
pub const CL12_IDX_INDIRECT_FULL_DROPS: usize = SAB_CL12_WORD_BASE + 4;
pub const CL12_IDX_INDIRECT_ACTIVE_WG: usize = SAB_CL12_WORD_BASE + 5;
pub const CL12_IDX_POST_PASSED: usize = SAB_CL12_WORD_BASE + 6;
pub const CL12_IDX_POST_FAILED: usize = SAB_CL12_WORD_BASE + 7;
pub const CL12_IDX_POST_LAST_LATENCY_US: usize = SAB_CL12_WORD_BASE + 8;
pub const CL12_IDX_POST_SLASHED_PEERS: usize = SAB_CL12_WORD_BASE + 9;
pub const CL12_IDX_POST_CONSECUTIVE_OK: usize = SAB_CL12_WORD_BASE + 10;
pub const CL12_IDX_POST_LRC_REPAIRS: usize = SAB_CL12_WORD_BASE + 11;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SabExtCl9Cl12Error {
    ControlSliceTooShort,
    InvalidMagic,
    UnsupportedVersion,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct SabExtCl9Cl12Snapshot {
    pub mpc_words: [i32; 9],
    pub ivc_words: [i32; 8],
    pub moe_words: [i32; 9],
    pub indirect_post_words: [i32; 12],
}

impl SabExtCl9Cl12Snapshot {
    pub const fn zeroed() -> Self {
        Self {
            mpc_words: [0; 9],
            ivc_words: [0; 8],
            moe_words: [0; 9],
            indirect_post_words: [0; 12],
        }
    }

    pub fn write_to_control_words(&self, control_i32: &mut [i32]) -> Result<(), SabExtCl9Cl12Error> {
        if control_i32.len() < SAB_CL13_WORD_BASE {
            return Err(SabExtCl9Cl12Error::ControlSliceTooShort);
        }
        control_i32[CL9_IDX_EXT_MAGIC] = SAB_EXT_CL9_MAGIC;
        control_i32[CL9_IDX_EXT_VERSION] = SAB_EXT_CL9_VERSION;
        let mut i = 0usize;
        while i < 9 {
            control_i32[CL9_IDX_MPC_ACTIVE_SESSIONS + i] = self.mpc_words[i];
            i += 1;
        }
        let mut j = 0usize;
        while j < 8 {
            control_i32[CL10_IDX_IVC_LEAF_PROOFS + j] = self.ivc_words[j];
            j += 1;
        }
        let mut k = 0usize;
        while k < 9 {
            control_i32[CL11_IDX_MOE_BATCHES_ROUTED + k] = self.moe_words[k];
            k += 1;
        }
        let mut m = 0usize;
        while m < 12 {
            control_i32[CL12_IDX_INDIRECT_QUEUE_HEAD + m] = self.indirect_post_words[m];
            m += 1;
        }
        Ok(())
    }

    pub fn read_from_control_words(control_i32: &[i32]) -> Result<Self, SabExtCl9Cl12Error> {
        if control_i32.len() < SAB_CL13_WORD_BASE {
            return Err(SabExtCl9Cl12Error::ControlSliceTooShort);
        }
        if control_i32[CL9_IDX_EXT_MAGIC] != SAB_EXT_CL9_MAGIC {
            return Err(SabExtCl9Cl12Error::InvalidMagic);
        }
        if control_i32[CL9_IDX_EXT_VERSION] != SAB_EXT_CL9_VERSION {
            return Err(SabExtCl9Cl12Error::UnsupportedVersion);
        }
        let mut out = Self::zeroed();
        let mut i = 0usize;
        while i < 9 {
            out.mpc_words[i] = control_i32[CL9_IDX_MPC_ACTIVE_SESSIONS + i];
            i += 1;
        }
        let mut j = 0usize;
        while j < 8 {
            out.ivc_words[j] = control_i32[CL10_IDX_IVC_LEAF_PROOFS + j];
            j += 1;
        }
        let mut k = 0usize;
        while k < 9 {
            out.moe_words[k] = control_i32[CL11_IDX_MOE_BATCHES_ROUTED + k];
            k += 1;
        }
        let mut m = 0usize;
        while m < 12 {
            out.indirect_post_words[m] = control_i32[CL12_IDX_INDIRECT_QUEUE_HEAD + m];
            m += 1;
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sab_cl9_cl12_offsets_and_roundtrip_exact() -> Result<(), SabExtCl9Cl12Error> {
        assert_eq!(SAB_CL9_BYTE_OFFSET, 9 * SAB_CACHE_LINE_BYTES);
        assert_eq!(SAB_CL10_BYTE_OFFSET, 10 * SAB_CACHE_LINE_BYTES);
        assert_eq!(SAB_CL11_BYTE_OFFSET, 11 * SAB_CACHE_LINE_BYTES);
        assert_eq!(SAB_CL12_BYTE_OFFSET, 12 * SAB_CACHE_LINE_BYTES);
        assert_eq!(SAB_CL13_FREE_BYTE_OFFSET + SAB_CL13_FREE_BYTES, SAB_CONTROL_PAGE_BYTES);
        assert_eq!(SAB_CL9_WORD_BASE, SAB_CL9_BYTE_OFFSET / 4);
        assert_eq!(SAB_CL10_WORD_BASE, SAB_CL10_BYTE_OFFSET / 4);
        assert_eq!(SAB_CL11_WORD_BASE, SAB_CL11_BYTE_OFFSET / 4);
        assert_eq!(SAB_CL12_WORD_BASE, SAB_CL12_BYTE_OFFSET / 4);

        let mut control = [0i32; 1024];
        let snap = SabExtCl9Cl12Snapshot {
            mpc_words: [1, 2, 3, 4, 0, 0, 1024, 0, 256],
            ivc_words: [4, 3, 2, 0, 3, 0, 25_624, 2],
            moe_words: [10, 640, 0, 12, 2, 1, 5, 2, 14_500],
            indirect_post_words: [8, 16, 16, 8, 0, 8, 5, 0, 4_200, 0, 5, 0],
        };
        snap.write_to_control_words(&mut control)?;
        let decoded = SabExtCl9Cl12Snapshot::read_from_control_words(&control)?;
        assert_eq!(decoded, snap);
        Ok(())
    }
}