use alloc::vec;
use alloc::vec::Vec;

use crate::ccs_instance::DagInterval;
use crate::hypernova_fold::{Deg4SumcheckRound, HyperNova4AryFoldProof};
use crate::whir_rate_shrink::WhirRateShrinkProof;
use crate::{
    DEG_CCS, Fp61Ext2, K_ARY, MAX_PROOF_BYTES_N256, MAX_PROOF_BYTES_N1024, NU_COMPAT, NU_PCD,
    PcdError, SAB_CL14_MAGIC, SAB_CL14_VERSION, SAB_CL14_WORD_COUNT, SAB_CL14_WORD_OFFSET,
};

pub const WIRE_HEADER_LEN: usize = 32;
pub const MAX_WIRE_PAYLOAD: usize = 1120;
pub const MAX_WIRE_FRAME: usize = WIRE_HEADER_LEN + MAX_WIRE_PAYLOAD;
pub const IPV6_MIN_MTU: usize = 1280;

pub const WIRE_KIND_ZK_PCD: u8 = 10;
pub const WIRE_SUBKIND_WHIR_PCD: u8 = 0x04;
pub const MSG_PCD_PROOF_CHUNK: u8 = 0x01;

pub const PCD_WIRE_SUBHEADER_LEN: usize = 16;
pub const PCD_CHUNK_MAX_DATA: usize = MAX_WIRE_PAYLOAD - PCD_WIRE_SUBHEADER_LEN;
pub const MAX_PCD_CHUNKS: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HyperNovaWhirPcdProof {
    pub epoch: u64,
    pub fold_proof: HyperNova4AryFoldProof,
    pub whir_proof: WhirRateShrinkProof,
}

impl HyperNovaWhirPcdProof {
    pub fn to_bytes(&self) -> Result<Vec<u8>, PcdError> {
        let whir_bytes = self.whir_proof.to_bytes()?;
        let mut out = Vec::with_capacity(
            16 + self.fold_proof.rounds.len() * Deg4SumcheckRound::WIRE_LEN
                + K_ARY * 3 * 16
                + whir_bytes.len(),
        );
        out.extend_from_slice(&[b'P', b'C', b'D', self.fold_proof.nu as u8]);
        out.extend_from_slice(&self.epoch.to_be_bytes());
        out.extend_from_slice(&(self.fold_proof.rounds.len() as u16).to_be_bytes());
        out.extend_from_slice(&(whir_bytes.len() as u16).to_be_bytes());

        let mut r = 0usize;
        while r < self.fold_proof.rounds.len() {
            out.extend_from_slice(&self.fold_proof.rounds[r].to_bytes());
            r += 1;
        }
        let mut k = 0usize;
        while k < K_ARY {
            let mut m = 0usize;
            while m < 3 {
                out.extend_from_slice(&self.fold_proof.theta_claims[k][m].to_le_bytes());
                m += 1;
            }
            k += 1;
        }
        out.extend_from_slice(&whir_bytes);
        let budget = if self.fold_proof.nu == NU_PCD {
            MAX_PROOF_BYTES_N1024
        } else if self.fold_proof.nu == NU_COMPAT {
            MAX_PROOF_BYTES_N256
        } else {
            return Err(PcdError::InvalidNuParameter);
        };
        if out.len() > budget {
            return Err(PcdError::ProofSizeBudgetExceeded);
        }
        Ok(out)
    }

