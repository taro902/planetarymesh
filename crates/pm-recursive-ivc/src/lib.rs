#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod codec_wire;
pub mod epoch_ivc;
pub mod field_ntt;
pub mod fri_whir;
pub mod transcript_merkle;

pub const P61: u64 = (1u64 << 61) - 1;
pub const NU_VARS: usize = 8;
pub const WITNESS_LEN: usize = 1 << NU_VARS;
pub const FRI_INV_RATE: usize = 8;
pub const RS_DOMAIN_0: usize = WITNESS_LEN * FRI_INV_RATE;
pub const RS_DOMAIN_1: usize = RS_DOMAIN_0 / 4;
pub const RS_DOMAIN_2: usize = RS_DOMAIN_1 / 4;
pub const RS_DOMAIN_3: usize = RS_DOMAIN_2 / 4;
pub const COSETS_LAYER_0: usize = RS_DOMAIN_0 / 4;
pub const COSETS_LAYER_1: usize = RS_DOMAIN_1 / 4;
pub const COSETS_LAYER_2: usize = RS_DOMAIN_2 / 4;
pub const MERKLE_CAP_LEN: usize = 32;
pub const AUTH_LEN_LAYER_0: usize = 4;
pub const AUTH_LEN_LAYER_1: usize = 2;
pub const FINAL_POLY_LEN: usize = 4;
pub const FRI_ROUNDS: usize = 3;
pub const FRI_NUM_QUERIES: usize = 56;
pub const FRI_POW_GRIND_BITS: u32 = 16;
pub const MAX_TREE_DEPTH: u16 = 63;

pub const IVC_MAGIC: u32 = 0x504D_4956;
pub const IVC_VERSION: u16 = 1;
pub const IVC_PROOF_SERIALIZED_BYTES: usize = 25_624;
pub const MAX_IVC_PROOF_BYTES: usize = 32_768;

pub const WIRE_KIND_ZK_SUMCHECK: u8 = 10;
pub const WIRE_SUBKIND_RECURSIVE_IVC: u8 = 0x02;
pub const MAX_WIRE_PAYLOAD_BYTES: usize = 1120;
pub const IVC_WIRE_SUBHEADER_BYTES: usize = 24;
pub const IVC_WIRE_MAX_CHUNK_DATA: usize = MAX_WIRE_PAYLOAD_BYTES - IVC_WIRE_SUBHEADER_BYTES;
pub const IVC_PROOF_WIRE_CHUNKS: usize = 24;

pub const SAB_CL10_OFFSET_BYTES: usize = 1280;
pub const SAB_CL10_I32_BASE: usize = 320;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum IvcError {
    NonCanonicalFieldElement,
    InvalidMagic,
    UnsupportedVersion,
    InvalidEpochInterval,
    TreeDepthExceeded,
    GenesisRootMismatch,
    EpochDiscontinuity,
    StateChainMismatch,
    InvalidLeafBinding,
    InvalidFoldBinding,
    InvalidWitnessLength,
    SumCheckVerificationFailed,
    BaseFoldEvalMismatch,
    RunningClaimMismatch,
    PowGrindingFailed,
    PowSearchExhausted,
    MerkleCapVerificationFailed,
    FriCosetConsistencyFailed,
    FriFinalPolyMismatch,
    MalformedProofLength,
    InvalidQueryCount,
    InvalidCapLength,
    InvalidWireSubKind,
    WirePayloadTooShort,
    WirePayloadTooLarge,
    WireChunkOutOfRange,
    WireDuplicateChunk,
    WireIncompleteProof,
    WireSessionMismatch,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct RecursiveIvcTelemetry {
    pub leaf_proofs_generated: u32,
    pub tree_folds_completed: u32,
    pub stateless_verifications_passed: u32,
    pub stateless_verifications_failed: u32,
    pub highest_verified_epoch_lo: u32,
    pub highest_verified_epoch_hi: u32,
    pub last_proof_bytes: u32,
    pub last_tree_depth: u32,
}

impl RecursiveIvcTelemetry {
    pub const fn new() -> Self {
        Self {
            leaf_proofs_generated: 0,
            tree_folds_completed: 0,
            stateless_verifications_passed: 0,
            stateless_verifications_failed: 0,
            highest_verified_epoch_lo: 0,
            highest_verified_epoch_hi: 0,
            last_proof_bytes: 0,
            last_tree_depth: 0,
        }
    }

    pub fn record_verified_epoch(&mut self, end_epoch: u64, tree_depth: u16, proof_bytes: usize) {
        self.stateless_verifications_passed =
            self.stateless_verifications_passed.saturating_add(1);
        let cur = (u64::from(self.highest_verified_epoch_hi) << 32)
            | u64::from(self.highest_verified_epoch_lo);
        if end_epoch >= cur {
            self.highest_verified_epoch_lo = end_epoch as u32;
            self.highest_verified_epoch_hi = (end_epoch >> 32) as u32;
        }
        self.last_proof_bytes = proof_bytes as u32;
        self.last_tree_depth = u32::from(tree_depth);
    }

    pub const fn to_sab_cl10_words(&self) -> [i32; 8] {
        [
            self.leaf_proofs_generated as i32,
            self.tree_folds_completed as i32,
            self.stateless_verifications_passed as i32,
            self.stateless_verifications_failed as i32,
            self.highest_verified_epoch_lo as i32,
            self.highest_verified_epoch_hi as i32,
            self.last_proof_bytes as i32,
            self.last_tree_depth as i32,
        ]
    }
}