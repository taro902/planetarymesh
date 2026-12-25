use alloc::vec::Vec;

use pm_pcd_hypernova::blake3_hash_32;
use pm_webgpu_prover::fp61_u32_limbs::Fp61Limb32;

use crate::ajtai_ring_commit::{AjtaiCommitment, poly_linf_norm};
use crate::{AJTAI_ROWS, FOLD_ARITY_16, LatticePcdError, RING_Q};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatticeDagInterval {
    pub child_index: u8,
    pub start_leaf: u64,
    pub end_leaf: u64,
}

pub const fn leaves_16ary(depth: u32) -> Result<u64, LatticePcdError> {
    if depth > 15 {
        return Err(LatticePcdError::InvalidDepth);
    }
    Ok(1u64 << (depth * 4))
}

pub const fn gain_factor_vs_4ary(depth: u32) -> Result<u64, LatticePcdError> {
    if depth > 15 {
        return Err(LatticePcdError::InvalidDepth);
    }
    Ok(1u64 << (depth * 2))
}

pub fn validate_16ary_dag_intervals(
    intervals: &[LatticeDagInterval],
    parent_start: u64,
    parent_end: u64,
) -> Result<(), LatticePcdError> {
    if intervals.len() != FOLD_ARITY_16 {
        return Err(LatticePcdError::InvalidChildCount);
    }
    if parent_end <= parent_start {
        return Err(LatticePcdError::InvalidDagInterval);
    }
    let span = parent_end - parent_start;
    if !span.is_multiple_of(FOLD_ARITY_16 as u64) {
        return Err(LatticePcdError::InvalidDagInterval);
    }
    let step = span / (FOLD_ARITY_16 as u64);
    for (i, iv) in intervals.iter().enumerate() {
        if iv.child_index != i as u8 {
            return Err(LatticePcdError::InvalidDagInterval);
        }
        let offset = (i as u64)
            .checked_mul(step)
            .ok_or(LatticePcdError::ArithmeticOverflow)?;
        let expected_start = parent_start
            .checked_add(offset)
            .ok_or(LatticePcdError::ArithmeticOverflow)?;
        let expected_end = expected_start
            .checked_add(step)
            .ok_or(LatticePcdError::ArithmeticOverflow)?;
        if iv.start_leaf != expected_start || iv.end_leaf != expected_end {
            return Err(LatticePcdError::InvalidDagInterval);
        }
    }
    Ok(())
}

pub fn commitment_gpu_digest_limbs(commitment: &AjtaiCommitment) -> [Fp61Limb32; 2] {
    let digest = commitment.digest32();
    let lo = u64::from_le_bytes([
        digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7],
    ]);
    let hi = u64::from_le_bytes([
        digest[8], digest[9], digest[10], digest[11], digest[12], digest[13], digest[14],
        digest[15],
    ]);
    [Fp61Limb32::from_u64_mod(lo), Fp61Limb32::from_u64_mod(hi)]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatticeFoldInstance {
    pub depth: u32,
    pub epoch_id: u64,
    pub start_leaf: u64,
    pub end_leaf: u64,
    pub commitment: AjtaiCommitment,
    pub gpu_digest_limbs: [Fp61Limb32; 2],
    pub norm_bound: u16,
}

impl LatticeFoldInstance {
    pub fn new(
        depth: u32,
        epoch_id: u64,
        start_leaf: u64,
        end_leaf: u64,
        commitment: AjtaiCommitment,
        norm_bound: u16,
    ) -> Result<Self, LatticePcdError> {
        if depth > 15 {
            return Err(LatticePcdError::InvalidDepth);
        }
        if end_leaf <= start_leaf {
            return Err(LatticePcdError::InvalidDagInterval);
        }
        if !commitment.is_canonical() {
            return Err(LatticePcdError::NonCanonicalCoeff);
        }
        let gpu_digest_limbs = commitment_gpu_digest_limbs(&commitment);
        Ok(Self {
            depth,
            epoch_id,
            start_leaf,
            end_leaf,
            commitment,
            gpu_digest_limbs,
            norm_bound,
        })
    }

