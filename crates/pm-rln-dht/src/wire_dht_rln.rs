use alloc::vec::Vec;

use crate::pq_kademlia_table::{KAD_ID_BYTES, NodeId256};
use crate::zk_rln_nullifier::RlnProofSignal;
use crate::{
    IPV6_MIN_MTU_BYTES, RlnDhtError, WIRE_HEADER_BYTES, WIRE_KIND_CONSENSUS_PROOF,
    WIRE_MAX_FRAME_BYTES, WIRE_MAX_PAYLOAD_BYTES, WIRE_SUBKIND_ZK_RLN_DHT,
};

pub const DHT_RLN_WIRE_MAGIC_BE: u32 = 0x504D_5752;
pub const DHT_RLN_WIRE_VERSION: u8 = 1;
pub const DHT_RLN_PAYLOAD_HEADER_BYTES: usize = 80;
pub const DHT_RLN_MAX_BODY_BYTES: usize = WIRE_MAX_PAYLOAD_BYTES - DHT_RLN_PAYLOAD_HEADER_BYTES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DhtRlnMsgType {
    FindNodeQuery,
    RlnSignalBroadcast,
    SybilSlashProof,
}

impl DhtRlnMsgType {
    pub const fn to_u8(self) -> u8 {
        match self {
            Self::FindNodeQuery => 1,
            Self::RlnSignalBroadcast => 2,
            Self::SybilSlashProof => 3,
        }
    }

    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::FindNodeQuery),
            2 => Some(Self::RlnSignalBroadcast),
            3 => Some(Self::SybilSlashProof),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DhtRlnWireEnvelope {
    pub msg_type: DhtRlnMsgType,
    pub target_id: NodeId256,
    pub signal: RlnProofSignal,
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

pub fn encode_dht_rln_wire_frame(
    session_id: u64,
    sequence: u64,
    env: DhtRlnWireEnvelope,
    body: &[u8],
) -> Result<Vec<u8>, RlnDhtError> {
    if body.len() > DHT_RLN_MAX_BODY_BYTES || usize::from(env.body_len) != body.len() {
        return Err(RlnDhtError::PayloadExceedsMtu);
    }
    let payload_len = DHT_RLN_PAYLOAD_HEADER_BYTES + body.len();
    if payload_len > WIRE_MAX_PAYLOAD_BYTES {
        return Err(RlnDhtError::PayloadExceedsMtu);
    }
    let frame_len = WIRE_HEADER_BYTES + payload_len;
    if frame_len > WIRE_MAX_FRAME_BYTES || frame_len >= IPV6_MIN_MTU_BYTES {
        return Err(RlnDhtError::PayloadExceedsMtu);
    }

    let mut frame = Vec::with_capacity(frame_len);
    frame.extend_from_slice(&DHT_RLN_WIRE_MAGIC_BE.to_be_bytes());
    frame.push(DHT_RLN_WIRE_VERSION);
    frame.push(WIRE_KIND_CONSENSUS_PROOF);
    frame.extend_from_slice(&(payload_len as u16).to_be_bytes());
    frame.extend_from_slice(&sequence.to_be_bytes());
    frame.extend_from_slice(&session_id.to_be_bytes());
    let crc = fnv1a_bytes(&frame[0..24]);
    frame.extend_from_slice(&crc.to_be_bytes());
    frame.extend_from_slice(&0u32.to_be_bytes());

    frame.push(WIRE_SUBKIND_ZK_RLN_DHT);
    frame.push(env.msg_type.to_u8());
    frame.extend_from_slice(&env.body_len.to_be_bytes());
    frame.extend_from_slice(&0u32.to_be_bytes());
    frame.extend_from_slice(&env.target_id.0);
    frame.extend_from_slice(&env.signal.epoch.to_be_bytes());
    frame.extend_from_slice(&env.signal.nullifier.to_be_bytes());
    frame.extend_from_slice(&env.signal.x_signal.to_be_bytes());
    frame.extend_from_slice(&env.signal.y_share.to_be_bytes());
    frame.extend_from_slice(&env.signal.identity_commitment.to_be_bytes());
    frame.extend_from_slice(body);
    Ok(frame)
}

pub fn decode_dht_rln_wire_frame(
    frame: &[u8],
) -> Result<(u64, u64, DhtRlnWireEnvelope, &[u8]), RlnDhtError> {
    if frame.len() < WIRE_HEADER_BYTES + DHT_RLN_PAYLOAD_HEADER_BYTES
        || frame.len() > WIRE_MAX_FRAME_BYTES
    {
        return Err(RlnDhtError::InvalidWireHeader);
    }
    let magic = u32::from_be_bytes([frame[0], frame[1], frame[2], frame[3]]);
    if magic != DHT_RLN_WIRE_MAGIC_BE
        || frame[4] != DHT_RLN_WIRE_VERSION
        || frame[5] != WIRE_KIND_CONSENSUS_PROOF
    {
        return Err(RlnDhtError::InvalidWireHeader);
    }
    let payload_len = usize::from(u16::from_be_bytes([frame[6], frame[7]]));
    if payload_len > WIRE_MAX_PAYLOAD_BYTES || WIRE_HEADER_BYTES + payload_len != frame.len() {
        return Err(RlnDhtError::InvalidWireHeader);
    }
    let sequence = u64::from_be_bytes([
        frame[8], frame[9], frame[10], frame[11], frame[12], frame[13], frame[14], frame[15],
    ]);
    let session_id = u64::from_be_bytes([
        frame[16], frame[17], frame[18], frame[19], frame[20], frame[21], frame[22], frame[23],
    ]);
    let crc = u32::from_be_bytes([frame[24], frame[25], frame[26], frame[27]]);
    if crc != fnv1a_bytes(&frame[0..24]) {
        return Err(RlnDhtError::InvalidWireHeader);
    }

    let p = &frame[WIRE_HEADER_BYTES..];
    if p[0] != WIRE_SUBKIND_ZK_RLN_DHT {
        return Err(RlnDhtError::InvalidWireHeader);
    }
    let msg_type = DhtRlnMsgType::from_u8(p[1]).ok_or(RlnDhtError::InvalidWireHeader)?;
    let body_len = u16::from_be_bytes([p[2], p[3]]);
    let mut target_bytes = [0u8; KAD_ID_BYTES];
    target_bytes.copy_from_slice(&p[8..40]);

    let signal = RlnProofSignal {
        epoch: u64::from_be_bytes([p[40], p[41], p[42], p[43], p[44], p[45], p[46], p[47]]),
        nullifier: u64::from_be_bytes([p[48], p[49], p[50], p[51], p[52], p[53], p[54], p[55]]),
        x_signal: u64::from_be_bytes([p[56], p[57], p[58], p[59], p[60], p[61], p[62], p[63]]),
        y_share: u64::from_be_bytes([p[64], p[65], p[66], p[67], p[68], p[69], p[70], p[71]]),
        identity_commitment: u64::from_be_bytes([
            p[72], p[73], p[74], p[75], p[76], p[77], p[78], p[79],
        ]),
    };

    let body = &p[DHT_RLN_PAYLOAD_HEADER_BYTES..];
    if usize::from(body_len) != body.len() {
        return Err(RlnDhtError::InvalidWireHeader);
    }
    Ok((
        session_id,
        sequence,
        DhtRlnWireEnvelope {
            msg_type,
            target_id: NodeId256(target_bytes),
            signal,
            body_len,
        },
        body,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zk_rln_nullifier::{P61, generate_rln_signal};

    #[test]
    fn verify_wire_kind10_subkind0x06_dht_rln_roundtrip() -> Result<(), RlnDhtError> {
        let sig = generate_rln_signal(0x1234_5678_9ABC_DEF0 % P61, 44, b"find-node-peer")?;
        let env = DhtRlnWireEnvelope {
            msg_type: DhtRlnMsgType::FindNodeQuery,
            target_id: NodeId256([0xABu8; 32]),
            signal: sig,
            body_len: 16,
        };
        let body = [0x44u8; 16];
        let frame = encode_dht_rln_wire_frame(0xAD44_0001, 5, env, &body)?;
        assert_eq!(frame.len(), 32 + 80 + 16);
        assert!(frame.len() <= WIRE_MAX_FRAME_BYTES);
        assert!(frame.len() < IPV6_MIN_MTU_BYTES);
        assert_eq!(frame[5], WIRE_KIND_CONSENSUS_PROOF);
        assert_eq!(frame[32], WIRE_SUBKIND_ZK_RLN_DHT);

        let (sid, seq, dec_env, dec_body) = decode_dht_rln_wire_frame(&frame)?;
        assert_eq!(sid, 0xAD44_0001);
        assert_eq!(seq, 5);
        assert_eq!(dec_env, env);
        assert_eq!(dec_body, &body);

        let mut bad = frame.clone();
        bad[24] ^= 1;
        assert_eq!(
            decode_dht_rln_wire_frame(&bad),
            Err(RlnDhtError::InvalidWireHeader)
        );
        Ok(())
    }

    #[test]
    fn adv_dht_rln_wire_rejects_oversize_body_and_invalid_msg_type() -> Result<(), RlnDhtError> {
        let sig = generate_rln_signal(777, 1, b"adv-rln")?;
        let max_body = [0xABu8; DHT_RLN_MAX_BODY_BYTES];
        let env = DhtRlnWireEnvelope {
            msg_type: DhtRlnMsgType::SybilSlashProof,
            target_id: NodeId256([0x11u8; 32]),
            signal: sig,
            body_len: DHT_RLN_MAX_BODY_BYTES as u16,
        };
        let frame = encode_dht_rln_wire_frame(9, 1, env, &max_body)?;
        assert_eq!(frame.len(), WIRE_MAX_FRAME_BYTES);
        let mut bad_msg = frame.clone();
        bad_msg[WIRE_HEADER_BYTES + 1] = 9;
        assert_eq!(decode_dht_rln_wire_frame(&bad_msg), Err(RlnDhtError::InvalidWireHeader));
        let mut bad_sub = frame;
        bad_sub[WIRE_HEADER_BYTES] ^= 0xFF;
        assert_eq!(decode_dht_rln_wire_frame(&bad_sub), Err(RlnDhtError::InvalidWireHeader));
        let over = [0u8; DHT_RLN_MAX_BODY_BYTES + 1];
        let over_env = DhtRlnWireEnvelope {
            body_len: over.len() as u16,
            ..env
        };
        assert_eq!(
            encode_dht_rln_wire_frame(9, 1, over_env, &over),
            Err(RlnDhtError::PayloadExceedsMtu)
        );
        Ok(())
    }
}