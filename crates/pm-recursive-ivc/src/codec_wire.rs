use alloc::vec;
use alloc::vec::Vec;

use crate::epoch_ivc::{
    EpochIvcHeader, EpochIvcProof, FoldBindingSummary, FoldSumCheckProof, RunningAccumulatorClaim,
};
use crate::field_ntt::Fp61Ext2;
use crate::fri_whir::{Fri4QueryOpening, Fri4WhirProof};
use crate::{
    IvcError, AUTH_LEN_LAYER_0, AUTH_LEN_LAYER_1, FINAL_POLY_LEN, FRI_NUM_QUERIES,
    IVC_PROOF_SERIALIZED_BYTES, IVC_PROOF_WIRE_CHUNKS, IVC_WIRE_MAX_CHUNK_DATA,
    IVC_WIRE_SUBHEADER_BYTES, MAX_IVC_PROOF_BYTES, MAX_WIRE_PAYLOAD_BYTES, MERKLE_CAP_LEN,
    NU_VARS, WIRE_KIND_ZK_SUMCHECK, WIRE_SUBKIND_RECURSIVE_IVC,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IvcWirePayload {
    pub wire_kind: u8,
    pub len: usize,
    pub data: [u8; MAX_WIRE_PAYLOAD_BYTES],
}

impl IvcWirePayload {
    pub fn as_slice(&self) -> &[u8] {
        &self.data[..self.len]
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct IvcWireHeader {
    pub session_id: u64,
    pub end_epoch: u64,
    pub chunk_idx: u16,
    pub total_chunks: u16,
    pub data_len: u16,
    pub flags: u8,
}

fn push_ext2(out: &mut Vec<u8>, v: Fp61Ext2) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn read_slice<'a>(buf: &'a [u8], pos: &mut usize, len: usize) -> Result<&'a [u8], IvcError> {
    let end = pos
        .checked_add(len)
        .ok_or(IvcError::MalformedProofLength)?;
    let slice = buf
        .get(*pos..end)
        .ok_or(IvcError::MalformedProofLength)?;
    *pos = end;
    Ok(slice)
}

fn read_u16_le(buf: &[u8], pos: &mut usize) -> Result<u16, IvcError> {
    let s = read_slice(buf, pos, 2)?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32_le(buf: &[u8], pos: &mut usize) -> Result<u32, IvcError> {
    let s = read_slice(buf, pos, 4)?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_u64_le(buf: &[u8], pos: &mut usize) -> Result<u64, IvcError> {
    let s = read_slice(buf, pos, 8)?;
    Ok(u64::from_le_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

fn read_arr_32(buf: &[u8], pos: &mut usize) -> Result<[u8; 32], IvcError> {
    let s = read_slice(buf, pos, 32)?;
    let mut out = [0u8; 32];
    out.copy_from_slice(s);
    Ok(out)
}

fn read_ext2(buf: &[u8], pos: &mut usize) -> Result<Fp61Ext2, IvcError> {
    let s = read_slice(buf, pos, 16)?;
    Fp61Ext2::from_le_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
        s[8], s[9], s[10], s[11], s[12], s[13], s[14], s[15],
    ])
}

fn read_point(buf: &[u8], pos: &mut usize) -> Result<[Fp61Ext2; NU_VARS], IvcError> {
    let mut pt = [Fp61Ext2::ZERO; NU_VARS];
    for slot in &mut pt {
        *slot = read_ext2(buf, pos)?;
    }
    Ok(pt)
}

fn read_coset4(buf: &[u8], pos: &mut usize) -> Result<[Fp61Ext2; 4], IvcError> {
    Ok([
        read_ext2(buf, pos)?,
        read_ext2(buf, pos)?,
        read_ext2(buf, pos)?,
        read_ext2(buf, pos)?,
    ])
}

pub fn serialize_proof(proof: &EpochIvcProof) -> Result<Vec<u8>, IvcError> {
    if proof.fri_whir.layer0_cap.len() != MERKLE_CAP_LEN
        || proof.fri_whir.layer1_cap.len() != MERKLE_CAP_LEN
        || proof.fri_whir.layer2_cap.len() != MERKLE_CAP_LEN
    {
        return Err(IvcError::InvalidCapLength);
    }
    if proof.fri_whir.queries.len() != FRI_NUM_QUERIES {
        return Err(IvcError::InvalidQueryCount);
    }

    let mut out = Vec::with_capacity(IVC_PROOF_SERIALIZED_BYTES);
    let h = &proof.header;
    out.extend_from_slice(&h.magic.to_le_bytes());
    out.extend_from_slice(&h.version.to_le_bytes());
    out.extend_from_slice(&h.tree_depth.to_le_bytes());
    out.extend_from_slice(&h.start_epoch.to_le_bytes());
    out.extend_from_slice(&h.end_epoch.to_le_bytes());
    out.extend_from_slice(&h.mid_epoch.to_le_bytes());
    out.extend_from_slice(&h.genesis_root);
    out.extend_from_slice(&h.start_state_root);
    out.extend_from_slice(&h.end_state_root);
    out.extend_from_slice(&h.dag_quorum_root);

    let b = &proof.fold_binding;
    out.extend_from_slice(&b.left_commit_root);
    out.extend_from_slice(&b.right_commit_root);
    out.extend_from_slice(&b.mid_state_root);
    for &p in &b.left_eval_point {
        push_ext2(&mut out, p);
    }
    for &p in &b.right_eval_point {
        push_ext2(&mut out, p);
    }
    push_ext2(&mut out, b.left_claimed_eval);
    push_ext2(&mut out, b.right_claimed_eval);

    for &p in &proof.running_claim.eval_point {
        push_ext2(&mut out, p);
    }
    push_ext2(&mut out, proof.running_claim.claimed_eval);

    for &(c0, c2) in &proof.sumcheck.rounds {
        push_ext2(&mut out, c0);
        push_ext2(&mut out, c2);
    }
    push_ext2(&mut out, proof.sumcheck.final_left_eval);
    push_ext2(&mut out, proof.sumcheck.final_right_eval);

    for node in &proof.fri_whir.layer0_cap {
        out.extend_from_slice(node);
    }
    for node in &proof.fri_whir.layer1_cap {
        out.extend_from_slice(node);
    }
    for node in &proof.fri_whir.layer2_cap {
        out.extend_from_slice(node);
    }
    for &coeff in &proof.fri_whir.final_poly {
        push_ext2(&mut out, coeff);
    }
    out.extend_from_slice(&proof.fri_whir.pow_nonce.to_le_bytes());

    for q in &proof.fri_whir.queries {
        for &v in &q.coset0 {
            push_ext2(&mut out, v);
        }
        for node in &q.auth0 {
            out.extend_from_slice(node);
        }
        for &v in &q.coset1 {
            push_ext2(&mut out, v);
        }
        for node in &q.auth1 {
            out.extend_from_slice(node);
        }
        for &v in &q.coset2 {
            push_ext2(&mut out, v);
        }
    }

    if out.len() != IVC_PROOF_SERIALIZED_BYTES || out.len() > MAX_IVC_PROOF_BYTES {
        return Err(IvcError::MalformedProofLength);
    }
    Ok(out)
}

pub fn deserialize_proof(bytes: &[u8]) -> Result<EpochIvcProof, IvcError> {
    if bytes.len() != IVC_PROOF_SERIALIZED_BYTES {
        return Err(IvcError::MalformedProofLength);
    }
    let mut pos = 0usize;
    let header = EpochIvcHeader {
        magic: read_u32_le(bytes, &mut pos)?,
        version: read_u16_le(bytes, &mut pos)?,
        tree_depth: read_u16_le(bytes, &mut pos)?,
        start_epoch: read_u64_le(bytes, &mut pos)?,
        end_epoch: read_u64_le(bytes, &mut pos)?,
        mid_epoch: read_u64_le(bytes, &mut pos)?,
        genesis_root: read_arr_32(bytes, &mut pos)?,
        start_state_root: read_arr_32(bytes, &mut pos)?,
        end_state_root: read_arr_32(bytes, &mut pos)?,
        dag_quorum_root: read_arr_32(bytes, &mut pos)?,
    };

    let fold_binding = FoldBindingSummary {
        left_commit_root: read_arr_32(bytes, &mut pos)?,
        right_commit_root: read_arr_32(bytes, &mut pos)?,
        mid_state_root: read_arr_32(bytes, &mut pos)?,
        left_eval_point: read_point(bytes, &mut pos)?,
        right_eval_point: read_point(bytes, &mut pos)?,
        left_claimed_eval: read_ext2(bytes, &mut pos)?,
        right_claimed_eval: read_ext2(bytes, &mut pos)?,
    };

    let running_claim = RunningAccumulatorClaim {
        eval_point: read_point(bytes, &mut pos)?,
        claimed_eval: read_ext2(bytes, &mut pos)?,
    };

    let mut rounds = [(Fp61Ext2::ZERO, Fp61Ext2::ZERO); NU_VARS];
    for slot in &mut rounds {
        let c0 = read_ext2(bytes, &mut pos)?;
        let c2 = read_ext2(bytes, &mut pos)?;
        *slot = (c0, c2);
    }
    let final_left_eval = read_ext2(bytes, &mut pos)?;
    let final_right_eval = read_ext2(bytes, &mut pos)?;
    let sumcheck = FoldSumCheckProof {
        rounds,
        final_left_eval,
        final_right_eval,
    };

    let mut layer0_cap = Vec::with_capacity(MERKLE_CAP_LEN);
    for _ in 0..MERKLE_CAP_LEN {
        layer0_cap.push(read_arr_32(bytes, &mut pos)?);
    }
    let mut layer1_cap = Vec::with_capacity(MERKLE_CAP_LEN);
    for _ in 0..MERKLE_CAP_LEN {
        layer1_cap.push(read_arr_32(bytes, &mut pos)?);
    }
    let mut layer2_cap = Vec::with_capacity(MERKLE_CAP_LEN);
    for _ in 0..MERKLE_CAP_LEN {
        layer2_cap.push(read_arr_32(bytes, &mut pos)?);
    }

    let mut final_poly = [Fp61Ext2::ZERO; FINAL_POLY_LEN];
    for slot in &mut final_poly {
        *slot = read_ext2(bytes, &mut pos)?;
    }
    let pow_nonce = read_u64_le(bytes, &mut pos)?;

    let mut queries = Vec::with_capacity(FRI_NUM_QUERIES);
    for _ in 0..FRI_NUM_QUERIES {
        let coset0 = read_coset4(bytes, &mut pos)?;
        let mut auth0 = [[0u8; 32]; AUTH_LEN_LAYER_0];
        for node in &mut auth0 {
            *node = read_arr_32(bytes, &mut pos)?;
        }
        let coset1 = read_coset4(bytes, &mut pos)?;
        let mut auth1 = [[0u8; 32]; AUTH_LEN_LAYER_1];
        for node in &mut auth1 {
            *node = read_arr_32(bytes, &mut pos)?;
        }
        let coset2 = read_coset4(bytes, &mut pos)?;
        queries.push(Fri4QueryOpening {
            coset0,
            auth0,
            coset1,
            auth1,
            coset2,
        });
    }

    if pos != IVC_PROOF_SERIALIZED_BYTES {
        return Err(IvcError::MalformedProofLength);
    }

    Ok(EpochIvcProof {
        header,
        fold_binding,
        running_claim,
        sumcheck,
        fri_whir: Fri4WhirProof {
            layer0_cap,
            layer1_cap,
            layer2_cap,
            final_poly,
            pow_nonce,
            queries,
        },
    })
}

pub fn chunk_ivc_proof(
    session_id: u64,
    proof: &EpochIvcProof,
) -> Result<Vec<IvcWirePayload>, IvcError> {
    let raw = serialize_proof(proof)?;
    let mut frames = Vec::with_capacity(IVC_PROOF_WIRE_CHUNKS);
    for idx in 0..IVC_PROOF_WIRE_CHUNKS {
        let start = idx * IVC_WIRE_MAX_CHUNK_DATA;
        let end = (start + IVC_WIRE_MAX_CHUNK_DATA).min(raw.len());
        let chunk_len = end - start;
        let mut data = [0u8; MAX_WIRE_PAYLOAD_BYTES];
        data[0] = WIRE_SUBKIND_RECURSIVE_IVC;
        data[1] = 0;
        data[2..10].copy_from_slice(&session_id.to_be_bytes());
        data[10..18].copy_from_slice(&proof.header.end_epoch.to_be_bytes());
        data[18..20].copy_from_slice(&(idx as u16).to_be_bytes());
        data[20..22].copy_from_slice(&(IVC_PROOF_WIRE_CHUNKS as u16).to_be_bytes());
        data[22..24].copy_from_slice(&(chunk_len as u16).to_be_bytes());
        data[IVC_WIRE_SUBHEADER_BYTES..IVC_WIRE_SUBHEADER_BYTES + chunk_len]
            .copy_from_slice(&raw[start..end]);
        frames.push(IvcWirePayload {
            wire_kind: WIRE_KIND_ZK_SUMCHECK,
            len: IVC_WIRE_SUBHEADER_BYTES + chunk_len,
            data,
        });
    }
    Ok(frames)
}

pub fn decode_ivc_wire_chunk(payload: &[u8]) -> Result<(IvcWireHeader, &[u8]), IvcError> {
    if payload.len() < IVC_WIRE_SUBHEADER_BYTES {
        return Err(IvcError::WirePayloadTooShort);
    }
    if payload.len() > MAX_WIRE_PAYLOAD_BYTES {
        return Err(IvcError::WirePayloadTooLarge);
    }
    if payload[0] != WIRE_SUBKIND_RECURSIVE_IVC {
        return Err(IvcError::InvalidWireSubKind);
    }
    let flags = payload[1];
    let session_id = u64::from_be_bytes([
        payload[2], payload[3], payload[4], payload[5],
        payload[6], payload[7], payload[8], payload[9],
    ]);
    let end_epoch = u64::from_be_bytes([
        payload[10], payload[11], payload[12], payload[13],
        payload[14], payload[15], payload[16], payload[17],
    ]);
    let chunk_idx = u16::from_be_bytes([payload[18], payload[19]]);
    let total_chunks = u16::from_be_bytes([payload[20], payload[21]]);
    let data_len = u16::from_be_bytes([payload[22], payload[23]]);
    let dlen = usize::from(data_len);
    if dlen > IVC_WIRE_MAX_CHUNK_DATA {
        return Err(IvcError::WirePayloadTooLarge);
    }
    let end = IVC_WIRE_SUBHEADER_BYTES + dlen;
    let body = payload
        .get(IVC_WIRE_SUBHEADER_BYTES..end)
        .ok_or(IvcError::WirePayloadTooShort)?;
    Ok((
        IvcWireHeader {
            session_id,
            end_epoch,
            chunk_idx,
            total_chunks,
            data_len,
            flags,
        },
        body,
    ))
}

#[derive(Clone, Debug)]
pub struct IvcProofReassembler {
    session_id: u64,
    end_epoch: u64,
    received: [bool; IVC_PROOF_WIRE_CHUNKS],
    received_count: usize,
    chunks: Vec<Vec<u8>>,
}

impl IvcProofReassembler {
    pub fn new(session_id: u64, end_epoch: u64) -> Self {
        Self {
            session_id,
            end_epoch,
            received: [false; IVC_PROOF_WIRE_CHUNKS],
            received_count: 0,
            chunks: vec![Vec::new(); IVC_PROOF_WIRE_CHUNKS],
        }
    }

    pub fn push_payload(&mut self, payload: &[u8]) -> Result<bool, IvcError> {
        let (hdr, body) = decode_ivc_wire_chunk(payload)?;
        if hdr.session_id != self.session_id || hdr.end_epoch != self.end_epoch {
            return Err(IvcError::WireSessionMismatch);
        }
        let idx = usize::from(hdr.chunk_idx);
        let total = usize::from(hdr.total_chunks);
        if total != IVC_PROOF_WIRE_CHUNKS || idx >= IVC_PROOF_WIRE_CHUNKS {
            return Err(IvcError::WireChunkOutOfRange);
        }
        if self.received[idx] {
            return Err(IvcError::WireDuplicateChunk);
        }
        self.received[idx] = true;
        self.chunks[idx] = body.to_vec();
        self.received_count += 1;
        Ok(self.received_count == IVC_PROOF_WIRE_CHUNKS)
    }

    pub fn finalize(self) -> Result<EpochIvcProof, IvcError> {
        if self.received_count != IVC_PROOF_WIRE_CHUNKS {
            return Err(IvcError::WireIncompleteProof);
        }
        let mut raw = Vec::with_capacity(IVC_PROOF_SERIALIZED_BYTES);
        for chunk in &self.chunks {
            raw.extend_from_slice(chunk);
        }
        deserialize_proof(&raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::epoch_ivc::{
        fold_epoch_pair, prove_leaf_epoch, verify_genesis_to_epoch, verify_ivc_proof,
        LeafEpochInput,
    };
    use crate::transcript_merkle::blake3_hash_256;
    use crate::RecursiveIvcTelemetry;

    fn make_state_chain(genesis: [u8; 32], count: usize) -> Vec<[u8; 32]> {
        let mut states = Vec::with_capacity(count + 1);
        states.push(genesis);
        for i in 0..count {
            let mut buf = [0u8; 40];
            buf[0..32].copy_from_slice(&states[i]);
            buf[32..40].copy_from_slice(&(i as u64).to_le_bytes());
            states.push(blake3_hash_256(&buf));
        }
        states
    }

    #[test]
    fn golden_roots_order_and_quarter_root_exact() {
        assert_eq!(Fp61Ext2::OMEGA_2048.pow(2048), Fp61Ext2::ONE);
        assert_eq!(Fp61Ext2::OMEGA_2048.pow(512), Fp61Ext2::I_UNIT);
        assert_eq!(Fp61Ext2::OMEGA_512.pow(512), Fp61Ext2::ONE);
        assert_eq!(Fp61Ext2::OMEGA_512.pow(128), Fp61Ext2::I_UNIT);
        assert_eq!(Fp61Ext2::OMEGA_128.pow(128), Fp61Ext2::ONE);
        assert_eq!(Fp61Ext2::OMEGA_128.pow(32), Fp61Ext2::I_UNIT);
        assert_eq!(Fp61Ext2::OMEGA_32.pow(32), Fp61Ext2::ONE);
    }

    #[test]
    fn binary_tree_4_epoch_ivc_fold_wire_and_tamper_reject() -> Result<(), IvcError> {
        let genesis = blake3_hash_256(b"planetarymesh:genesis:ivc");
        let states = make_state_chain(genesis, 4);

        let mut leaves = Vec::with_capacity(4);
        for e in 0..4usize {
            let input = LeafEpochInput {
                epoch_index: e as u64,
                genesis_root: genesis,
                start_state_root: states[e],
                end_state_root: states[e + 1],
                dag_quorum_root: blake3_hash_256(&[e as u8; 32]),
                trace_digest: blake3_hash_256(&[(e as u8) + 0x40; 32]),
            };
            leaves.push(prove_leaf_epoch(&input)?);
        }

        let (p01, w01) = fold_epoch_pair(&leaves[0].0, &leaves[0].1, &leaves[1].0, &leaves[1].1)?;
        let (p23, w23) = fold_epoch_pair(&leaves[2].0, &leaves[2].1, &leaves[3].0, &leaves[3].1)?;
        let (root_proof, _) = fold_epoch_pair(&p01, &w01, &p23, &w23)?;

        assert_eq!(root_proof.header.tree_depth, 2);
        assert_eq!(root_proof.header.start_epoch, 0);
        assert_eq!(root_proof.header.end_epoch, 3);
        assert_eq!(root_proof.header.end_state_root, states[4]);

        let raw_bytes = serialize_proof(&root_proof)?;
        assert_eq!(raw_bytes.len(), IVC_PROOF_SERIALIZED_BYTES);
        assert!(raw_bytes.len() <= MAX_IVC_PROOF_BYTES);

        let session_id = 0x504D_0024_0000_0001u64;
        let frames = chunk_ivc_proof(session_id, &root_proof)?;
        assert_eq!(frames.len(), IVC_PROOF_WIRE_CHUNKS);
        let mut reasm = IvcProofReassembler::new(session_id, 3);
        let mut complete = false;
        for f in &frames {
            assert_eq!(f.wire_kind, WIRE_KIND_ZK_SUMCHECK);
            assert!(f.len <= MAX_WIRE_PAYLOAD_BYTES);
            complete = reasm.push_payload(f.as_slice())?;
        }
        assert!(complete);
        let decoded = reasm.finalize()?;
        assert_eq!(decoded, root_proof);

        verify_genesis_to_epoch(&decoded, &genesis, 3)?;

        let mut tel = RecursiveIvcTelemetry::new();
        tel.leaf_proofs_generated = 4;
        tel.tree_folds_completed = 3;
        tel.record_verified_epoch(3, decoded.header.tree_depth, raw_bytes.len());
        assert_eq!(tel.to_sab_cl10_words()[4], 3);
        assert_eq!(tel.to_sab_cl10_words()[6], IVC_PROOF_SERIALIZED_BYTES as i32);

        let mut forged_claim = decoded.clone();
        forged_claim.running_claim.claimed_eval =
            forged_claim.running_claim.claimed_eval.add(Fp61Ext2::ONE);
        assert_eq!(verify_ivc_proof(&forged_claim), Err(IvcError::RunningClaimMismatch));

        let mut forged_fri = decoded.clone();
        forged_fri.fri_whir.queries[0].coset0[0] =
            forged_fri.fri_whir.queries[0].coset0[0].add(Fp61Ext2::ONE);
        assert_eq!(
            verify_ivc_proof(&forged_fri),
            Err(IvcError::MerkleCapVerificationFailed)
        );

        let mut forged_pow = decoded;
        forged_pow.fri_whir.pow_nonce = forged_pow.fri_whir.pow_nonce.wrapping_add(1);
        assert!(verify_ivc_proof(&forged_pow).is_err());

        let bad_fold = fold_epoch_pair(&leaves[0].0, &leaves[0].1, &leaves[2].0, &leaves[2].1);
        assert_eq!(bad_fold, Err(IvcError::EpochDiscontinuity));
        Ok(())
    }
}