    pub fn from_bytes(inp: &[u8]) -> Result<Self, PcdError> {
        if inp.len() < 16 || inp[0] != b'P' || inp[1] != b'C' || inp[2] != b'D' {
            return Err(PcdError::InvalidProofEncoding);
        }
        let nu = inp[3] as usize;
        if nu != NU_PCD && nu != NU_COMPAT {
            return Err(PcdError::InvalidNuParameter);
        }
        let epoch = u64::from_be_bytes([
            inp[4], inp[5], inp[6], inp[7], inp[8], inp[9], inp[10], inp[11],
        ]);
        let num_rounds = u16::from_be_bytes([inp[12], inp[13]]) as usize;
        let whir_len = u16::from_be_bytes([inp[14], inp[15]]) as usize;
        if num_rounds != nu {
            return Err(PcdError::InvalidProofEncoding);
        }
        let mut cursor = 16usize;
        if cursor + num_rounds * Deg4SumcheckRound::WIRE_LEN + K_ARY * 3 * 16 + whir_len
            != inp.len()
        {
            return Err(PcdError::InvalidProofEncoding);
        }
        let mut rounds = Vec::with_capacity(num_rounds);
        let mut r = 0usize;
        while r < num_rounds {
            let rd = Deg4SumcheckRound::from_bytes(
                &inp[cursor..cursor + Deg4SumcheckRound::WIRE_LEN],
            )?;
            cursor += Deg4SumcheckRound::WIRE_LEN;
            rounds.push(rd);
            r += 1;
        }
        let mut theta_claims = [[Fp61Ext2::ZERO; 3]; K_ARY];
        let mut k = 0usize;
        while k < K_ARY {
            let mut m = 0usize;
            while m < 3 {
                let mut b = [0u8; 16];
                let mut j = 0usize;
                while j < 16 {
                    b[j] = inp[cursor + j];
                    j += 1;
                }
                cursor += 16;
                theta_claims[k][m] = Fp61Ext2::from_le_bytes(&b)?;
                m += 1;
            }
            k += 1;
        }
        let whir_proof = WhirRateShrinkProof::from_bytes(&inp[cursor..cursor + whir_len])?;
        Ok(Self {
            epoch,
            fold_proof: HyperNova4AryFoldProof {
                nu,
                rounds,
                theta_claims,
            },
            whir_proof,
        })
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PcdWireChunkHeader {
    pub session_id: u64,
    pub chunk_idx: u8,
    pub total_chunks: u8,
    pub data_len: u16,
    pub total_proof_len: u16,
}

#[inline]
pub const fn pcd_chunk_count_for_len(total_len: usize) -> Result<usize, PcdError> {
    if total_len == 0 || total_len > MAX_PROOF_BYTES_N1024 {
        return Err(PcdError::InvalidWireFrame);
    }
    let count = total_len.div_ceil(PCD_CHUNK_MAX_DATA);
    if count == 0 || count > MAX_PCD_CHUNKS {
        return Err(PcdError::InvalidWireFrame);
    }
    Ok(count)
}

pub fn encode_pcd_proof_chunk(
    session_id: u64,
    proof_bytes: &[u8],
    chunk_idx: u8,
    out: &mut [u8],
) -> Result<usize, PcdError> {
    let total_chunks = pcd_chunk_count_for_len(proof_bytes.len())?;
    if (chunk_idx as usize) >= total_chunks {
        return Err(PcdError::InvalidWireFrame);
    }
    let offset = (chunk_idx as usize) * PCD_CHUNK_MAX_DATA;
    let rem = proof_bytes.len() - offset;
    let data_len = if rem > PCD_CHUNK_MAX_DATA {
        PCD_CHUNK_MAX_DATA
    } else {
        rem
    };
    let wire_len = PCD_WIRE_SUBHEADER_LEN + data_len;
    if wire_len > MAX_WIRE_PAYLOAD || out.len() < wire_len {
        return Err(PcdError::InvalidWireFrame);
    }
    out[0] = WIRE_SUBKIND_WHIR_PCD;
    out[1] = MSG_PCD_PROOF_CHUNK;
    out[2] = chunk_idx;
    out[3] = total_chunks as u8;
    let dl = (data_len as u16).to_be_bytes();
    out[4] = dl[0];
    out[5] = dl[1];
    let tl = (proof_bytes.len() as u16).to_be_bytes();
    out[6] = tl[0];
    out[7] = tl[1];
    let sid = session_id.to_be_bytes();
    let mut i = 0usize;
    while i < 8 {
        out[8 + i] = sid[i];
        i += 1;
    }
    let mut j = 0usize;
    while j < data_len {
        out[PCD_WIRE_SUBHEADER_LEN + j] = proof_bytes[offset + j];
        j += 1;
    }
    Ok(wire_len)
}

pub fn decode_pcd_proof_chunk(inp: &[u8]) -> Result<(PcdWireChunkHeader, &[u8]), PcdError> {
    if inp.len() < PCD_WIRE_SUBHEADER_LEN || inp.len() > MAX_WIRE_PAYLOAD {
        return Err(PcdError::InvalidWireFrame);
    }
    if inp[0] != WIRE_SUBKIND_WHIR_PCD || inp[1] != MSG_PCD_PROOF_CHUNK {
        return Err(PcdError::InvalidWireFrame);
    }
    let chunk_idx = inp[2];
    let total_chunks = inp[3];
    let data_len = u16::from_be_bytes([inp[4], inp[5]]);
    let total_proof_len = u16::from_be_bytes([inp[6], inp[7]]);
    let expected_chunks = pcd_chunk_count_for_len(total_proof_len as usize)?;
    if (total_chunks as usize) != expected_chunks || (chunk_idx as usize) >= expected_chunks {
        return Err(PcdError::InvalidWireFrame);
    }
    let offset = (chunk_idx as usize) * PCD_CHUNK_MAX_DATA;
    let rem = (total_proof_len as usize) - offset;
    let expected_data_len = if rem > PCD_CHUNK_MAX_DATA {
        PCD_CHUNK_MAX_DATA
    } else {
        rem
    };
    if (data_len as usize) != expected_data_len
        || inp.len() != PCD_WIRE_SUBHEADER_LEN + expected_data_len
    {
        return Err(PcdError::InvalidWireFrame);
    }
    let session_id = u64::from_be_bytes([
        inp[8], inp[9], inp[10], inp[11], inp[12], inp[13], inp[14], inp[15],
    ]);
    Ok((
        PcdWireChunkHeader {
            session_id,
            chunk_idx,
            total_chunks,
            data_len,
            total_proof_len,
        },
        &inp[PCD_WIRE_SUBHEADER_LEN..],
    ))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PcdProofReassembler {
    pub session_id: u64,
    total_chunks: u8,
    total_proof_len: usize,
    received_mask: u32,
    received_count: u8,
    buffer: Vec<u8>,
}

impl PcdProofReassembler {
    pub fn new(session_id: u64, total_proof_len: usize) -> Result<Self, PcdError> {
        let total_chunks = pcd_chunk_count_for_len(total_proof_len)?;
        Ok(Self {
            session_id,
            total_chunks: total_chunks as u8,
            total_proof_len,
            received_mask: 0,
            received_count: 0,
            buffer: vec![0u8; total_proof_len],
        })
    }

    pub fn push_chunk(&mut self, frame: &[u8]) -> Result<u8, PcdError> {
        let (hdr, data) = decode_pcd_proof_chunk(frame)?;
        if hdr.session_id != self.session_id
            || hdr.total_chunks != self.total_chunks
            || (hdr.total_proof_len as usize) != self.total_proof_len
        {
            return Err(PcdError::InvalidWireFrame);
        }
        let bit = 1u32 << hdr.chunk_idx;
        let offset = (hdr.chunk_idx as usize) * PCD_CHUNK_MAX_DATA;
        if (self.received_mask & bit) != 0 {
            let mut i = 0usize;
            while i < data.len() {
                if self.buffer[offset + i] != data[i] {
                    return Err(PcdError::DuplicateConflictingChunk);
                }
                i += 1;
            }
            return Ok(self.received_count);
        }
        let mut i = 0usize;
        while i < data.len() {
            self.buffer[offset + i] = data[i];
            i += 1;
        }
        self.received_mask |= bit;
        self.received_count += 1;
        Ok(self.received_count)
    }

    #[inline]
    pub const fn is_complete(&self) -> bool {
        let full_mask = if self.total_chunks == 32 {
            u32::MAX
        } else {
            (1u32 << self.total_chunks) - 1
        };
        self.received_mask == full_mask && self.received_count == self.total_chunks
    }

    pub fn assembled_bytes(&self) -> Result<&[u8], PcdError> {
        if !self.is_complete() {
            return Err(PcdError::IncompleteProofStream);
        }
        Ok(&self.buffer)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SabCl14PcdTelemetry {
    pub magic: u32,
    pub version: u32,
    pub nu: u32,
    pub k_ary: u32,
    pub deg_ccs: u32,
    pub pow_bits: u32,
    pub dag_depth: u32,
    pub covered_leaves_lo: u32,
    pub proof_bytes: u32,
    pub dedup_merkle_hashes: u32,
    pub whir_rounds: u32,
    pub folds_verified: u32,
    pub tamper_rejects: u32,
    pub chunks_rx: u32,
}

impl SabCl14PcdTelemetry {
    pub fn write_to_sab_cl14(&self, sab_words: &mut [i32]) -> Result<(), PcdError> {
        let end = SAB_CL14_WORD_OFFSET + SAB_CL14_WORD_COUNT;
        if sab_words.len() < end {
            return Err(PcdError::InvalidTelemetryBuffer);
        }
        let base = SAB_CL14_WORD_OFFSET;
        sab_words[base] = self.magic as i32;
        sab_words[base + 1] = self.version as i32;
        sab_words[base + 2] = self.nu as i32;
        sab_words[base + 3] = self.k_ary as i32;
        sab_words[base + 4] = self.deg_ccs as i32;
        sab_words[base + 5] = self.pow_bits as i32;
        sab_words[base + 6] = self.dag_depth as i32;
        sab_words[base + 7] = self.covered_leaves_lo as i32;
        sab_words[base + 8] = self.proof_bytes as i32;
        sab_words[base + 9] = self.dedup_merkle_hashes as i32;
        sab_words[base + 10] = self.whir_rounds as i32;
        sab_words[base + 11] = self.folds_verified as i32;
        sab_words[base + 12] = self.tamper_rejects as i32;
        sab_words[base + 13] = self.chunks_rx as i32;
        let mut i = 14usize;
        while i < SAB_CL14_WORD_COUNT {
            sab_words[base + i] = 0;
            i += 1;
        }
        Ok(())
    }

    pub fn read_from_sab_cl14(sab_words: &[i32]) -> Result<Self, PcdError> {
        let end = SAB_CL14_WORD_OFFSET + SAB_CL14_WORD_COUNT;
        if sab_words.len() < end {
            return Err(PcdError::InvalidTelemetryBuffer);
        }
        let base = SAB_CL14_WORD_OFFSET;
        let magic = sab_words[base] as u32;
        let version = sab_words[base + 1] as u32;
        if magic != SAB_CL14_MAGIC || version != SAB_CL14_VERSION {
            return Err(PcdError::InvalidTelemetryHeader);
        }
        Ok(Self {
            magic,
            version,
            nu: sab_words[base + 2] as u32,
            k_ary: sab_words[base + 3] as u32,
            deg_ccs: sab_words[base + 4] as u32,
            pow_bits: sab_words[base + 5] as u32,
            dag_depth: sab_words[base + 6] as u32,
            covered_leaves_lo: sab_words[base + 7] as u32,
            proof_bytes: sab_words[base + 8] as u32,
            dedup_merkle_hashes: sab_words[base + 9] as u32,
            whir_rounds: sab_words[base + 10] as u32,
            folds_verified: sab_words[base + 11] as u32,
            tamper_rejects: sab_words[base + 12] as u32,
            chunks_rx: sab_words[base + 13] as u32,
        })
    }

    pub const fn from_verified_fold(
        nu: usize,
        pow_bits: u8,
        interval: DagInterval,
        proof_bytes: usize,
        dedup_merkle_hashes: usize,
        whir_rounds: usize,
        chunks_rx: u32,
    ) -> Self {
        Self {
            magic: SAB_CL14_MAGIC,
            version: SAB_CL14_VERSION,
            nu: nu as u32,
            k_ary: K_ARY as u32,
            deg_ccs: DEG_CCS as u32,
            pow_bits: pow_bits as u32,
            dag_depth: interval.dag_depth,
            covered_leaves_lo: interval.covered_leaves as u32,
            proof_bytes: proof_bytes as u32,
            dedup_merkle_hashes: dedup_merkle_hashes as u32,
            whir_rounds: whir_rounds as u32,
            folds_verified: 1,
            tamper_rejects: 0,
            chunks_rx,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ccs_instance::{CcsRole, build_valid_ccs_pair};
    use crate::hypernova_fold::{prove_hypernova_4ary_fold, verify_hypernova_4ary_fold};
    use crate::whir_rate_shrink::{
        WhirConfig, prove_whir_rate_shrink, verify_whir_production, verify_whir_rate_shrink,
    };

    fn ensure(cond: bool) -> Result<(), PcdError> {
        if cond {
            Ok(())
        } else {
            Err(PcdError::VerificationFailed)
        }
    }

    #[test]
    fn test_hypernova_4ary_pcd_n1024_fold_wire_and_tamper_reject() -> Result<(), PcdError> {
        let i0 = DagInterval::new(1, 0)?;
        let i1 = DagInterval::new(1, 4)?;
        let i2 = DagInterval::new(1, 8)?;
        let i3 = DagInterval::new(1, 12)?;

        let (c0, w0) = build_valid_ccs_pair(CcsRole::MoeRouting, NU_PCD, 42, i0, &[0x11u8; 32])?;
        let (c1, w1) = build_valid_ccs_pair(CcsRole::DagBftQuorum, NU_PCD, 42, i1, &[0x22u8; 32])?;
        let (c2, w2) =
            build_valid_ccs_pair(CcsRole::OpfsPostAudit, NU_PCD, 42, i2, &[0x33u8; 32])?;
        let (c3, w3) =
            build_valid_ccs_pair(CcsRole::ParentEpochFold, NU_PCD, 42, i3, &[0x44u8; 32])?;

        let instances = [c0, c1, c2, c3];
        let witnesses = [w0, w1, w2, w3];

        let (fold_proof, lccs_prover, folded_z) = prove_hypernova_4ary_fold(&instances, &witnesses)?;
        let lccs_verifier = verify_hypernova_4ary_fold(&instances, &fold_proof)?;
        ensure(lccs_prover == lccs_verifier)?;
        ensure(lccs_verifier.interval.dag_depth == 2)?;
        ensure(lccs_verifier.interval.covered_leaves == 16)?;

        let test_cfg = WhirConfig::for_testing(NU_PCD, 8)?;
        let whir_proof = prove_whir_rate_shrink(&folded_z, &lccs_prover.commitment, &test_cfg)?;
        verify_whir_rate_shrink(&whir_proof, &lccs_verifier.commitment, &test_cfg, false)?;

        let prod_reject = verify_whir_production(&whir_proof, &lccs_verifier.commitment);
        ensure(prod_reject == Err(PcdError::PowVerificationFailed))?;

        let full_pcd = HyperNovaWhirPcdProof {
            epoch: 43,
            fold_proof: fold_proof.clone(),
            whir_proof: whir_proof.clone(),
        };
        let raw_bytes = full_pcd.to_bytes()?;
        ensure(raw_bytes.len() <= MAX_PROOF_BYTES_N1024)?;

        let session_id = 0x5043_4434_0000_0400u64;
        let num_chunks = pcd_chunk_count_for_len(raw_bytes.len())?;
        let mut reassembler = PcdProofReassembler::new(session_id, raw_bytes.len())?;
        let mut wire_buf = [0u8; MAX_WIRE_PAYLOAD];
        let mut c = 0usize;
        while c < num_chunks {
            let n = encode_pcd_proof_chunk(session_id, &raw_bytes, c as u8, &mut wire_buf)?;
            ensure(n <= MAX_WIRE_PAYLOAD)?;
            ensure(WIRE_HEADER_LEN + n <= MAX_WIRE_FRAME)?;
            ensure(MAX_WIRE_FRAME < IPV6_MIN_MTU)?;
            let _ = reassembler.push_chunk(&wire_buf[..n])?;
            c += 1;
        }
        ensure(reassembler.is_complete())?;
        let restored = HyperNovaWhirPcdProof::from_bytes(reassembler.assembled_bytes()?)?;
        ensure(restored == full_pcd)?;

        let mut tampered_fold = fold_proof;
        tampered_fold.theta_claims[0][0] = tampered_fold.theta_claims[0][0].add(Fp61Ext2::ONE);
        ensure(
            verify_hypernova_4ary_fold(&instances, &tampered_fold)
                == Err(PcdError::SumcheckVerificationFailed),
        )?;

        let mut tampered_whir = whir_proof.clone();
        tampered_whir.round0_cosets[0][0] = tampered_whir.round0_cosets[0][0].add(Fp61Ext2::ONE);
        ensure(
            verify_whir_rate_shrink(&tampered_whir, &lccs_verifier.commitment, &test_cfg, false)
                == Err(PcdError::MerkleProofInvalid),
        )?;

        let mut tampered_final = whir_proof.clone();
        tampered_final.final_poly[0] = tampered_final.final_poly[0].add(Fp61Ext2::ONE);
        ensure(
            verify_whir_rate_shrink(&tampered_final, &lccs_verifier.commitment, &test_cfg, false)
                .is_err(),
        )?;

        let mut sab = vec![0i32; SAB_CL14_WORD_OFFSET + SAB_CL14_WORD_COUNT];
        let mut telemetry = SabCl14PcdTelemetry::from_verified_fold(
            NU_PCD,
            test_cfg.pow_bits,
            lccs_verifier.interval,
            raw_bytes.len(),
            whir_proof.total_merkle_hashes(),
            test_cfg.num_rounds,
            num_chunks as u32,
        );
        telemetry.tamper_rejects = 3;
        telemetry.write_to_sab_cl14(&mut sab)?;
        let read_back = SabCl14PcdTelemetry::read_from_sab_cl14(&sab)?;
        ensure(read_back == telemetry)
    }

    #[test]
    fn test_whir_compat_n256_mode_budget() -> Result<(), PcdError> {
        let i0 = DagInterval::new(0, 0)?;
        let i1 = DagInterval::new(0, 1)?;
        let i2 = DagInterval::new(0, 2)?;
        let i3 = DagInterval::new(0, 3)?;

        let (c0, w0) = build_valid_ccs_pair(CcsRole::MoeRouting, NU_COMPAT, 7, i0, &[0x51u8; 32])?;
        let (c1, w1) =
            build_valid_ccs_pair(CcsRole::DagBftQuorum, NU_COMPAT, 7, i1, &[0x52u8; 32])?;
        let (c2, w2) =
            build_valid_ccs_pair(CcsRole::OpfsPostAudit, NU_COMPAT, 7, i2, &[0x53u8; 32])?;
        let (c3, w3) =
            build_valid_ccs_pair(CcsRole::ParentEpochFold, NU_COMPAT, 7, i3, &[0x54u8; 32])?;

        let instances = [c0, c1, c2, c3];
        let witnesses = [w0, w1, w2, w3];
        let (fold_proof, lccs, folded_z) = prove_hypernova_4ary_fold(&instances, &witnesses)?;
        let verified_lccs = verify_hypernova_4ary_fold(&instances, &fold_proof)?;
        ensure(verified_lccs == lccs)?;

        let compat_cfg = WhirConfig::for_testing(NU_COMPAT, 6)?;
        let whir_proof = prove_whir_rate_shrink(&folded_z, &lccs.commitment, &compat_cfg)?;
        verify_whir_rate_shrink(&whir_proof, &lccs.commitment, &compat_cfg, false)?;

        let full_pcd = HyperNovaWhirPcdProof {
            epoch: 8,
            fold_proof,
            whir_proof,
        };
        let raw = full_pcd.to_bytes()?;
        ensure(raw.len() <= MAX_PROOF_BYTES_N256)
    }

    #[test]
    fn test_pcd_boundary_guards() -> Result<(), PcdError> {
        let r_too_long = vec![Fp61Ext2::ONE; usize::BITS as usize];
        ensure(
            crate::ccs_instance::mle_eval(&[Fp61Ext2::ZERO], &r_too_long)
                == Err(PcdError::InvalidDimension),
        )?;
        let mut cursor = usize::MAX;
        ensure(
            crate::dedup_merkle::DedupMerkleMultiProof::decode_from(&[0u8; 4], &mut cursor)
                == Err(PcdError::InvalidProofEncoding),
        )?;
        let bad_whir = WhirRateShrinkProof {
            nu: NU_COMPAT,
            pow_bits: 0,
            roots: vec![[0u8; 32], [1u8; 32]],
            pow_nonces: vec![0u64],
            round0_cosets: Vec::new(),
            compressed_rounds: vec![Vec::new()],
            merkle_proofs: Vec::new(),
            final_poly: [Fp61Ext2::ZERO; crate::WHIR_FINAL_POLY_COEFFS],
        };
        ensure(bad_whir.to_bytes() == Err(PcdError::InvalidProofEncoding))
    }
}