    pub fn verify_gpu_digest(&self) -> bool {
        let expected = commitment_gpu_digest_limbs(&self.commitment);
        self.gpu_digest_limbs[0].to_u64() == expected[0].to_u64()
            && self.gpu_digest_limbs[1].to_u64() == expected[1].to_u64()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatticeFold16AryProof {
    pub depth: u32,
    pub epoch_id: u64,
    pub parent_start: u64,
    pub parent_end: u64,
    pub challenges: [u16; FOLD_ARITY_16],
    pub child_digests: [[u8; 32]; FOLD_ARITY_16],
    pub folded_commitment: AjtaiCommitment,
    pub folded_norm: u16,
    pub transcript_hash: [u8; 32],
}

pub fn derive_fiat_shamir_16_challenges(
    epoch_id: u64,
    child_digests: &[[u8; 32]; FOLD_ARITY_16],
) -> [u16; FOLD_ARITY_16] {
    let mut transcript = Vec::with_capacity(6 + 8 + FOLD_ARITY_16 * 32);
    transcript.extend_from_slice(b"PMLF16");
    transcript.extend_from_slice(&epoch_id.to_le_bytes());
    for d in child_digests {
        transcript.extend_from_slice(d);
    }
    let digest = blake3_hash_32(&transcript);
    let mut challenges = [0u16; FOLD_ARITY_16];
    for i in 0..FOLD_ARITY_16 {
        let raw = u16::from_le_bytes([digest[i * 2], digest[i * 2 + 1]]);
        let mapped = (u32::from(raw) % (RING_Q - 1)) + 1;
        challenges[i] = mapped as u16;
    }
    challenges
}

pub fn commitment_linf_norm(commitment: &AjtaiCommitment) -> u16 {
    let mut max_n = 0u16;
    for r in 0..AJTAI_ROWS {
        let n = poly_linf_norm(&commitment.polys[r]);
        if n > max_n {
            max_n = n;
        }
    }
    max_n
}

pub fn compute_fold_transcript_hash(
    epoch_id: u64,
    depth: u32,
    parent_start: u64,
    parent_end: u64,
    challenges: &[u16; FOLD_ARITY_16],
    child_digests: &[[u8; 32]; FOLD_ARITY_16],
    folded_commitment: &AjtaiCommitment,
) -> [u8; 32] {
    let mut buf = Vec::with_capacity(8 + 4 + 8 + 8 + FOLD_ARITY_16 * 34 + 32);
    buf.extend_from_slice(b"PMLF-TH");
    buf.extend_from_slice(&epoch_id.to_le_bytes());
    buf.extend_from_slice(&depth.to_le_bytes());
    buf.extend_from_slice(&parent_start.to_le_bytes());
    buf.extend_from_slice(&parent_end.to_le_bytes());
    for &c in challenges {
        buf.extend_from_slice(&c.to_le_bytes());
    }
    for d in child_digests {
        buf.extend_from_slice(d);
    }
    buf.extend_from_slice(&folded_commitment.digest32());
    blake3_hash_32(&buf)
}

pub fn fold_16ary_commitments(
    epoch_id: u64,
    depth: u32,
    intervals: &[LatticeDagInterval; FOLD_ARITY_16],
    children: &[LatticeFoldInstance; FOLD_ARITY_16],
) -> Result<LatticeFold16AryProof, LatticePcdError> {
    if depth == 0 || depth > 15 {
        return Err(LatticePcdError::InvalidDepth);
    }
    let parent_start = intervals[0].start_leaf;
    let parent_end = intervals[FOLD_ARITY_16 - 1].end_leaf;
    validate_16ary_dag_intervals(intervals, parent_start, parent_end)?;

    let mut child_digests = [[0u8; 32]; FOLD_ARITY_16];
    for i in 0..FOLD_ARITY_16 {
        let ch = &children[i];
        if ch.epoch_id != epoch_id || ch.depth != depth - 1 {
            return Err(LatticePcdError::FoldProofInvalid);
        }
        if ch.start_leaf != intervals[i].start_leaf || ch.end_leaf != intervals[i].end_leaf {
            return Err(LatticePcdError::InvalidDagInterval);
        }
        if !ch.commitment.is_canonical() {
            return Err(LatticePcdError::NonCanonicalCoeff);
        }
        if !ch.verify_gpu_digest() {
            return Err(LatticePcdError::FoldProofInvalid);
        }
        child_digests[i] = ch.commitment.digest32();
    }

    let challenges = derive_fiat_shamir_16_challenges(epoch_id, &child_digests);
    let mut folded_commitment = AjtaiCommitment::zero();
    for i in 0..FOLD_ARITY_16 {
        let scaled = children[i].commitment.scale(challenges[i]);
        folded_commitment = folded_commitment.add(&scaled);
    }
    let folded_norm = commitment_linf_norm(&folded_commitment);
    let transcript_hash = compute_fold_transcript_hash(
        epoch_id,
        depth,
        parent_start,
        parent_end,
        &challenges,
        &child_digests,
        &folded_commitment,
    );

    Ok(LatticeFold16AryProof {
        depth,
        epoch_id,
        parent_start,
        parent_end,
        challenges,
        child_digests,
        folded_commitment,
        folded_norm,
        transcript_hash,
    })
}

pub fn verify_16ary_fold(
    intervals: &[LatticeDagInterval; FOLD_ARITY_16],
    children: &[LatticeFoldInstance; FOLD_ARITY_16],
    proof: &LatticeFold16AryProof,
) -> Result<(), LatticePcdError> {
    if proof.depth == 0 || proof.depth > 15 {
        return Err(LatticePcdError::InvalidDepth);
    }
    validate_16ary_dag_intervals(intervals, proof.parent_start, proof.parent_end)?;

    let mut expected_digests = [[0u8; 32]; FOLD_ARITY_16];
    for i in 0..FOLD_ARITY_16 {
        let ch = &children[i];
        if ch.epoch_id != proof.epoch_id || ch.depth != proof.depth - 1 {
            return Err(LatticePcdError::FoldProofInvalid);
        }
        if ch.start_leaf != intervals[i].start_leaf || ch.end_leaf != intervals[i].end_leaf {
            return Err(LatticePcdError::InvalidDagInterval);
        }
        if !ch.commitment.is_canonical() {
            return Err(LatticePcdError::NonCanonicalCoeff);
        }
        if !ch.verify_gpu_digest() {
            return Err(LatticePcdError::FoldProofInvalid);
        }
        let d = ch.commitment.digest32();
        if d != proof.child_digests[i] {
            return Err(LatticePcdError::FoldProofInvalid);
        }
        expected_digests[i] = d;
    }

    let expected_challenges = derive_fiat_shamir_16_challenges(proof.epoch_id, &expected_digests);
    if expected_challenges != proof.challenges {
        return Err(LatticePcdError::FoldProofInvalid);
    }

    let mut expected_com = AjtaiCommitment::zero();
    for i in 0..FOLD_ARITY_16 {
        let scaled = children[i].commitment.scale(expected_challenges[i]);
        expected_com = expected_com.add(&scaled);
    }
    if expected_com != proof.folded_commitment {
        return Err(LatticePcdError::FoldCommitmentMismatch);
    }
    if commitment_linf_norm(&expected_com) != proof.folded_norm {
        return Err(LatticePcdError::FoldProofInvalid);
    }
    let expected_th = compute_fold_transcript_hash(
        proof.epoch_id,
        proof.depth,
        proof.parent_start,
        proof.parent_end,
        &expected_challenges,
        &expected_digests,
        &expected_com,
    );
    if expected_th != proof.transcript_hash {
        return Err(LatticePcdError::FoldProofInvalid);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ajtai_ring_commit::{AjtaiMatrix, AjtaiWitness, RingPoly, commit, mod_q_u32};
    use crate::{
        AJTAI_COLS, GAIN_VS_4ARY_D4, GAIN_VS_4ARY_D5, LEAVES_DEPTH_4, LEAVES_DEPTH_5, RING_N,
    };

    fn make_child_witness(idx: usize) -> Result<AjtaiWitness, LatticePcdError> {
        let mut polys = Vec::with_capacity(AJTAI_COLS);
        for c in 0..AJTAI_COLS {
            let mut coeffs = [0u16; RING_N];
            coeffs[0] = mod_q_u32((idx as u32) * 11 + (c as u32) * 3 + 1);
            coeffs[1] = mod_q_u32((idx as u32) * 7 + (c as u32) + 2);
            polys.push(RingPoly::from_coeffs(coeffs)?);
        }
        AjtaiWitness::new(polys)
    }

    #[test]
    fn test_16ary_leaves_and_gain_factors() -> Result<(), LatticePcdError> {
        assert_eq!(leaves_16ary(4)?, LEAVES_DEPTH_4);
        assert_eq!(leaves_16ary(5)?, LEAVES_DEPTH_5);
        assert_eq!(gain_factor_vs_4ary(4)?, GAIN_VS_4ARY_D4);
        assert_eq!(gain_factor_vs_4ary(5)?, GAIN_VS_4ARY_D5);
        assert_eq!(leaves_16ary(16), Err(LatticePcdError::InvalidDepth));
        Ok(())
    }

    #[test]
    fn test_16ary_fold_verify_and_tamper_rejection() -> Result<(), LatticePcdError> {
        let matrix = AjtaiMatrix::expand_from_seed(&[0x16u8; 32]);
        let step = 4_096u64;
        let epoch_id = 46u64;
        let mut iv_vec = Vec::with_capacity(FOLD_ARITY_16);
        let mut ch_vec = Vec::with_capacity(FOLD_ARITY_16);
        let mut witnesses = Vec::with_capacity(FOLD_ARITY_16);

        for i in 0..FOLD_ARITY_16 {
            let s = (i as u64) * step;
            let e = s + step;
            iv_vec.push(LatticeDagInterval {
                child_index: i as u8,
                start_leaf: s,
                end_leaf: e,
            });
            let w = make_child_witness(i)?;
            let com = commit(&matrix, &w)?;
            ch_vec.push(LatticeFoldInstance::new(3, epoch_id, s, e, com, 16)?);
            witnesses.push(w);
        }

        let intervals: [LatticeDagInterval; FOLD_ARITY_16] = iv_vec
            .try_into()
            .map_err(|_| LatticePcdError::InvalidChildCount)?;
        let children: [LatticeFoldInstance; FOLD_ARITY_16] = ch_vec
            .try_into()
            .map_err(|_| LatticePcdError::InvalidChildCount)?;

        let proof = fold_16ary_commitments(epoch_id, 4, &intervals, &children)?;
        verify_16ary_fold(&intervals, &children, &proof)?;

        let mut combined_w = AjtaiWitness::new(alloc::vec![RingPoly::zero(); AJTAI_COLS])?;
        for i in 0..FOLD_ARITY_16 {
            combined_w =
                AjtaiWitness::linear_comb(1, &combined_w, proof.challenges[i], &witnesses[i])?;
        }
        assert_eq!(commit(&matrix, &combined_w)?, proof.folded_commitment);

        let mut bad_proof = proof.clone();
        bad_proof.folded_commitment.polys[0].coeffs[0] =
            mod_q_u32(u32::from(bad_proof.folded_commitment.polys[0].coeffs[0]) + 1);
        assert_eq!(
            verify_16ary_fold(&intervals, &children, &bad_proof),
            Err(LatticePcdError::FoldCommitmentMismatch)
        );

        let mut bad_th = proof.clone();
        bad_th.transcript_hash[0] ^= 0xFF;
        assert_eq!(
            verify_16ary_fold(&intervals, &children, &bad_th),
            Err(LatticePcdError::FoldProofInvalid)
        );

        let mut bad_iv = intervals;
        bad_iv[3].start_leaf += 1;
        assert_eq!(
            verify_16ary_fold(&bad_iv, &children, &proof),
            Err(LatticePcdError::InvalidDagInterval)
        );

        let mut bad_children = children.clone();
        bad_children[0].gpu_digest_limbs[0] =
            Fp61Limb32::from_u64_mod(bad_children[0].gpu_digest_limbs[0].to_u64() + 1);
        assert_eq!(
            verify_16ary_fold(&intervals, &bad_children, &proof),
            Err(LatticePcdError::FoldProofInvalid)
        );
        Ok(())
    }

    #[test]
    fn test_16ary_fold_rejects_u32_max_child_depth() -> Result<(), LatticePcdError> {
        let matrix = AjtaiMatrix::expand_from_seed(&[0x16u8; 32]);
        let step = 4_096u64;
        let epoch_id = 46u64;
        let mut iv_vec = Vec::with_capacity(FOLD_ARITY_16);
        let mut ch_vec = Vec::with_capacity(FOLD_ARITY_16);
        for i in 0..FOLD_ARITY_16 {
            let s = (i as u64) * step;
            let e = s + step;
            iv_vec.push(LatticeDagInterval {
                child_index: i as u8,
                start_leaf: s,
                end_leaf: e,
            });
            let w = make_child_witness(i)?;
            let com = commit(&matrix, &w)?;
            ch_vec.push(LatticeFoldInstance::new(3, epoch_id, s, e, com, 16)?);
        }
        let intervals: [LatticeDagInterval; FOLD_ARITY_16] = iv_vec
            .try_into()
            .map_err(|_| LatticePcdError::InvalidChildCount)?;
        let mut children: [LatticeFoldInstance; FOLD_ARITY_16] = ch_vec
            .try_into()
            .map_err(|_| LatticePcdError::InvalidChildCount)?;
        let proof = fold_16ary_commitments(epoch_id, 4, &intervals, &children)?;
        children[0].depth = u32::MAX;
        assert_eq!(
            fold_16ary_commitments(epoch_id, 4, &intervals, &children),
            Err(LatticePcdError::FoldProofInvalid)
        );
        assert_eq!(
            verify_16ary_fold(&intervals, &children, &proof),
            Err(LatticePcdError::FoldProofInvalid)
        );
        Ok(())
    }

    #[test]
    fn prop_16ary_depth5_leaf_index_extremes_0_max_and_oob() -> Result<(), LatticePcdError> {
        let total = leaves_16ary(5)?;
        assert_eq!(total, 1_048_576);
        let step = total / (FOLD_ARITY_16 as u64);
        let mut ivs = [LatticeDagInterval {
            child_index: 0,
            start_leaf: 0,
            end_leaf: 0,
        }; FOLD_ARITY_16];
        for (i, slot) in ivs.iter_mut().enumerate() {
            let s = (i as u64) * step;
            *slot = LatticeDagInterval {
                child_index: i as u8,
                start_leaf: s,
                end_leaf: s + step,
            };
        }
        assert_eq!(ivs[0].start_leaf, 0);
        assert_eq!(ivs[FOLD_ARITY_16 - 1].end_leaf - 1, 1_048_575);
        validate_16ary_dag_intervals(&ivs, 0, 1_048_576)?;
        assert_eq!(
            validate_16ary_dag_intervals(&ivs, 0, 1_048_577),
            Err(LatticePcdError::InvalidDagInterval)
        );
        assert_eq!(
            validate_16ary_dag_intervals(&ivs, 0, 0),
            Err(LatticePcdError::InvalidDagInterval)
        );
        assert_eq!(
            validate_16ary_dag_intervals(&ivs[..15], 0, 1_048_576),
            Err(LatticePcdError::InvalidChildCount)
        );
        assert_eq!(
            validate_16ary_dag_intervals(&ivs, u64::MAX - 16, u64::MAX),
            Err(LatticePcdError::InvalidDagInterval)
        );
        assert_eq!(leaves_16ary(16), Err(LatticePcdError::InvalidDepth));
        assert_eq!(gain_factor_vs_4ary(16), Err(LatticePcdError::InvalidDepth));
        Ok(())
    }

    #[test]
    fn prop_16ary_fold_multi_epoch_random_and_tamper() -> Result<(), LatticePcdError> {
        let matrix = AjtaiMatrix::expand_from_seed(&[0xABu8; 32]);
        let step = 65_536u64;
        for &epoch_id in &[0u64, 1, 999, u64::MAX] {
            let mut ivs = Vec::with_capacity(FOLD_ARITY_16);
            let mut chs = Vec::with_capacity(FOLD_ARITY_16);
            for i in 0..FOLD_ARITY_16 {
                let s = (i as u64) * step;
                let e = s + step;
                ivs.push(LatticeDagInterval {
                    child_index: i as u8,
                    start_leaf: s,
                    end_leaf: e,
                });
                let w = make_child_witness(i + (epoch_id as usize & 7))?;
                let com = commit(&matrix, &w)?;
                chs.push(LatticeFoldInstance::new(4, epoch_id, s, e, com, 1_664)?);
            }
            let intervals: [LatticeDagInterval; FOLD_ARITY_16] =
                ivs.try_into().map_err(|_| LatticePcdError::InvalidChildCount)?;
            let children: [LatticeFoldInstance; FOLD_ARITY_16] =
                chs.try_into().map_err(|_| LatticePcdError::InvalidChildCount)?;
            let proof = fold_16ary_commitments(epoch_id, 5, &intervals, &children)?;
            verify_16ary_fold(&intervals, &children, &proof)?;

            let mut bad_norm = proof.clone();
            bad_norm.folded_norm = bad_norm.folded_norm.wrapping_add(1);
            assert_eq!(
                verify_16ary_fold(&intervals, &children, &bad_norm),
                Err(LatticePcdError::FoldProofInvalid)
            );
            let mut bad_ch = proof.clone();
            bad_ch.challenges[0] = (u32::from(bad_ch.challenges[0]) % (RING_Q - 1) + 1) as u16;
            if bad_ch.challenges[0] == proof.challenges[0] {
                bad_ch.challenges[0] = if bad_ch.challenges[0] == 1 { 2 } else { 1 };
            }
            assert_eq!(
                verify_16ary_fold(&intervals, &children, &bad_ch),
                Err(LatticePcdError::FoldProofInvalid)
            );
        }
        Ok(())
    }
}
