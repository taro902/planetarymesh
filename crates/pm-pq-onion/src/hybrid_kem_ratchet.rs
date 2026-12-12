use core::hint::black_box;

use crate::{
    MAX_WIRE_PAYLOAD, MLKEM768_CT_BYTES, MLKEM768_SS_BYTES, PqOnionError, WIRE_SUBKIND_PQ_ONION,
    blake3_hash_32,
};

pub const MSG_HYBRID_KEM_HANDSHAKE: u8 = 0x01;
pub const HYBRID_KEM_SUBHEADER_LEN: usize = 24;
pub const HYBRID_KEM_FRAME_LEN: usize = HYBRID_KEM_SUBHEADER_LEN + MLKEM768_CT_BYTES;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HybridKemInitFrame {
    pub session_id: u64,
    pub epoch: u32,
    pub sender_node: u32,
    pub x25519_ephemeral_tag: [u8; 6],
    pub mlkem768_ct: [u8; MLKEM768_CT_BYTES],
}

impl HybridKemInitFrame {
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, PqOnionError> {
        if HYBRID_KEM_FRAME_LEN > MAX_WIRE_PAYLOAD || out.len() < HYBRID_KEM_FRAME_LEN {
            return Err(PqOnionError::InvalidWireFrame);
        }
        out[0] = WIRE_SUBKIND_PQ_ONION;
        out[1] = MSG_HYBRID_KEM_HANDSHAKE;
        let sb = self.session_id.to_be_bytes();
        let mut i = 0usize;
        while i < 8 {
            out[2 + i] = sb[i];
            i += 1;
        }
        let eb = self.epoch.to_be_bytes();
        out[10] = eb[0];
        out[11] = eb[1];
        out[12] = eb[2];
        out[13] = eb[3];
        let nb = self.sender_node.to_be_bytes();
        out[14] = nb[0];
        out[15] = nb[1];
        out[16] = nb[2];
        out[17] = nb[3];
        let mut t = 0usize;
        while t < 6 {
            out[18 + t] = self.x25519_ephemeral_tag[t];
            t += 1;
        }
        let mut c = 0usize;
        while c < MLKEM768_CT_BYTES {
            out[HYBRID_KEM_SUBHEADER_LEN + c] = self.mlkem768_ct[c];
            c += 1;
        }
        Ok(HYBRID_KEM_FRAME_LEN)
    }

    pub fn decode(inp: &[u8]) -> Result<Self, PqOnionError> {
        if inp.len() != HYBRID_KEM_FRAME_LEN
            || inp[0] != WIRE_SUBKIND_PQ_ONION
            || inp[1] != MSG_HYBRID_KEM_HANDSHAKE
        {
            return Err(PqOnionError::InvalidWireFrame);
        }
        let session_id = u64::from_be_bytes([
            inp[2], inp[3], inp[4], inp[5], inp[6], inp[7], inp[8], inp[9],
        ]);
        let epoch = u32::from_be_bytes([inp[10], inp[11], inp[12], inp[13]]);
        let sender_node = u32::from_be_bytes([inp[14], inp[15], inp[16], inp[17]]);
        let mut x25519_ephemeral_tag = [0u8; 6];
        let mut t = 0usize;
        while t < 6 {
            x25519_ephemeral_tag[t] = inp[18 + t];
            t += 1;
        }
        let mut mlkem768_ct = [0u8; MLKEM768_CT_BYTES];
        let mut c = 0usize;
        while c < MLKEM768_CT_BYTES {
            mlkem768_ct[c] = inp[HYBRID_KEM_SUBHEADER_LEN + c];
            c += 1;
        }
        Ok(Self {
            session_id,
            epoch,
            sender_node,
            x25519_ephemeral_tag,
            mlkem768_ct,
        })
    }
}

