use pm_recursive_ivc::codec_wire::{
    chunk_ivc_proof, serialize_proof, IvcProofReassembler,
};
use pm_recursive_ivc::epoch_ivc::{
    fold_epoch_pair, prove_leaf_epoch, verify_genesis_to_epoch, verify_ivc_proof, LeafEpochInput,
};
use pm_recursive_ivc::field_ntt::Fp61Ext2;
use pm_recursive_ivc::transcript_merkle::blake3_hash_256;
use pm_recursive_ivc::{
    IvcError, IVC_PROOF_SERIALIZED_BYTES, IVC_PROOF_WIRE_CHUNKS, MAX_IVC_PROOF_BYTES,
    MAX_WIRE_PAYLOAD_BYTES, WIRE_KIND_ZK_SUMCHECK,
};

pub fn run_scenario() -> Result<(), IvcError> {
    let genesis = blake3_hash_256(b"planetarymesh:fmea:ivc:genesis");
    let mut states = Vec::with_capacity(5);
    states.push(genesis);
    for e in 0..4u64 {
        let mut buf = [0u8; 40];
        buf[0..32].copy_from_slice(&states[e as usize]);
        buf[32..40].copy_from_slice(&e.to_le_bytes());
        states.push(blake3_hash_256(&buf));
    }

    let mut leaves = Vec::with_capacity(4);
    for e in 0..4usize {
        let inp = LeafEpochInput {
            epoch_index: e as u64,
            genesis_root: genesis,
            start_state_root: states[e],
            end_state_root: states[e + 1],
            dag_quorum_root: blake3_hash_256(&[e as u8; 32]),
            trace_digest: blake3_hash_256(&[(e as u8) + 0x20; 32]),
        };
        leaves.push(prove_leaf_epoch(&inp)?);
    }

    let (p01, w01) = fold_epoch_pair(&leaves[0].0, &leaves[0].1, &leaves[1].0, &leaves[1].1)?;
    let (p23, w23) = fold_epoch_pair(&leaves[2].0, &leaves[2].1, &leaves[3].0, &leaves[3].1)?;
    let (root, _) = fold_epoch_pair(&p01, &w01, &p23, &w23)?;

    let raw = serialize_proof(&root)?;
    if raw.len() != IVC_PROOF_SERIALIZED_BYTES || raw.len() > MAX_IVC_PROOF_BYTES {
        return Err(IvcError::MalformedProofLength);
    }

    let frames = chunk_ivc_proof(0x504D_F702, &root)?;
    if frames.len() != IVC_PROOF_WIRE_CHUNKS {
        return Err(IvcError::WireChunkOutOfRange);
    }
    let mut reasm = IvcProofReassembler::new(0x504D_F702, 3);
    for f in &frames {
        if f.wire_kind != WIRE_KIND_ZK_SUMCHECK || f.len > MAX_WIRE_PAYLOAD_BYTES {
            return Err(IvcError::WirePayloadTooLarge);
        }
        let _ = reasm.push_payload(f.as_slice())?;
    }
    let decoded = reasm.finalize()?;
    verify_genesis_to_epoch(&decoded, &genesis, 3)?;

    let bad_gap = fold_epoch_pair(&leaves[0].0, &leaves[0].1, &leaves[2].0, &leaves[2].1);
    if bad_gap != Err(IvcError::EpochDiscontinuity) {
        return Err(IvcError::InvalidFoldBinding);
    }

    let mut bad_state_leaf = leaves[1].0.clone();
    bad_state_leaf.header.start_state_root[0] ^= 0xFF;
    if verify_ivc_proof(&bad_state_leaf).is_ok() {
        return Err(IvcError::StateChainMismatch);
    }

    let mut forged_fri = decoded.clone();
    forged_fri.fri_whir.queries[0].coset0[0] =
        forged_fri.fri_whir.queries[0].coset0[0].add(Fp61Ext2::ONE);
    if verify_ivc_proof(&forged_fri) != Err(IvcError::MerkleCapVerificationFailed) {
        return Err(IvcError::FriCosetConsistencyFailed);
    }

    let mut forged_pow = decoded;
    forged_pow.fri_whir.pow_nonce = forged_pow.fri_whir.pow_nonce.wrapping_add(1);
    if verify_ivc_proof(&forged_pow).is_ok() {
        return Err(IvcError::PowGrindingFailed);
    }
    Ok(())
}

#[test]
fn fmea_p7_recursive_ivc_forged_splice() -> Result<(), IvcError> {
    run_scenario()
}