use alloc::vec::Vec;

use crate::{
    IPV6_MIN_MTU_BYTES, LoraPirError, WIRE_HEADER_BYTES, WIRE_KIND_EXTENSION, WIRE_MAX_FRAME_BYTES,
    WIRE_MAX_PAYLOAD_BYTES, WIRE_SUBKIND_LORA_PIR_RAG,
};

pub const LORA_PIR_WIRE_MAGIC_BE: u32 = 0x504D_5750;
pub const LORA_PIR_WIRE_VERSION: u8 = 1;
pub const LORA_PIR_PAYLOAD_HEADER_BYTES: usize = 64;
pub const LORA_PIR_MAX_BODY_BYTES: usize = WIRE_MAX_PAYLOAD_BYTES - LORA_PIR_PAYLOAD_HEADER_BYTES;

const _: () = {
    assert!(LORA_PIR_PAYLOAD_HEADER_BYTES == 64);
    assert!(LORA_PIR_MAX_BODY_BYTES == 1_056);
    assert!(WIRE_HEADER_BYTES + LORA_PIR_PAYLOAD_HEADER_BYTES + LORA_PIR_MAX_BODY_BYTES == 1_152);
    assert!(WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES);
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoraPirMsgType {
    MpcGradShare,
    DpfPirQuery,
    DpfPirResponse,
    EpochCommit,
}

impl LoraPirMsgType {
    pub const fn to_u8(self) -> u8 {
        match self {
            Self::MpcGradShare => 1,
            Self::DpfPirQuery => 2,
            Self::DpfPirResponse => 3,
            Self::EpochCommit => 4,
        }
    }

    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::MpcGradShare),
            2 => Some(Self::DpfPirQuery),
            3 => Some(Self::DpfPirResponse),
            4 => Some(Self::EpochCommit),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoraPirWireEnvelope {
    pub msg_type: LoraPirMsgType,
    pub party_id: u16,
    pub shard_count: u16,
    pub epoch: u64,
    pub norm_or_score: u64,
    pub digest: [u8; 32],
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

pub fn encode_lora_pir_wire_frame(
    session_id: u64,
    sequence: u64,
    env: LoraPirWireEnvelope,
    body: &[u8],
) -> Result<Vec<u8>, LoraPirError> {
    if body.len() > LORA_PIR_MAX_BODY_BYTES || usize::from(env.body_len) != body.len() {
        return Err(LoraPirError::PayloadExceedsMtu);
    }
    let payload_len = LORA_PIR_PAYLOAD_HEADER_BYTES + body.len();
    if payload_len > WIRE_MAX_PAYLOAD_BYTES {
        return Err(LoraPirError::PayloadExceedsMtu);
    }
    let frame_len = WIRE_HEADER_BYTES + payload_len;
    if frame_len > WIRE_MAX_FRAME_BYTES || frame_len >= IPV6_MIN_MTU_BYTES {
        return Err(LoraPirError::PayloadExceedsMtu);
    }

    let mut frame = Vec::with_capacity(frame_len);
    frame.extend_from_slice(&LORA_PIR_WIRE_MAGIC_BE.to_be_bytes());
    frame.push(LORA_PIR_WIRE_VERSION);
    frame.push(WIRE_KIND_EXTENSION);
    frame.extend_from_slice(&(payload_len as u16).to_be_bytes());
    frame.extend_from_slice(&sequence.to_be_bytes());
    frame.extend_from_slice(&session_id.to_be_bytes());
    let crc = fnv1a_bytes(&frame[0..24]);
    frame.extend_from_slice(&crc.to_be_bytes());
    frame.extend_from_slice(&0u32.to_be_bytes());

    frame.push(WIRE_SUBKIND_LORA_PIR_RAG);
    frame.push(env.msg_type.to_u8());
    frame.extend_from_slice(&env.body_len.to_be_bytes());
    frame.extend_from_slice(&env.party_id.to_be_bytes());
    frame.extend_from_slice(&env.shard_count.to_be_bytes());
    frame.extend_from_slice(&env.epoch.to_be_bytes());
    frame.extend_from_slice(&env.norm_or_score.to_be_bytes());
    frame.extend_from_slice(&0u64.to_be_bytes());
    frame.extend_from_slice(&env.digest);
    frame.extend_from_slice(body);
    Ok(frame)
}

pub fn decode_lora_pir_wire_frame(
    frame: &[u8],
) -> Result<(u64, u64, LoraPirWireEnvelope, &[u8]), LoraPirError> {
    if frame.len() < WIRE_HEADER_BYTES + LORA_PIR_PAYLOAD_HEADER_BYTES
        || frame.len() > WIRE_MAX_FRAME_BYTES
    {
        return Err(LoraPirError::InvalidWireHeader);
    }
    let magic = u32::from_be_bytes([frame[0], frame[1], frame[2], frame[3]]);
    if magic != LORA_PIR_WIRE_MAGIC_BE
        || frame[4] != LORA_PIR_WIRE_VERSION
        || frame[5] != WIRE_KIND_EXTENSION
    {
        return Err(LoraPirError::InvalidWireHeader);
    }
    let payload_len = usize::from(u16::from_be_bytes([frame[6], frame[7]]));
    if payload_len > WIRE_MAX_PAYLOAD_BYTES || WIRE_HEADER_BYTES + payload_len != frame.len() {
        return Err(LoraPirError::InvalidWireHeader);
    }
    let sequence = u64::from_be_bytes([
        frame[8], frame[9], frame[10], frame[11], frame[12], frame[13], frame[14], frame[15],
    ]);
    let session_id = u64::from_be_bytes([
        frame[16], frame[17], frame[18], frame[19], frame[20], frame[21], frame[22], frame[23],
    ]);
    let crc = u32::from_be_bytes([frame[24], frame[25], frame[26], frame[27]]);
    if crc != fnv1a_bytes(&frame[0..24]) || frame[28..32] != [0, 0, 0, 0] {
        return Err(LoraPirError::InvalidWireHeader);
    }

    let p = &frame[WIRE_HEADER_BYTES..];
    if p[0] != WIRE_SUBKIND_LORA_PIR_RAG {
        return Err(LoraPirError::InvalidWireHeader);
    }
    let msg_type = LoraPirMsgType::from_u8(p[1]).ok_or(LoraPirError::InvalidWireHeader)?;
    let body_len = u16::from_be_bytes([p[2], p[3]]);
    let party_id = u16::from_be_bytes([p[4], p[5]]);
    let shard_count = u16::from_be_bytes([p[6], p[7]]);
    let epoch = u64::from_be_bytes([p[8], p[9], p[10], p[11], p[12], p[13], p[14], p[15]]);
    let norm_or_score =
        u64::from_be_bytes([p[16], p[17], p[18], p[19], p[20], p[21], p[22], p[23]]);
    if p[24..32] != [0u8; 8] {
        return Err(LoraPirError::InvalidWireHeader);
    }
    let mut digest = [0u8; 32];
    digest.copy_from_slice(&p[32..64]);

    let body = &p[LORA_PIR_PAYLOAD_HEADER_BYTES..];
    if usize::from(body_len) != body.len() {
        return Err(LoraPirError::InvalidWireHeader);
    }
    Ok((
        session_id,
        sequence,
        LoraPirWireEnvelope {
            msg_type,
            party_id,
            shard_count,
            epoch,
            norm_or_score,
            digest,
            body_len,
        },
        body,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_kind14_subkind0x0a_roundtrip_and_mtu_bounds() -> Result<(), LoraPirError> {
        const { assert!(LORA_PIR_PAYLOAD_HEADER_BYTES == 64); }
        const { assert!(LORA_PIR_MAX_BODY_BYTES == 1_056); }
        const { assert!(WIRE_MAX_FRAME_BYTES < IPV6_MIN_MTU_BYTES); }

        for &msg_type in &[
            LoraPirMsgType::MpcGradShare,
            LoraPirMsgType::DpfPirQuery,
            LoraPirMsgType::DpfPirResponse,
            LoraPirMsgType::EpochCommit,
        ] {
            let env = LoraPirWireEnvelope {
                msg_type,
                party_id: 1,
                shard_count: 64,
                epoch: 47,
                norm_or_score: 0x0001_0000_0000_1234,
                digest: [0xA5u8; 32],
                body_len: 32,
            };
            let body = [0x5Au8; 32];
            let frame = encode_lora_pir_wire_frame(0xAD47_0001, 9, env, &body)?;
            assert_eq!(frame.len(), 32 + 64 + 32);
            assert!(frame.len() <= WIRE_MAX_FRAME_BYTES);
            assert!(frame.len() < IPV6_MIN_MTU_BYTES);
            assert_eq!(frame[5], WIRE_KIND_EXTENSION);
            assert_eq!(frame[32], WIRE_SUBKIND_LORA_PIR_RAG);

            let (sid, seq, dec_env, dec_body) = decode_lora_pir_wire_frame(&frame)?;
            assert_eq!(sid, 0xAD47_0001);
            assert_eq!(seq, 9);
            assert_eq!(dec_env, env);
            assert_eq!(dec_body, &body);
        }

        let max_body = [0x33u8; LORA_PIR_MAX_BODY_BYTES];
        let max_env = LoraPirWireEnvelope {
            msg_type: LoraPirMsgType::DpfPirResponse,
            party_id: 0,
            shard_count: 64,
            epoch: 47,
            norm_or_score: 99,
            digest: [0x11u8; 32],
            body_len: LORA_PIR_MAX_BODY_BYTES as u16,
        };
        let max_frame = encode_lora_pir_wire_frame(1, 2, max_env, &max_body)?;
        assert_eq!(max_frame.len(), WIRE_MAX_FRAME_BYTES);
        let (_, _, dec_max, dec_max_body) = decode_lora_pir_wire_frame(&max_frame)?;
        assert_eq!(dec_max, max_env);
        assert_eq!(dec_max_body, &max_body[..]);

        let oversized = [0u8; LORA_PIR_MAX_BODY_BYTES + 1];
        let bad_env = LoraPirWireEnvelope {
            body_len: oversized.len() as u16,
            ..max_env
        };
        assert_eq!(
            encode_lora_pir_wire_frame(1, 2, bad_env, &oversized),
            Err(LoraPirError::PayloadExceedsMtu)
        );
        Ok(())
    }

    #[test]
    fn wire_rejects_corrupted_headers_and_subkind() -> Result<(), LoraPirError> {
        let env = LoraPirWireEnvelope {
            msg_type: LoraPirMsgType::EpochCommit,
            party_id: 0,
            shard_count: 16,
            epoch: 1,
            norm_or_score: 123,
            digest: [0x44u8; 32],
            body_len: 8,
        };
        let frame = encode_lora_pir_wire_frame(7, 8, env, &[1, 2, 3, 4, 5, 6, 7, 8])?;

        for &idx in &[0usize, 4, 5, 24, 28, 32, 33, 56] {
            let mut bad = frame.clone();
            bad[idx] ^= 0xFF;
            assert_eq!(
                decode_lora_pir_wire_frame(&bad),
                Err(LoraPirError::InvalidWireHeader)
            );
        }
        assert_eq!(
            decode_lora_pir_wire_frame(&frame[0..frame.len() - 1]),
            Err(LoraPirError::InvalidWireHeader)
        );
        assert_eq!(
            decode_lora_pir_wire_frame(&frame[0..16]),
            Err(LoraPirError::InvalidWireHeader)
        );
        Ok(())
    }

    #[test]
    fn adv_lora_pir_wire_rejects_len_mismatch_and_invalid_msg_type() -> Result<(), LoraPirError> {
        let env = LoraPirWireEnvelope {
            msg_type: LoraPirMsgType::DpfPirQuery,
            party_id: 0,
            shard_count: 8,
            epoch: 2,
            norm_or_score: 0,
            digest: [0x99u8; 32],
            body_len: 4,
        };
        assert_eq!(
            encode_lora_pir_wire_frame(1, 2, env, &[1, 2, 3]),
            Err(LoraPirError::PayloadExceedsMtu)
        );
        let frame = encode_lora_pir_wire_frame(1, 2, env, &[1, 2, 3, 4])?;
        let mut bad_type = frame.clone();
        bad_type[WIRE_HEADER_BYTES + 1] = 0;
        assert_eq!(
            decode_lora_pir_wire_frame(&bad_type),
            Err(LoraPirError::InvalidWireHeader)
        );
        let mut bad_pad = frame;
        bad_pad[WIRE_HEADER_BYTES + 24] = 1;
        assert_eq!(
            decode_lora_pir_wire_frame(&bad_pad),
            Err(LoraPirError::InvalidWireHeader)
        );
        Ok(())
    }
}