pub fn combine_hybrid_kem_secrets(
    mlkem768_ss: &[u8; MLKEM768_SS_BYTES],
    x25519_ss: &[u8; 32],
    transcript_hash: &[u8; 32],
) -> [u8; 32] {
    let mut buf = [0u8; 104];
    buf[0] = b'P';
    buf[1] = b'M';
    buf[2] = b'H';
    buf[3] = b'K';
    buf[4] = b'7';
    buf[5] = b'6';
    buf[6] = b'8';
    buf[7] = b'X';
    let mut i = 0usize;
    while i < 32 {
        buf[8 + i] = mlkem768_ss[i];
        buf[40 + i] = x25519_ss[i];
        buf[72 + i] = transcript_hash[i];
        i += 1;
    }
    blake3_hash_32(&buf)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForwardSecureRatchet {
    chain_key: [u8; 32],
    pub epoch: u64,
}

impl ForwardSecureRatchet {
    pub fn from_hybrid_handshake(
        mlkem768_ss: &[u8; MLKEM768_SS_BYTES],
        x25519_ss: &[u8; 32],
        transcript_hash: &[u8; 32],
    ) -> Self {
        let root = combine_hybrid_kem_secrets(mlkem768_ss, x25519_ss, transcript_hash);
        Self {
            chain_key: root,
            epoch: 0,
        }
    }

    pub fn step_ratchet(&mut self, rekey_entropy: &[u8; 32]) -> [u8; 32] {
        let mut msg_in = [0u8; 76];
        let mut i = 0usize;
        while i < 32 {
            msg_in[i] = self.chain_key[i];
            msg_in[32 + i] = rekey_entropy[i];
            i += 1;
        }
        let eb = self.epoch.to_be_bytes();
        let mut j = 0usize;
        while j < 8 {
            msg_in[64 + j] = eb[j];
            j += 1;
        }
        msg_in[72] = b'M';
        msg_in[73] = b'S';
        msg_in[74] = b'G';
        msg_in[75] = 0x01;
        let message_key = blake3_hash_32(&msg_in);

        msg_in[72] = b'C';
        msg_in[73] = b'H';
        msg_in[74] = b'N';
        msg_in[75] = 0x02;
        let next_chain = blake3_hash_32(&msg_in);

        self.chain_key = [0u8; 32];
        let _ = black_box(self.chain_key);
        self.chain_key = next_chain;
        self.epoch = self.epoch.saturating_add(1);
        message_key
    }

    pub fn zeroize(&mut self) {
        self.chain_key = [0u8; 32];
        let _ = black_box(self.chain_key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{IPV6_MIN_MTU, MAX_WIRE_FRAME, WIRE_HEADER_LEN};

    fn ensure(cond: bool) -> Result<(), PqOnionError> {
        if cond {
            Ok(())
        } else {
            Err(PqOnionError::VerificationFailed)
        }
    }

    #[test]
    fn test_hybrid_kem_single_datagram_and_ratchet() -> Result<(), PqOnionError> {
        ensure(HYBRID_KEM_FRAME_LEN == 1112)?;
        ensure(HYBRID_KEM_FRAME_LEN <= MAX_WIRE_PAYLOAD)?;
        ensure(WIRE_HEADER_LEN + HYBRID_KEM_FRAME_LEN <= MAX_WIRE_FRAME)?;
        ensure(MAX_WIRE_FRAME < IPV6_MIN_MTU)?;

        let mut ct = [0u8; MLKEM768_CT_BYTES];
        let mut i = 0usize;
        while i < ct.len() {
            ct[i] = ((i * 29 + 7) & 0xFF) as u8;
            i += 1;
        }
        let frame = HybridKemInitFrame {
            session_id: 0x1122_3344_5566_7788,
            epoch: 3,
            sender_node: 9,
            x25519_ephemeral_tag: [1, 2, 3, 4, 5, 6],
            mlkem768_ct: ct,
        };
        let mut buf = [0u8; MAX_WIRE_PAYLOAD];
        let n = frame.encode(&mut buf)?;
        ensure(n == 1112)?;
        let dec = HybridKemInitFrame::decode(&buf[..n])?;
        ensure(dec == frame)?;

        let mlkem_ss = [0xAAu8; 32];
        let x25519_ss = [0x55u8; 32];
        let transcript = [0x99u8; 32];
        let mut initiator =
            ForwardSecureRatchet::from_hybrid_handshake(&mlkem_ss, &x25519_ss, &transcript);
        let mut responder =
            ForwardSecureRatchet::from_hybrid_handshake(&mlkem_ss, &x25519_ss, &transcript);
        let k0_a = initiator.step_ratchet(&[0x11u8; 32]);
        let k0_b = responder.step_ratchet(&[0x11u8; 32]);
        ensure(k0_a == k0_b)?;
        let k1_a = initiator.step_ratchet(&[0x22u8; 32]);
        ensure(k1_a != k0_a)?;
        initiator.zeroize();
        Ok(())
    }
}