use alloc::vec;
use alloc::vec::Vec;

use crate::field_fp61_ext2::{Fp61, Fp61Ext2};
use crate::matmul_1rtt::MatrixReshareMsg;
use crate::rss_shares::RssShareExt2;
use crate::{
    MpcRssError, PartyId, MAX_WIRE_PAYLOAD_BYTES, WIRE_KIND_SPEC_MOE_MPC,
    WIRE_SUBKIND_RSS_MPC_RESHARE,
};

pub const MPC_WIRE_SUBHEADER_BYTES: usize = 24;
pub const MPC_AUTH_ELEM_BYTES: usize = 24;
pub const MAX_AUTH_ELEMS_PER_FRAME: usize =
    (MAX_WIRE_PAYLOAD_BYTES - MPC_WIRE_SUBHEADER_BYTES) / MPC_AUTH_ELEM_BYTES;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MpcWireMsgType {
    ReshareAuthChunk = 0x01,
    MacCheckCommit = 0x02,
    MacCheckOpen = 0x03,
    CoinFlipCommit = 0x04,
    CoinFlipOpen = 0x05,
    ReplicatedOpenExt2 = 0x06,
    AbortAlert = 0x07,
}

impl MpcWireMsgType {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x01 => Some(Self::ReshareAuthChunk),
            0x02 => Some(Self::MacCheckCommit),
            0x03 => Some(Self::MacCheckOpen),
            0x04 => Some(Self::CoinFlipCommit),
            0x05 => Some(Self::CoinFlipOpen),
            0x06 => Some(Self::ReplicatedOpenExt2),
            0x07 => Some(Self::AbortAlert),
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MpcWireHeader {
    pub msg_type: MpcWireMsgType,
    pub sender: PartyId,
    pub receiver: PartyId,
    pub session_id: u64,
    pub round_seq: u32,
    pub chunk_idx: u16,
    pub total_chunks: u16,
    pub elem_count: u16,
    pub flags: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WirePayloadBuf {
    pub wire_kind: u8,
    pub len: usize,
    pub data: [u8; MAX_WIRE_PAYLOAD_BYTES],
}

impl WirePayloadBuf {
    pub fn as_slice(&self) -> &[u8] {
        &self.data[..self.len]
    }
}

fn read_u16_be(buf: &[u8], off: usize) -> Result<u16, MpcRssError> {
    let slice = buf
        .get(off..off + 2)
        .ok_or(MpcRssError::WirePayloadTooShort)?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_u32_be(buf: &[u8], off: usize) -> Result<u32, MpcRssError> {
    let slice = buf
        .get(off..off + 4)
        .ok_or(MpcRssError::WirePayloadTooShort)?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_be(buf: &[u8], off: usize) -> Result<u64, MpcRssError> {
    let slice = buf
        .get(off..off + 8)
        .ok_or(MpcRssError::WirePayloadTooShort)?;
    Ok(u64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_arr_8(buf: &[u8], off: usize) -> Result<[u8; 8], MpcRssError> {
    let s = buf
        .get(off..off + 8)
        .ok_or(MpcRssError::WirePayloadTooShort)?;
    Ok([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]])
}

fn read_arr_16(buf: &[u8], off: usize) -> Result<[u8; 16], MpcRssError> {
    let s = buf
        .get(off..off + 16)
        .ok_or(MpcRssError::WirePayloadTooShort)?;
    Ok([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
        s[8], s[9], s[10], s[11], s[12], s[13], s[14], s[15],
    ])
}

fn read_arr_32(buf: &[u8], off: usize) -> Result<[u8; 32], MpcRssError> {
    let s = buf
        .get(off..off + 32)
        .ok_or(MpcRssError::WirePayloadTooShort)?;
    let mut out = [0u8; 32];
    out.copy_from_slice(s);
    Ok(out)
}

fn write_header(dst: &mut [u8; MAX_WIRE_PAYLOAD_BYTES], hdr: &MpcWireHeader) {
    dst[0] = WIRE_SUBKIND_RSS_MPC_RESHARE;
    dst[1] = hdr.msg_type as u8;
    dst[2] = hdr.sender.as_u8();
    dst[3] = hdr.receiver.as_u8();
    dst[4..12].copy_from_slice(&hdr.session_id.to_be_bytes());
    dst[12..16].copy_from_slice(&hdr.round_seq.to_be_bytes());
    dst[16..18].copy_from_slice(&hdr.chunk_idx.to_be_bytes());
    dst[18..20].copy_from_slice(&hdr.total_chunks.to_be_bytes());
    dst[20..22].copy_from_slice(&hdr.elem_count.to_be_bytes());
    dst[22..24].copy_from_slice(&hdr.flags.to_be_bytes());
}

pub fn decode_header(payload: &[u8]) -> Result<MpcWireHeader, MpcRssError> {
    if payload.len() < MPC_WIRE_SUBHEADER_BYTES {
        return Err(MpcRssError::WirePayloadTooShort);
    }
    if payload.len() > MAX_WIRE_PAYLOAD_BYTES {
        return Err(MpcRssError::WirePayloadTooLarge);
    }
    if payload[0] != WIRE_SUBKIND_RSS_MPC_RESHARE {
        return Err(MpcRssError::InvalidWireSubKind);
    }
    let msg_type = MpcWireMsgType::from_u8(payload[1]).ok_or(MpcRssError::InvalidWireMsgType)?;
    let sender = PartyId::from_u8(payload[2]).ok_or(MpcRssError::InvalidPartyId)?;
    let receiver = PartyId::from_u8(payload[3]).ok_or(MpcRssError::InvalidPartyId)?;
    Ok(MpcWireHeader {
        msg_type,
        sender,
        receiver,
        session_id: read_u64_be(payload, 4)?,
        round_seq: read_u32_be(payload, 12)?,
        chunk_idx: read_u16_be(payload, 16)?,
        total_chunks: read_u16_be(payload, 18)?,
        elem_count: read_u16_be(payload, 20)?,
        flags: read_u16_be(payload, 22)?,
    })
}

pub fn encode_reshare_chunk(
    hdr: &MpcWireHeader,
    z_slice: &[Fp61],
    m_slice: &[Fp61Ext2],
) -> Result<WirePayloadBuf, MpcRssError> {
    if z_slice.len() != m_slice.len() || z_slice.len() > MAX_AUTH_ELEMS_PER_FRAME {
        return Err(MpcRssError::WirePayloadTooLarge);
    }
    let mut header = *hdr;
    header.msg_type = MpcWireMsgType::ReshareAuthChunk;
    header.elem_count = z_slice.len() as u16;
    let mut data = [0u8; MAX_WIRE_PAYLOAD_BYTES];
    write_header(&mut data, &header);
    let mut off = MPC_WIRE_SUBHEADER_BYTES;
    for i in 0..z_slice.len() {
        data[off..off + 8].copy_from_slice(&z_slice[i].to_le_bytes());
        data[off + 8..off + 24].copy_from_slice(&m_slice[i].to_le_bytes());
        off += MPC_AUTH_ELEM_BYTES;
    }
    Ok(WirePayloadBuf {
        wire_kind: WIRE_KIND_SPEC_MOE_MPC,
        len: off,
        data,
    })
}

pub fn decode_reshare_chunk(
    payload: &[u8],
) -> Result<(MpcWireHeader, Vec<Fp61>, Vec<Fp61Ext2>), MpcRssError> {
    let hdr = decode_header(payload)?;
    if hdr.msg_type != MpcWireMsgType::ReshareAuthChunk {
        return Err(MpcRssError::InvalidWireMsgType);
    }
    let count = usize::from(hdr.elem_count);
    if count > MAX_AUTH_ELEMS_PER_FRAME {
        return Err(MpcRssError::WirePayloadTooLarge);
    }
    let needed = MPC_WIRE_SUBHEADER_BYTES + count * MPC_AUTH_ELEM_BYTES;
    if payload.len() < needed {
        return Err(MpcRssError::WirePayloadTooShort);
    }
    let mut zs = Vec::with_capacity(count);
    let mut ms = Vec::with_capacity(count);
    let mut off = MPC_WIRE_SUBHEADER_BYTES;
    for _ in 0..count {
        zs.push(Fp61::from_le_bytes(read_arr_8(payload, off)?)?);
        ms.push(Fp61Ext2::from_le_bytes(read_arr_16(payload, off + 8)?)?);
        off += MPC_AUTH_ELEM_BYTES;
    }
    Ok((hdr, zs, ms))
}

pub fn encode_mac_commit(
    session_id: u64,
    round_seq: u32,
    sender: PartyId,
    receiver: PartyId,
    commitment: &[u8; 32],
) -> WirePayloadBuf {
    let hdr = MpcWireHeader {
        msg_type: MpcWireMsgType::MacCheckCommit,
        sender,
        receiver,
        session_id,
        round_seq,
        chunk_idx: 0,
        total_chunks: 1,
        elem_count: 1,
        flags: 0,
    };
    let mut data = [0u8; MAX_WIRE_PAYLOAD_BYTES];
    write_header(&mut data, &hdr);
    data[MPC_WIRE_SUBHEADER_BYTES..MPC_WIRE_SUBHEADER_BYTES + 32].copy_from_slice(commitment);
    WirePayloadBuf {
        wire_kind: WIRE_KIND_SPEC_MOE_MPC,
        len: MPC_WIRE_SUBHEADER_BYTES + 32,
        data,
    }
}

pub fn decode_mac_commit(payload: &[u8]) -> Result<(MpcWireHeader, [u8; 32]), MpcRssError> {
    let hdr = decode_header(payload)?;
    if hdr.msg_type != MpcWireMsgType::MacCheckCommit {
        return Err(MpcRssError::InvalidWireMsgType);
    }
    let commit = read_arr_32(payload, MPC_WIRE_SUBHEADER_BYTES)?;
    Ok((hdr, commit))
}

pub fn encode_mac_open(
    session_id: u64,
    round_seq: u32,
    sender: PartyId,
    receiver: PartyId,
    sigma_hat: Fp61Ext2,
    nonce: &[u8; 32],
) -> WirePayloadBuf {
    let hdr = MpcWireHeader {
        msg_type: MpcWireMsgType::MacCheckOpen,
        sender,
        receiver,
        session_id,
        round_seq,
        chunk_idx: 0,
        total_chunks: 1,
        elem_count: 1,
        flags: 0,
    };
    let mut data = [0u8; MAX_WIRE_PAYLOAD_BYTES];
    write_header(&mut data, &hdr);
    data[MPC_WIRE_SUBHEADER_BYTES..MPC_WIRE_SUBHEADER_BYTES + 16]
        .copy_from_slice(&sigma_hat.to_le_bytes());
    data[MPC_WIRE_SUBHEADER_BYTES + 16..MPC_WIRE_SUBHEADER_BYTES + 48].copy_from_slice(nonce);
    WirePayloadBuf {
        wire_kind: WIRE_KIND_SPEC_MOE_MPC,
        len: MPC_WIRE_SUBHEADER_BYTES + 48,
        data,
    }
}

pub fn decode_mac_open(
    payload: &[u8],
) -> Result<(MpcWireHeader, Fp61Ext2, [u8; 32]), MpcRssError> {
    let hdr = decode_header(payload)?;
    if hdr.msg_type != MpcWireMsgType::MacCheckOpen {
        return Err(MpcRssError::InvalidWireMsgType);
    }
    let sigma = Fp61Ext2::from_le_bytes(read_arr_16(payload, MPC_WIRE_SUBHEADER_BYTES)?)?;
    let nonce = read_arr_32(payload, MPC_WIRE_SUBHEADER_BYTES + 16)?;
    Ok((hdr, sigma, nonce))
}

pub fn encode_replicated_open_ext2(
    session_id: u64,
    round_seq: u32,
    sender: PartyId,
    receiver: PartyId,
    share: RssShareExt2,
) -> WirePayloadBuf {
    let hdr = MpcWireHeader {
        msg_type: MpcWireMsgType::ReplicatedOpenExt2,
        sender,
        receiver,
        session_id,
        round_seq,
        chunk_idx: 0,
        total_chunks: 1,
        elem_count: 1,
        flags: 0,
    };
    let mut data = [0u8; MAX_WIRE_PAYLOAD_BYTES];
    write_header(&mut data, &hdr);
    data[MPC_WIRE_SUBHEADER_BYTES..MPC_WIRE_SUBHEADER_BYTES + 16]
        .copy_from_slice(&share.share_a.to_le_bytes());
    data[MPC_WIRE_SUBHEADER_BYTES + 16..MPC_WIRE_SUBHEADER_BYTES + 32]
        .copy_from_slice(&share.share_b.to_le_bytes());
    WirePayloadBuf {
        wire_kind: WIRE_KIND_SPEC_MOE_MPC,
        len: MPC_WIRE_SUBHEADER_BYTES + 32,
        data,
    }
}

pub fn decode_replicated_open_ext2(
    payload: &[u8],
) -> Result<(MpcWireHeader, RssShareExt2), MpcRssError> {
    let hdr = decode_header(payload)?;
    if hdr.msg_type != MpcWireMsgType::ReplicatedOpenExt2 {
        return Err(MpcRssError::InvalidWireMsgType);
    }
    let share_a = Fp61Ext2::from_le_bytes(read_arr_16(payload, MPC_WIRE_SUBHEADER_BYTES)?)?;
    let share_b = Fp61Ext2::from_le_bytes(read_arr_16(payload, MPC_WIRE_SUBHEADER_BYTES + 16)?)?;
    Ok((hdr, RssShareExt2 { share_a, share_b }))
}

pub fn chunk_matrix_reshare(msg: &MatrixReshareMsg) -> Result<Vec<WirePayloadBuf>, MpcRssError> {
    if msg.z_shares.len() != msg.mac_shares.len() {
        return Err(MpcRssError::DimensionMismatch);
    }
    if msg.round_nonce > u64::from(u32::MAX) {
        return Err(MpcRssError::OverflowDimension);
    }
    let total_elems = msg.z_shares.len();
    let total_chunks = if total_elems == 0 {
        1
    } else {
        total_elems.div_ceil(MAX_AUTH_ELEMS_PER_FRAME)
    };
    if total_chunks > usize::from(u16::MAX) {
        return Err(MpcRssError::OverflowDimension);
    }
    let mut frames = Vec::with_capacity(total_chunks);
    for chunk_idx in 0..total_chunks {
        let start = chunk_idx * MAX_AUTH_ELEMS_PER_FRAME;
        let end = (start + MAX_AUTH_ELEMS_PER_FRAME).min(total_elems);
        let hdr = MpcWireHeader {
            msg_type: MpcWireMsgType::ReshareAuthChunk,
            sender: msg.sender,
            receiver: msg.receiver,
            session_id: msg.session_id,
            round_seq: msg.round_nonce as u32,
            chunk_idx: chunk_idx as u16,
            total_chunks: total_chunks as u16,
            elem_count: (end - start) as u16,
            flags: 0,
        };
        frames.push(encode_reshare_chunk(
            &hdr,
            &msg.z_shares[start..end],
            &msg.mac_shares[start..end],
        )?);
    }
    Ok(frames)
}

#[derive(Clone, Debug)]
pub struct MatrixReshareReassembler {
    session_id: u64,
    round_nonce: u64,
    sender: PartyId,
    receiver: PartyId,
    rows: usize,
    cols: usize,
    total_chunks: usize,
    received_mask: Vec<bool>,
    received_count: usize,
    z_chunks: Vec<Vec<Fp61>>,
    m_chunks: Vec<Vec<Fp61Ext2>>,
}

impl MatrixReshareReassembler {
    pub fn new(
        session_id: u64,
        round_nonce: u64,
        sender: PartyId,
        receiver: PartyId,
        rows: usize,
        cols: usize,
    ) -> Result<Self, MpcRssError> {
        if round_nonce > u64::from(u32::MAX) {
            return Err(MpcRssError::OverflowDimension);
        }
        let total_elems = rows.checked_mul(cols).ok_or(MpcRssError::OverflowDimension)?;
        let total_chunks = if total_elems == 0 {
            1
        } else {
            total_elems.div_ceil(MAX_AUTH_ELEMS_PER_FRAME)
        };
        if total_chunks > usize::from(u16::MAX) {
            return Err(MpcRssError::OverflowDimension);
        }
        Ok(Self {
            session_id,
            round_nonce,
            sender,
            receiver,
            rows,
            cols,
            total_chunks,
            received_mask: vec![false; total_chunks],
            received_count: 0,
            z_chunks: vec![Vec::new(); total_chunks],
            m_chunks: vec![Vec::new(); total_chunks],
        })
    }

    pub fn push_payload(&mut self, payload: &[u8]) -> Result<bool, MpcRssError> {
        let (hdr, zs, ms) = decode_reshare_chunk(payload)?;
        if hdr.session_id != self.session_id {
            return Err(MpcRssError::SessionMismatch);
        }
        if hdr.round_seq != (self.round_nonce as u32) {
            return Err(MpcRssError::RoundNonceMismatch);
        }
        if hdr.sender != self.sender || hdr.receiver != self.receiver {
            return Err(MpcRssError::InvalidPartyId);
        }
        let idx = usize::from(hdr.chunk_idx);
        let total = usize::from(hdr.total_chunks);
        if total != self.total_chunks || idx >= self.total_chunks {
            return Err(MpcRssError::WireChunkOutOfRange);
        }
        if self.received_mask[idx] {
            return Err(MpcRssError::WireDuplicateChunk);
        }
        self.received_mask[idx] = true;
        self.z_chunks[idx] = zs;
        self.m_chunks[idx] = ms;
        self.received_count += 1;
        Ok(self.received_count == self.total_chunks)
    }

    pub fn finalize(self) -> Result<MatrixReshareMsg, MpcRssError> {
        if self.received_count != self.total_chunks {
            return Err(MpcRssError::WireIncompleteMessage);
        }
        let total_elems = self
            .rows
            .checked_mul(self.cols)
            .ok_or(MpcRssError::OverflowDimension)?;
        let mut z_shares = Vec::with_capacity(total_elems);
        let mut mac_shares = Vec::with_capacity(total_elems);
        for i in 0..self.total_chunks {
            z_shares.extend_from_slice(&self.z_chunks[i]);
            mac_shares.extend_from_slice(&self.m_chunks[i]);
        }
        if z_shares.len() != total_elems || mac_shares.len() != total_elems {
            return Err(MpcRssError::DimensionMismatch);
        }
        Ok(MatrixReshareMsg {
            session_id: self.session_id,
            round_nonce: self.round_nonce,
            sender: self.sender,
            receiver: self.receiver,
            rows: self.rows,
            cols: self.cols,
            z_shares,
            mac_shares,
        })
    }
}
