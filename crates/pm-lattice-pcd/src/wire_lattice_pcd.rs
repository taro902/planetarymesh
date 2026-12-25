use alloc::vec::Vec;

use crate::{
    IPV6_MIN_MTU_BYTES, LatticePcdError, WIRE_HEADER_BYTES, WIRE_KIND_CONSENSUS_PROOF,
    WIRE_MAX_FRAME_BYTES, WIRE_MAX_PAYLOAD_BYTES, WIRE_SUBKIND_LATTICEFOLD_PCD,
};

pub const LATTICE_PCD_WIRE_MAGIC_BE: u32 = 0x504D_574C;
pub const LATTICE_PCD_WIRE_VERSION: u8 = 1;
pub const LATTICE_PCD_PAYLOAD_HEADER_BYTES: usize = 72;
pub const LATTICE_PCD_MAX_BODY_BYTES: usize =
    WIRE_MAX_PAYLOAD_BYTES - LATTICE_PCD_PAYLOAD_HEADER_BYTES;

const _: () = {
    assert!(LATTICE_PCD_PAYLOAD_HEADER_BYTES == 72);
    assert!(LATTICE_PCD_MAX_BODY_BYTES == 1_048);
    assert!(WIRE_HEADER_BYTES + LATTICE_PCD_PAYLOAD_HEADER_BYTES + LATTICE_PCD_MAX_BODY_BYTES == WIRE_MAX_FRAME_BYTES);
    assert!(WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES);
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatticePcdMsgType {
    FoldCommitmentBatch,
    FoldProofFragment,
    FoldVerificationAck,
}

impl LatticePcdMsgType {
    pub const fn to_u8(self) -> u8 {
        match self {
            Self::FoldCommitmentBatch => 1,
            Self::FoldProofFragment => 2,
            Self::FoldVerificationAck => 3,
        }
    }

    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::FoldCommitmentBatch),
            2 => Some(Self::FoldProofFragment),
            3 => Some(Self::FoldVerificationAck),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatticePcdWireEnvelope {
    pub msg_type: LatticePcdMsgType,
    pub depth: u32,
    pub epoch_id: u64,
    pub start_leaf: u64,
    pub end_leaf: u64,
    pub commitment_digest: [u8; 32],
    pub fold_arity: u32,
    pub folded_norm: u16,
    pub body_len: u16,
}

fn fnv1a_bytes(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811C_9DC5;
    for &b in bytes {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

pub fn encode_lattice_pcd_wire_frame(
    session_id: u64,
    sequence: u64,
    env: LatticePcdWireEnvelope,
    body: &[u8],
) -> Result<Vec<u8>, LatticePcdError> {
    if body.len() > LATTICE_PCD_MAX_BODY_BYTES || usize::from(env.body_len) != body.len() {
        return Err(LatticePcdError::PayloadExceedsMtu);
    }
    let payload_len = LATTICE_PCD_PAYLOAD_HEADER_BYTES + body.len();
    if payload_len > WIRE_MAX_PAYLOAD_BYTES {
        return Err(LatticePcdError::PayloadExceedsMtu);
    }
    let frame_len = WIRE_HEADER_BYTES + payload_len;
    if frame_len > WIRE_MAX_FRAME_BYTES || frame_len >= IPV6_MIN_MTU_BYTES {
        return Err(LatticePcdError::PayloadExceedsMtu);
    }

    let mut frame = Vec::with_capacity(frame_len);
    frame.extend_from_slice(&LATTICE_PCD_WIRE_MAGIC_BE.to_be_bytes());
    frame.push(LATTICE_PCD_WIRE_VERSION);
    frame.push(WIRE_KIND_CONSENSUS_PROOF);
    frame.extend_from_slice(&(payload_len as u16).to_be_bytes());
    frame.extend_from_slice(&sequence.to_be_bytes());
    frame.extend_from_slice(&session_id.to_be_bytes());
    let crc = fnv1a_bytes(&frame[0..24]);
    frame.extend_from_slice(&crc.to_be_bytes());
    frame.extend_from_slice(&0u32.to_be_bytes());

    frame.push(WIRE_SUBKIND_LATTICEFOLD_PCD);
    frame.push(env.msg_type.to_u8());
    frame.extend_from_slice(&env.body_len.to_be_bytes());
    frame.extend_from_slice(&env.depth.to_be_bytes());
    frame.extend_from_slice(&env.epoch_id.to_be_bytes());
    frame.extend_from_slice(&env.start_leaf.to_be_bytes());
    frame.extend_from_slice(&env.end_leaf.to_be_bytes());
    frame.extend_from_slice(&env.commitment_digest);
    frame.extend_from_slice(&env.fold_arity.to_be_bytes());
    frame.extend_from_slice(&env.folded_norm.to_be_bytes());
    frame.extend_from_slice(&0u16.to_be_bytes());
    frame.extend_from_slice(body);
    Ok(frame)
}

pub fn decode_lattice_pcd_wire_frame(
    frame: &[u8],
) -> Result<(u64, u64, LatticePcdWireEnvelope, &[u8]), LatticePcdError> {
    if frame.len() < WIRE_HEADER_BYTES + LATTICE_PCD_PAYLOAD_HEADER_BYTES
        || frame.len() > WIRE_MAX_FRAME_BYTES
    {
        return Err(LatticePcdError::InvalidWireHeader);
    }
    let magic = u32::from_be_bytes([frame[0], frame[1], frame[2], frame[3]]);
    if magic != LATTICE_PCD_WIRE_MAGIC_BE
        || frame[4] != LATTICE_PCD_WIRE_VERSION
        || frame[5] != WIRE_KIND_CONSENSUS_PROOF
    {
        return Err(LatticePcdError::InvalidWireHeader);
    }
    let payload_len = usize::from(u16::from_be_bytes([frame[6], frame[7]]));
    if payload_len > WIRE_MAX_PAYLOAD_BYTES || WIRE_HEADER_BYTES + payload_len != frame.len() {
        return Err(LatticePcdError::InvalidWireHeader);
    }
    let sequence = u64::from_be_bytes([
        frame[8], frame[9], frame[10], frame[11], frame[12], frame[13], frame[14], frame[15],
    ]);
    let session_id = u64::from_be_bytes([
        frame[16], frame[17], frame[18], frame[19], frame[20], frame[21], frame[22], frame[23],
    ]);
    let crc = u32::from_be_bytes([frame[24], frame[25], frame[26], frame[27]]);
    if crc != fnv1a_bytes(&frame[0..24]) {
        return Err(LatticePcdError::InvalidWireHeader);
    }

    let p = &frame[WIRE_HEADER_BYTES..];
    if p[0] != WIRE_SUBKIND_LATTICEFOLD_PCD {
        return Err(LatticePcdError::InvalidWireHeader);
    }
    let msg_type = LatticePcdMsgType::from_u8(p[1]).ok_or(LatticePcdError::InvalidWireHeader)?;
    let body_len = u16::from_be_bytes([p[2], p[3]]);
    let depth = u32::from_be_bytes([p[4], p[5], p[6], p[7]]);
    let epoch_id = u64::from_be_bytes([p[8], p[9], p[10], p[11], p[12], p[13], p[14], p[15]]);
    let start_leaf =
        u64::from_be_bytes([p[16], p[17], p[18], p[19], p[20], p[21], p[22], p[23]]);
    let end_leaf =
        u64::from_be_bytes([p[24], p[25], p[26], p[27], p[28], p[29], p[30], p[31]]);
    let mut commitment_digest = [0u8; 32];
    commitment_digest.copy_from_slice(&p[32..64]);
    let fold_arity = u32::from_be_bytes([p[64], p[65], p[66], p[67]]);
    let folded_norm = u16::from_be_bytes([p[68], p[69]]);
    if p[70] != 0 || p[71] != 0 {
        return Err(LatticePcdError::InvalidWireHeader);
    }

    let body = &p[LATTICE_PCD_PAYLOAD_HEADER_BYTES..];
    if usize::from(body_len) != body.len() {
        return Err(LatticePcdError::InvalidWireHeader);
    }
    Ok((
        session_id,
        sequence,
        LatticePcdWireEnvelope {
            msg_type,
            depth,
            epoch_id,
            start_leaf,
            end_leaf,
            commitment_digest,
            fold_arity,
            folded_norm,
            body_len,
        },
        body,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FOLD_ARITY_16, LEAVES_DEPTH_4};

    #[test]
    fn verify_wire_kind10_subkind0x05_roundtrip_and_mtu() -> Result<(), LatticePcdError> {
        let env = LatticePcdWireEnvelope {
            msg_type: LatticePcdMsgType::FoldProofFragment,
            depth: 4,
            epoch_id: 46,
            start_leaf: 0,
            end_leaf: LEAVES_DEPTH_4,
            commitment_digest: [0x5Au8; 32],
            fold_arity: FOLD_ARITY_16 as u32,
            folded_norm: 15,
            body_len: 64,
        };
        let body = [0x46u8; 64];
        let frame = encode_lattice_pcd_wire_frame(0x504D_0046, 9, env, &body)?;
        assert_eq!(frame.len(), 32 + 72 + 64);
        assert!(frame.len() <= WIRE_MAX_FRAME_BYTES);
        assert!(frame.len() < IPV6_MIN_MTU_BYTES);
        assert_eq!(frame[5], WIRE_KIND_CONSENSUS_PROOF);
        assert_eq!(frame[32], WIRE_SUBKIND_LATTICEFOLD_PCD);

        let (sid, seq, dec_env, dec_body) = decode_lattice_pcd_wire_frame(&frame)?;
        assert_eq!(sid, 0x504D_0046);
        assert_eq!(seq, 9);
        assert_eq!(dec_env, env);
        assert_eq!(dec_body, &body);

        let max_env = LatticePcdWireEnvelope {
            body_len: LATTICE_PCD_MAX_BODY_BYTES as u16,
            ..env
        };
        let max_body = [0x11u8; LATTICE_PCD_MAX_BODY_BYTES];
        let max_frame = encode_lattice_pcd_wire_frame(1, 2, max_env, &max_body)?;
        assert_eq!(max_frame.len(), WIRE_MAX_FRAME_BYTES);
        assert!(max_frame.len() < IPV6_MIN_MTU_BYTES);

        let too_big = [0x22u8; LATTICE_PCD_MAX_BODY_BYTES + 1];
        assert_eq!(
            encode_lattice_pcd_wire_frame(1, 2, max_env, &too_big),
            Err(LatticePcdError::PayloadExceedsMtu)
        );

        let mut bad_crc = frame.clone();
        bad_crc[24] ^= 1;
        assert_eq!(
            decode_lattice_pcd_wire_frame(&bad_crc),
            Err(LatticePcdError::InvalidWireHeader)
        );
        let mut bad_subkind = frame.clone();
        bad_subkind[32] = 0x06;
        assert_eq!(
            decode_lattice_pcd_wire_frame(&bad_subkind),
            Err(LatticePcdError::InvalidWireHeader)
        );
        Ok(())
    }

    #[test]
    fn adv_lattice_wire_rejects_nonzero_reserved_and_length_mismatch() -> Result<(), LatticePcdError> {
        let env = LatticePcdWireEnvelope {
            msg_type: LatticePcdMsgType::FoldVerificationAck,
            depth: 2,
            epoch_id: 7,
            start_leaf: 0,
            end_leaf: 256,
            commitment_digest: [0x22u8; 32],
            fold_arity: 16,
            folded_norm: 9,
            body_len: 4,
        };
        let frame = encode_lattice_pcd_wire_frame(1, 2, env, &[1, 2, 3, 4])?;
        let mut bad_res = frame.clone();
        bad_res[WIRE_HEADER_BYTES + 70] = 1;
        assert_eq!(
            decode_lattice_pcd_wire_frame(&bad_res),
            Err(LatticePcdError::InvalidWireHeader)
        );
        let mut bad_msg = frame.clone();
        bad_msg[WIRE_HEADER_BYTES + 1] = 0;
        assert_eq!(
            decode_lattice_pcd_wire_frame(&bad_msg),
            Err(LatticePcdError::InvalidWireHeader)
        );
        let mut bad_body_len = frame;
        bad_body_len[WIRE_HEADER_BYTES + 3] = 5;
        assert_eq!(
            decode_lattice_pcd_wire_frame(&bad_body_len),
            Err(LatticePcdError::InvalidWireHeader)
        );
        assert_eq!(
            encode_lattice_pcd_wire_frame(1, 2, env, &[1, 2, 3]),
            Err(LatticePcdError::PayloadExceedsMtu)
        );
        Ok(())
    }
}
