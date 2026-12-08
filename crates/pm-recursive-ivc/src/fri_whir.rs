use alloc::vec::Vec;

use crate::field_ntt::{
    basefold_4to1_coeffs, basefold_4to1_coset, eval_poly_4, ntt_radix2, Fp61Ext2,
};
use crate::transcript_merkle::{
    grind_pow_nonce_16bit, verify_coset_against_cap, verify_pow_nonce_16bit, IvcTranscript,
    MerkleCapTree,
};
use crate::{
    IvcError, AUTH_LEN_LAYER_0, AUTH_LEN_LAYER_1, COSETS_LAYER_0, COSETS_LAYER_1, COSETS_LAYER_2,
    FINAL_POLY_LEN, FRI_NUM_QUERIES, MERKLE_CAP_LEN, NU_VARS, RS_DOMAIN_0, RS_DOMAIN_1,
    RS_DOMAIN_2, WITNESS_LEN,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Fri4QueryOpening {
    pub coset0: [Fp61Ext2; 4],
    pub auth0: [[u8; 32]; AUTH_LEN_LAYER_0],
    pub coset1: [Fp61Ext2; 4],
    pub auth1: [[u8; 32]; AUTH_LEN_LAYER_1],
    pub coset2: [Fp61Ext2; 4],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fri4WhirProof {
    pub layer0_cap: Vec<[u8; 32]>,
    pub layer1_cap: Vec<[u8; 32]>,
    pub layer2_cap: Vec<[u8; 32]>,
    pub final_poly: [Fp61Ext2; FINAL_POLY_LEN],
    pub pow_nonce: u64,
    pub queries: Vec<Fri4QueryOpening>,
}

fn pack_cosets(evals: &[Fp61Ext2], num_cosets: usize) -> Vec<[Fp61Ext2; 4]> {
    let mut cosets = Vec::with_capacity(num_cosets);
    for i in 0..num_cosets {
        cosets.push([
            evals[i],
            evals[i + num_cosets],
            evals[i + 2 * num_cosets],
            evals[i + 3 * num_cosets],
        ]);
    }
    cosets
}

pub struct Fri4LayerState {
    pub cosets0: Vec<[Fp61Ext2; 4]>,
    pub tree0: MerkleCapTree,
    pub cosets1: Vec<[Fp61Ext2; 4]>,
    pub tree1: MerkleCapTree,
    pub cosets2: Vec<[Fp61Ext2; 4]>,
    pub tree2: MerkleCapTree,
    pub final_poly: [Fp61Ext2; FINAL_POLY_LEN],
}

pub fn build_layer0(coeffs: &[Fp61Ext2]) -> Result<(Vec<[Fp61Ext2; 4]>, MerkleCapTree), IvcError> {
    if coeffs.len() != WITNESS_LEN {
        return Err(IvcError::InvalidWitnessLength);
    }
    let evals0 = ntt_radix2(coeffs, RS_DOMAIN_0, Fp61Ext2::OMEGA_2048);
    let cosets0 = pack_cosets(&evals0, COSETS_LAYER_0);
    let tree0 = MerkleCapTree::build(&cosets0, AUTH_LEN_LAYER_0)?;
    Ok((cosets0, tree0))
}

pub type FriLayerOutput = (Vec<Fp61Ext2>, Vec<[Fp61Ext2; 4]>, MerkleCapTree);

pub fn build_layer1(
    coeffs: &[Fp61Ext2],
    r0: Fp61Ext2,
    r1: Fp61Ext2,
) -> Result<FriLayerOutput, IvcError> {
    let c1 = basefold_4to1_coeffs(coeffs, r0, r1);
    let evals1 = ntt_radix2(&c1, RS_DOMAIN_1, Fp61Ext2::OMEGA_512);
    let cosets1 = pack_cosets(&evals1, COSETS_LAYER_1);
    let tree1 = MerkleCapTree::build(&cosets1, AUTH_LEN_LAYER_1)?;
    Ok((c1, cosets1, tree1))
}

pub fn build_layer2(
    c1: &[Fp61Ext2],
    r2: Fp61Ext2,
    r3: Fp61Ext2,
) -> Result<FriLayerOutput, IvcError> {
    let c2 = basefold_4to1_coeffs(c1, r2, r3);
    let evals2 = ntt_radix2(&c2, RS_DOMAIN_2, Fp61Ext2::OMEGA_128);
    let cosets2 = pack_cosets(&evals2, COSETS_LAYER_2);
    let tree2 = MerkleCapTree::build(&cosets2, 0)?;
    Ok((c2, cosets2, tree2))
}

pub fn build_final_poly(
    c2: &[Fp61Ext2],
    r4: Fp61Ext2,
    r5: Fp61Ext2,
) -> Result<[Fp61Ext2; FINAL_POLY_LEN], IvcError> {
    let c3 = basefold_4to1_coeffs(c2, r4, r5);
    if c3.len() != FINAL_POLY_LEN {
        return Err(IvcError::InvalidWitnessLength);
    }
    Ok([c3[0], c3[1], c3[2], c3[3]])
}

pub fn finalize_fri4_queries(
    layers: &Fri4LayerState,
    transcript: &mut IvcTranscript,
) -> Result<Fri4WhirProof, IvcError> {
    let pow_challenge = transcript.challenge_digest();
    let pow_nonce = grind_pow_nonce_16bit(&pow_challenge)?;
    transcript.absorb_u64(pow_nonce);

    let mut queries = Vec::with_capacity(FRI_NUM_QUERIES);
    for _ in 0..FRI_NUM_QUERIES {
        let q0 = (transcript.squeeze_u64() as usize) & (COSETS_LAYER_0 - 1);
        let q1 = q0 & (COSETS_LAYER_1 - 1);
        let q2 = q1 & (COSETS_LAYER_2 - 1);

        let p0 = layers.tree0.open_path(q0);
        let p1 = layers.tree1.open_path(q1);
        let auth0 = [p0[0], p0[1], p0[2], p0[3]];
        let auth1 = [p1[0], p1[1]];

        queries.push(Fri4QueryOpening {
            coset0: layers.cosets0[q0],
            auth0,
            coset1: layers.cosets1[q1],
            auth1,
            coset2: layers.cosets2[q2],
        });
    }

    Ok(Fri4WhirProof {
        layer0_cap: layers.tree0.cap().to_vec(),
        layer1_cap: layers.tree1.cap().to_vec(),
        layer2_cap: layers.tree2.cap().to_vec(),
        final_poly: layers.final_poly,
        pow_nonce,
        queries,
    })
}

pub fn verify_fri4_queries(
    proof: &Fri4WhirProof,
    r_p: &[Fp61Ext2; NU_VARS],
    transcript: &mut IvcTranscript,
) -> Result<(), IvcError> {
    if proof.layer0_cap.len() != MERKLE_CAP_LEN
        || proof.layer1_cap.len() != MERKLE_CAP_LEN
        || proof.layer2_cap.len() != MERKLE_CAP_LEN
    {
        return Err(IvcError::InvalidCapLength);
    }
    if proof.queries.len() != FRI_NUM_QUERIES {
        return Err(IvcError::InvalidQueryCount);
    }

    let pow_challenge = transcript.challenge_digest();
    if !verify_pow_nonce_16bit(&pow_challenge, proof.pow_nonce) {
        return Err(IvcError::PowGrindingFailed);
    }
    transcript.absorb_u64(proof.pow_nonce);

    for opening in &proof.queries {
        let q0 = (transcript.squeeze_u64() as usize) & (COSETS_LAYER_0 - 1);
        let q1 = q0 & (COSETS_LAYER_1 - 1);
        let slot1 = q0 >> 7;
        let q2 = q1 & (COSETS_LAYER_2 - 1);
        let slot2 = q1 >> 5;

        verify_coset_against_cap(&opening.coset0, q0, &opening.auth0, &proof.layer0_cap)?;
        let x0_inv = Fp61Ext2::OMEGA_2048.pow(((RS_DOMAIN_0 - q0) % RS_DOMAIN_0) as u64);
        let y1 = basefold_4to1_coset(opening.coset0, x0_inv, r_p[0], r_p[1]);
        if opening.coset1[slot1] != y1 {
            return Err(IvcError::FriCosetConsistencyFailed);
        }

        verify_coset_against_cap(&opening.coset1, q1, &opening.auth1, &proof.layer1_cap)?;
        let x1_inv = Fp61Ext2::OMEGA_512.pow(((RS_DOMAIN_1 - q1) % RS_DOMAIN_1) as u64);
        let y2 = basefold_4to1_coset(opening.coset1, x1_inv, r_p[2], r_p[3]);
        if opening.coset2[slot2] != y2 {
            return Err(IvcError::FriCosetConsistencyFailed);
        }

        verify_coset_against_cap(&opening.coset2, q2, &[], &proof.layer2_cap)?;
        let x2_inv = Fp61Ext2::OMEGA_128.pow(((RS_DOMAIN_2 - q2) % RS_DOMAIN_2) as u64);
        let y3 = basefold_4to1_coset(opening.coset2, x2_inv, r_p[4], r_p[5]);
        let pt3 = Fp61Ext2::OMEGA_32.pow(q2 as u64);
        let expected_y3 = eval_poly_4(&proof.final_poly, pt3);
        if y3 != expected_y3 {
            return Err(IvcError::FriFinalPolyMismatch);
        }
    }
    Ok(())
}