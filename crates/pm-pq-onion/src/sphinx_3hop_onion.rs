use alloc::vec::Vec;

use crate::{
    MAX_WIRE_PAYLOAD, PqOnionError, SAB_CL16_MAGIC, SAB_CL16_VERSION, SAB_CL16_WORD_COUNT,
    SAB_CL16_WORD_OFFSET, WIRE_SUBKIND_PQ_ONION, blake3_hash_32, blake3_keyed_stream_xor,
    ct_eq_bytes,
};

pub const MSG_SPHINX_3HOP_ONION: u8 = 0x02;
pub const SPHINX_HOPS: usize = 3;
pub const SPHINX_SUBHEADER_LEN: usize = 24;
pub const SPHINX_HEADER_LEN: usize = 128;
pub const SPHINX_MPC_SHARE_BYTES: usize = 24;
pub const SPHINX_MAX_MPC_SHARES: usize = 40;
pub const SPHINX_MAX_BODY_BYTES: usize = SPHINX_MAX_MPC_SHARES * SPHINX_MPC_SHARE_BYTES;
pub const SPHINX_MAX_WIRE_BYTES: usize =
    SPHINX_SUBHEADER_LEN + SPHINX_HEADER_LEN + SPHINX_MAX_BODY_BYTES;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SphinxHopSecret {
    pub next_hop_id: u32,
    pub flags: u32,
    pub shared_secret: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SphinxPacket {
    pub session_id: u64,
    pub epoch: u32,
    pub hop_remaining: u8,
    pub share_count: u8,
    pub ephemeral_id: [u8; 32],
    pub routing_slots: [[u8; 32]; SPHINX_HOPS],
    pub body: Vec<u8>,
}

fn derive_hop_keys(
    shared_secret: &[u8; 32],
    ephemeral_id: &[u8; 32],
    hop_tag: u8,
) -> ([u8; 32], [u8; 32], [u8; 16]) {
    let mut seed = [0u8; 68];
    let mut i = 0usize;
    while i < 32 {
        seed[i] = shared_secret[i];
        seed[32 + i] = ephemeral_id[i];
        i += 1;
    }
    seed[64] = b'S';
    seed[65] = b'P';
    seed[66] = hop_tag;
    seed[67] = 1;
    let enc_key = blake3_hash_32(&seed);
    seed[67] = 2;
    let mac_key = blake3_hash_32(&seed);
    seed[67] = 3;
    let nonce_full = blake3_hash_32(&seed);
    let mut nonce = [0u8; 16];
    let mut k = 0usize;
    while k < 16 {
        nonce[k] = nonce_full[k];
        k += 1;
    }
    (enc_key, mac_key, nonce)
}

fn compute_hop_mac16(
    mac_key: &[u8; 32],
    ephemeral_id: &[u8; 32],
    route_meta: &[u8; 16],
    body: &[u8],
) -> [u8; 16] {
    let mut buf = Vec::with_capacity(68 + body.len());
    buf.extend_from_slice(b"SMAC");
    buf.extend_from_slice(mac_key);
    buf.extend_from_slice(ephemeral_id);
    buf.extend_from_slice(route_meta);
    buf.extend_from_slice(body);
    let d = blake3_hash_32(&buf);
    let mut tag = [0u8; 16];
    let mut i = 0usize;
    while i < 16 {
        tag[i] = d[i];
        i += 1;
    }
    tag
}

fn blind_ephemeral(ephemeral_id: &[u8; 32], shared_secret: &[u8; 32]) -> [u8; 32] {
    let mut buf = [0u8; 68];
    let mut i = 0usize;
    while i < 32 {
        buf[i] = ephemeral_id[i];
        buf[32 + i] = shared_secret[i];
        i += 1;
    }
    buf[64] = b'B';
    buf[65] = b'L';
    buf[66] = b'N';
    buf[67] = b'D';
    blake3_hash_32(&buf)
}

pub fn wrap_sphinx_3hop(
    session_id: u64,
    epoch: u32,
    initial_ephemeral: [u8; 32],
    hops: &[SphinxHopSecret; SPHINX_HOPS],
    mpc_shares_payload: &[u8],
) -> Result<SphinxPacket, PqOnionError> {
    if mpc_shares_payload.is_empty()
        || mpc_shares_payload.len() > SPHINX_MAX_BODY_BYTES
        || !mpc_shares_payload
            .len()
            .is_multiple_of(SPHINX_MPC_SHARE_BYTES)
    {
        return Err(PqOnionError::PayloadTooLarge);
    }

    let mut ephs = [[0u8; 32]; SPHINX_HOPS];
    ephs[0] = initial_ephemeral;
    ephs[1] = blind_ephemeral(&ephs[0], &hops[0].shared_secret);
    ephs[2] = blind_ephemeral(&ephs[1], &hops[1].shared_secret);

    let mut body = mpc_shares_payload.to_vec();
    let mut routing_slots = [[0u8; 32]; SPHINX_HOPS];

    let mut h = SPHINX_HOPS;
    while h > 0 {
        h -= 1;
        let (enc_key, mac_key, nonce) =
            derive_hop_keys(&hops[h].shared_secret, &ephs[h], h as u8);
        blake3_keyed_stream_xor(&enc_key, &nonce, &mut body);

        let mut meta16 = [0u8; 16];
        let nh = hops[h].next_hop_id.to_be_bytes();
        let fl = hops[h].flags.to_be_bytes();
        meta16[0] = nh[0];
        meta16[1] = nh[1];
        meta16[2] = nh[2];
        meta16[3] = nh[3];
        meta16[4] = fl[0];
        meta16[5] = fl[1];
        meta16[6] = fl[2];
        meta16[7] = fl[3];
        meta16[8] = h as u8;
        meta16[9] = (mpc_shares_payload.len() / SPHINX_MPC_SHARE_BYTES) as u8;
        let mac16 = compute_hop_mac16(&mac_key, &ephs[h], &meta16, &body);

        let mut slot = [0u8; 32];
        let mut i = 0usize;
        while i < 16 {
            slot[i] = meta16[i];
            slot[16 + i] = mac16[i];
            i += 1;
        }
        routing_slots[h] = slot;
    }

    Ok(SphinxPacket {
        session_id,
        epoch,
        hop_remaining: SPHINX_HOPS as u8,
        share_count: (mpc_shares_payload.len() / SPHINX_MPC_SHARE_BYTES) as u8,
        ephemeral_id: initial_ephemeral,
        routing_slots,
        body,
    })
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PeeledHopInfo {
    pub hop_index: u8,
    pub next_hop_id: u32,
    pub flags: u32,
    pub is_exit: bool,
}

pub fn peel_sphinx_hop(
    packet: &mut SphinxPacket,
    hop_shared_secret: &[u8; 32],
) -> Result<PeeledHopInfo, PqOnionError> {
    if packet.hop_remaining == 0 || (packet.hop_remaining as usize) > SPHINX_HOPS {
        return Err(PqOnionError::InvalidHopCount);
    }
    let hop_idx = SPHINX_HOPS - (packet.hop_remaining as usize);
    let (enc_key, mac_key, nonce) =
        derive_hop_keys(hop_shared_secret, &packet.ephemeral_id, hop_idx as u8);

    let slot = packet.routing_slots[hop_idx];
    let mut meta16 = [0u8; 16];
    let mut tag16 = [0u8; 16];
    let mut i = 0usize;
    while i < 16 {
        meta16[i] = slot[i];
        tag16[i] = slot[16 + i];
        i += 1;
    }
    let expected = compute_hop_mac16(&mac_key, &packet.ephemeral_id, &meta16, &packet.body);
    if !ct_eq_bytes(&tag16, &expected) {
        return Err(PqOnionError::MacVerificationFailed);
    }

    blake3_keyed_stream_xor(&enc_key, &nonce, &mut packet.body);
    packet.routing_slots[hop_idx] = [0u8; 32];
    packet.ephemeral_id = blind_ephemeral(&packet.ephemeral_id, hop_shared_secret);
    packet.hop_remaining -= 1;

    let next_hop_id = u32::from_be_bytes([meta16[0], meta16[1], meta16[2], meta16[3]]);
    let flags = u32::from_be_bytes([meta16[4], meta16[5], meta16[6], meta16[7]]);
    Ok(PeeledHopInfo {
        hop_index: hop_idx as u8,
        next_hop_id,
        flags,
        is_exit: packet.hop_remaining == 0,
    })
}

impl SphinxPacket {
    pub fn encode_wire(&self, out: &mut [u8]) -> Result<usize, PqOnionError> {
        let total = SPHINX_SUBHEADER_LEN + SPHINX_HEADER_LEN + self.body.len();
        if total > MAX_WIRE_PAYLOAD || total > SPHINX_MAX_WIRE_BYTES || out.len() < total {
            return Err(PqOnionError::InvalidWireFrame);
        }
        out[0] = WIRE_SUBKIND_PQ_ONION;
        out[1] = MSG_SPHINX_3HOP_ONION;
        out[2] = self.hop_remaining;
        out[3] = self.share_count;
        let bl = (self.body.len() as u16).to_be_bytes();
        out[4] = bl[0];
        out[5] = bl[1];
        out[6] = 0;
        out[7] = 0;
        let sb = self.session_id.to_be_bytes();
        let mut i = 0usize;
        while i < 8 {
            out[8 + i] = sb[i];
            i += 1;
        }
        let eb = self.epoch.to_be_bytes();
        out[16] = eb[0];
        out[17] = eb[1];
        out[18] = eb[2];
        out[19] = eb[3];
        out[20] = 0;
        out[21] = 0;
        out[22] = 0;
        out[23] = 0;

        let mut off = SPHINX_SUBHEADER_LEN;
        let mut k = 0usize;
        while k < 32 {
            out[off + k] = self.ephemeral_id[k];
            k += 1;
        }
        off += 32;
        let mut h = 0usize;
        while h < SPHINX_HOPS {
            let mut j = 0usize;
            while j < 32 {
                out[off + j] = self.routing_slots[h][j];
                j += 1;
            }
            off += 32;
            h += 1;
        }
        let mut b = 0usize;
        while b < self.body.len() {
            out[off + b] = self.body[b];
            b += 1;
        }
        Ok(total)
    }

    pub fn decode_wire(inp: &[u8]) -> Result<Self, PqOnionError> {
        let min_len = SPHINX_SUBHEADER_LEN + SPHINX_HEADER_LEN;
        if inp.len() < min_len
            || inp.len() > MAX_WIRE_PAYLOAD
            || inp[0] != WIRE_SUBKIND_PQ_ONION
            || inp[1] != MSG_SPHINX_3HOP_ONION
        {
            return Err(PqOnionError::InvalidWireFrame);
        }
        let hop_remaining = inp[2];
        let share_count = inp[3];
        let body_len = u16::from_be_bytes([inp[4], inp[5]]) as usize;
        if body_len > SPHINX_MAX_BODY_BYTES || inp.len() != min_len + body_len {
            return Err(PqOnionError::InvalidWireFrame);
        }
        let session_id = u64::from_be_bytes([
            inp[8], inp[9], inp[10], inp[11], inp[12], inp[13], inp[14], inp[15],
        ]);
        let epoch = u32::from_be_bytes([inp[16], inp[17], inp[18], inp[19]]);
        let mut off = SPHINX_SUBHEADER_LEN;
        let mut ephemeral_id = [0u8; 32];
        let mut k = 0usize;
        while k < 32 {
            ephemeral_id[k] = inp[off + k];
            k += 1;
        }
        off += 32;
        let mut routing_slots = [[0u8; 32]; SPHINX_HOPS];
        let mut h = 0usize;
        while h < SPHINX_HOPS {
            let mut j = 0usize;
            while j < 32 {
                routing_slots[h][j] = inp[off + j];
                j += 1;
            }
            off += 32;
            h += 1;
        }
        let body = inp[off..off + body_len].to_vec();
        Ok(Self {
            session_id,
            epoch,
            hop_remaining,
            share_count,
            ephemeral_id,
            routing_slots,
            body,
        })
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SabCl16PqOnionTelemetry {
    pub magic: u32,
    pub version: u32,
    pub mlkem_handshakes_ok: u32,
    pub ratchet_epochs: u32,
    pub sphinx_hops: u32,
    pub sphinx_packets_peeled: u32,
    pub sphinx_mac_rejects: u32,
    pub fec_k: u32,
    pub fec_n: u32,
    pub fec_burst_recoveries: u32,
    pub wifi_path_rx: u32,
    pub cellular_5g_path_rx: u32,
}

impl SabCl16PqOnionTelemetry {
    pub fn write_to_sab_cl16(&self, sab_words: &mut [i32]) -> Result<(), PqOnionError> {
        let end = SAB_CL16_WORD_OFFSET + SAB_CL16_WORD_COUNT;
        if sab_words.len() < end {
            return Err(PqOnionError::InvalidTelemetryBuffer);
        }
        let base = SAB_CL16_WORD_OFFSET;
        sab_words[base] = self.magic as i32;
        sab_words[base + 1] = self.version as i32;
        sab_words[base + 2] = self.mlkem_handshakes_ok as i32;
        sab_words[base + 3] = self.ratchet_epochs as i32;
        sab_words[base + 4] = self.sphinx_hops as i32;
        sab_words[base + 5] = self.sphinx_packets_peeled as i32;
        sab_words[base + 6] = self.sphinx_mac_rejects as i32;
        sab_words[base + 7] = self.fec_k as i32;
        sab_words[base + 8] = self.fec_n as i32;
        sab_words[base + 9] = self.fec_burst_recoveries as i32;
        sab_words[base + 10] = self.wifi_path_rx as i32;
        sab_words[base + 11] = self.cellular_5g_path_rx as i32;
        let mut i = 12usize;
        while i < SAB_CL16_WORD_COUNT {
            sab_words[base + i] = 0;
            i += 1;
        }
        Ok(())
    }

    pub fn read_from_sab_cl16(sab_words: &[i32]) -> Result<Self, PqOnionError> {
        let end = SAB_CL16_WORD_OFFSET + SAB_CL16_WORD_COUNT;
        if sab_words.len() < end {
            return Err(PqOnionError::InvalidTelemetryBuffer);
        }
        let base = SAB_CL16_WORD_OFFSET;
        let magic = sab_words[base] as u32;
        let version = sab_words[base + 1] as u32;
        if magic != SAB_CL16_MAGIC || version != SAB_CL16_VERSION {
            return Err(PqOnionError::InvalidTelemetryHeader);
        }
        Ok(Self {
            magic,
            version,
            mlkem_handshakes_ok: sab_words[base + 2] as u32,
            ratchet_epochs: sab_words[base + 3] as u32,
            sphinx_hops: sab_words[base + 4] as u32,
            sphinx_packets_peeled: sab_words[base + 5] as u32,
            sphinx_mac_rejects: sab_words[base + 6] as u32,
            fec_k: sab_words[base + 7] as u32,
            fec_n: sab_words[base + 8] as u32,
            fec_burst_recoveries: sab_words[base + 9] as u32,
            wifi_path_rx: sab_words[base + 10] as u32,
            cellular_5g_path_rx: sab_words[base + 11] as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn ensure(cond: bool) -> Result<(), PqOnionError> {
        if cond {
            Ok(())
        } else {
            Err(PqOnionError::VerificationFailed)
        }
    }

    #[test]
    fn test_sphinx_3hop_40_mpc_shares_peel_and_tamper_reject() -> Result<(), PqOnionError> {
        ensure(SPHINX_HEADER_LEN == 128)?;
        ensure(SPHINX_MAX_WIRE_BYTES == 1112)?;
        ensure(SPHINX_MAX_WIRE_BYTES <= MAX_WIRE_PAYLOAD)?;

        let mut payload = vec![0u8; SPHINX_MAX_BODY_BYTES];
        let mut i = 0usize;
        while i < payload.len() {
            payload[i] = ((i * 31 + 11) & 0xFF) as u8;
            i += 1;
        }
        let hops = [
            SphinxHopSecret {
                next_hop_id: 201,
                flags: 1,
                shared_secret: [0x11u8; 32],
            },
            SphinxHopSecret {
                next_hop_id: 202,
                flags: 1,
                shared_secret: [0x22u8; 32],
            },
            SphinxHopSecret {
                next_hop_id: 203,
                flags: 0xFF,
                shared_secret: [0x33u8; 32],
            },
        ];
        let pkt = wrap_sphinx_3hop(0x5051_0001, 5, [0x77u8; 32], &hops, &payload)?;
        let mut wire = [0u8; MAX_WIRE_PAYLOAD];
        let n = pkt.encode_wire(&mut wire)?;
        ensure(n == 1112)?;

        let mut rx = SphinxPacket::decode_wire(&wire[..n])?;
        ensure(rx.body != payload)?;

        let mut bad_rx = rx.clone();
        bad_rx.body[10] ^= 0x80;
        ensure(
            peel_sphinx_hop(&mut bad_rx, &hops[0].shared_secret)
                == Err(PqOnionError::MacVerificationFailed),
        )?;

        let h0 = peel_sphinx_hop(&mut rx, &hops[0].shared_secret)?;
        ensure(h0.next_hop_id == 201 && !h0.is_exit)?;
        let h1 = peel_sphinx_hop(&mut rx, &hops[1].shared_secret)?;
        ensure(h1.next_hop_id == 202 && !h1.is_exit)?;
        let h2 = peel_sphinx_hop(&mut rx, &hops[2].shared_secret)?;
        ensure(h2.next_hop_id == 203 && h2.is_exit)?;
        ensure(rx.body == payload)?;

        let telemetry = SabCl16PqOnionTelemetry {
            magic: SAB_CL16_MAGIC,
            version: SAB_CL16_VERSION,
            mlkem_handshakes_ok: 1,
            ratchet_epochs: 2,
            sphinx_hops: 3,
            sphinx_packets_peeled: 3,
            sphinx_mac_rejects: 1,
            fec_k: 64,
            fec_n: 128,
            fec_burst_recoveries: 1,
            wifi_path_rx: 45,
            cellular_5g_path_rx: 44,
        };
        let mut sab = vec![0i32; SAB_CL16_WORD_OFFSET + SAB_CL16_WORD_COUNT];
        telemetry.write_to_sab_cl16(&mut sab)?;
        let restored = SabCl16PqOnionTelemetry::read_from_sab_cl16(&sab)?;
        ensure(restored == telemetry)
    }

    #[test]
    fn adv_sphinx_rejects_bad_length_wrong_secret_and_extra_peel() -> Result<(), PqOnionError> {
        let hops = [
            SphinxHopSecret { next_hop_id: 1, flags: 1, shared_secret: [0x10; 32] },
            SphinxHopSecret { next_hop_id: 2, flags: 1, shared_secret: [0x20; 32] },
            SphinxHopSecret { next_hop_id: 3, flags: 0xFF, shared_secret: [0x30; 32] },
        ];
        ensure(
            wrap_sphinx_3hop(1, 1, [0x44; 32], &hops, &[0u8; 25])
                == Err(PqOnionError::PayloadTooLarge),
        )?;
        ensure(
            wrap_sphinx_3hop(1, 1, [0x44; 32], &hops, &[0u8; SPHINX_MAX_BODY_BYTES + 24])
                == Err(PqOnionError::PayloadTooLarge),
        )?;
        let mut pkt = wrap_sphinx_3hop(1, 1, [0x44; 32], &hops, &[0x5Au8; 24])?;
        ensure(
            peel_sphinx_hop(&mut pkt, &[0x99; 32]) == Err(PqOnionError::MacVerificationFailed),
        )?;
        let _ = peel_sphinx_hop(&mut pkt, &hops[0].shared_secret)?;
        let _ = peel_sphinx_hop(&mut pkt, &hops[1].shared_secret)?;
        let _ = peel_sphinx_hop(&mut pkt, &hops[2].shared_secret)?;
        ensure(peel_sphinx_hop(&mut pkt, &hops[2].shared_secret).is_err())
    }
}