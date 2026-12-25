use alloc::vec::Vec;

use crate::{
    IPV6_MIN_MTU_BYTES, MlaLatentError, WIRE_HEADER_BYTES, WIRE_KIND_EXTENSION,
    WIRE_MAX_FRAME_BYTES, WIRE_MAX_PAYLOAD_BYTES, WIRE_SUBKIND_MLA_Q2_TORUS,
};
use crate::mla_q2_compressor::{MLA_BLOCK_BYTES, MLA_BLOCK_TOKENS, MLA_Q2_BYTES_PER_TOKEN_LAYER};

pub const WIRE_MAGIC_BE: u32 = 0x504D_5752;
pub const WIRE_VERSION: u8 = 1;

pub const RING_BLOCK_TOKENS: u64 = MLA_BLOCK_TOKENS;
pub const RING_BLOCK_BYTES: u64 = MLA_BLOCK_BYTES;
pub const RING_BLOCK_BITS: u64 = RING_BLOCK_BYTES * 8;
pub const RING_COMP_FLOPS_PER_BLOCK: u64 = 1_099_511_627_776;
pub const RING_COMP_TIME_US_AT_1TFLOPS: u64 = 1_099_511;

pub const MOBILE_5G_BW_BPS: u64 = 50_000_000;
pub const MOBILE_THROTTLED_BW_BPS: u64 = 10_000_000;
pub const MOBILE_DEFAULT_RTT_US: u64 = 25_000;

pub const MLA_TORUS_CHUNK_HEADER_BYTES: usize = 16;
pub const MLA_TORUS_MAX_DATA_PER_PACKET: usize =
    WIRE_MAX_PAYLOAD_BYTES - MLA_TORUS_CHUNK_HEADER_BYTES;
pub const MLA_TORUS_TOKEN_ALIGNED_CHUNK_BYTES: usize = 7 * MLA_Q2_BYTES_PER_TOKEN_LAYER;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverlapSchedule {
    pub block_bytes: u64,
    pub bw_bps: u64,
    pub rtt_us: u64,
    pub t_comm_us: u64,
    pub t_comp_us: u64,
    pub headroom_x100: u64,
    pub fully_overlapped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Torus2DTopology {
    pub rows: u16,
    pub cols: u16,
}

impl Torus2DTopology {
    pub fn try_new(rows: u16, cols: u16) -> Result<Self, MlaLatentError> {
        if rows == 0 || cols == 0 {
            return Err(MlaLatentError::InvalidRingTopology);
        }
        Ok(Self { rows, cols })
    }

    pub fn node_count(&self) -> u32 {
        u32::from(self.rows) * u32::from(self.cols)
    }

    pub fn next_row_peer(&self, row: u16, col: u16) -> Result<(u16, u16), MlaLatentError> {
        if row >= self.rows || col >= self.cols {
            return Err(MlaLatentError::InvalidRingTopology);
        }
        Ok((row, (col + 1) % self.cols))
    }

    pub fn next_col_peer(&self, row: u16, col: u16) -> Result<(u16, u16), MlaLatentError> {
        if row >= self.rows || col >= self.cols {
            return Err(MlaLatentError::InvalidRingTopology);
        }
        Ok(((row + 1) % self.rows, col))
    }

    pub fn required_packets_for_block(
        block_bytes: usize,
        chunk_data_bytes: usize,
    ) -> Result<usize, MlaLatentError> {
        if chunk_data_bytes == 0 || chunk_data_bytes > MLA_TORUS_MAX_DATA_PER_PACKET {
            return Err(MlaLatentError::PayloadExceedsMtu);
        }
        Ok(block_bytes.div_ceil(chunk_data_bytes))
    }
}

pub fn compute_overlap_schedule(
    block_bytes: u64,
    bw_bps: u64,
    rtt_us: u64,
    t_comp_us: u64,
) -> Result<OverlapSchedule, MlaLatentError> {
    if bw_bps == 0 {
        return Err(MlaLatentError::ZeroBandwidth);
    }
    let bits = u128::from(block_bytes) * 8u128;
    let tx_us = (bits * 1_000_000u128).div_ceil(u128::from(bw_bps));
    let t_comm_u128 = u128::from(rtt_us) + tx_us;
    let t_comm_us = u64::try_from(t_comm_u128).map_err(|_| MlaLatentError::Overflow)?;
    let headroom_x100 = if t_comm_us == 0 {
        u64::MAX
    } else {
        let scaled = (u128::from(t_comp_us) * 100u128) / u128::from(t_comm_us);
        u64::try_from(scaled).unwrap_or(u64::MAX)
    };
    Ok(OverlapSchedule {
        block_bytes,
        bw_bps,
        rtt_us,
        t_comm_us,
        t_comp_us,
        headroom_x100,
        fully_overlapped: t_comm_us < t_comp_us,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MlaTorusChunkHeader {
    pub flags: u8,
    pub layer_id: u16,
    pub torus_row: u16,
    pub torus_col: u16,
    pub chunk_idx: u32,
    pub total_chunks: u16,
    pub chunk_len: u16,
}

fn fnv1a_bytes(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811C_9DC5;
    for &b in bytes {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

pub fn encode_mla_torus_wire_frame(
    session_id: u64,
    sequence: u64,
    chunk_hdr: MlaTorusChunkHeader,
    chunk_data: &[u8],
) -> Result<Vec<u8>, MlaLatentError> {
    if chunk_data.len() > MLA_TORUS_MAX_DATA_PER_PACKET
        || usize::from(chunk_hdr.chunk_len) != chunk_data.len()
    {
        return Err(MlaLatentError::PayloadExceedsMtu);
    }
    let payload_len = MLA_TORUS_CHUNK_HEADER_BYTES + chunk_data.len();
    if payload_len > WIRE_MAX_PAYLOAD_BYTES {
        return Err(MlaLatentError::PayloadExceedsMtu);
    }
    let frame_len = WIRE_HEADER_BYTES + payload_len;
    if frame_len > WIRE_MAX_FRAME_BYTES || frame_len >= IPV6_MIN_MTU_BYTES {
        return Err(MlaLatentError::PayloadExceedsMtu);
    }

    let mut frame = Vec::with_capacity(frame_len);
    frame.extend_from_slice(&WIRE_MAGIC_BE.to_be_bytes());
    frame.push(WIRE_VERSION);
    frame.push(WIRE_KIND_EXTENSION);
    frame.extend_from_slice(&(payload_len as u16).to_be_bytes());
    frame.extend_from_slice(&sequence.to_be_bytes());
    frame.extend_from_slice(&session_id.to_be_bytes());
    let hdr_crc = fnv1a_bytes(&frame[0..24]);
    frame.extend_from_slice(&hdr_crc.to_be_bytes());
    frame.extend_from_slice(&0u32.to_be_bytes());

    frame.push(WIRE_SUBKIND_MLA_Q2_TORUS);
    frame.push(chunk_hdr.flags);
    frame.extend_from_slice(&chunk_hdr.layer_id.to_be_bytes());
    frame.extend_from_slice(&chunk_hdr.torus_row.to_be_bytes());
    frame.extend_from_slice(&chunk_hdr.torus_col.to_be_bytes());
    frame.extend_from_slice(&chunk_hdr.chunk_idx.to_be_bytes());
    frame.extend_from_slice(&chunk_hdr.total_chunks.to_be_bytes());
    frame.extend_from_slice(&chunk_hdr.chunk_len.to_be_bytes());
    frame.extend_from_slice(chunk_data);
    Ok(frame)
}

pub fn decode_mla_torus_wire_frame(
    frame: &[u8],
) -> Result<(u64, u64, MlaTorusChunkHeader, &[u8]), MlaLatentError> {
    if frame.len() < WIRE_HEADER_BYTES + MLA_TORUS_CHUNK_HEADER_BYTES
        || frame.len() > WIRE_MAX_FRAME_BYTES
    {
        return Err(MlaLatentError::InvalidWireHeader);
    }
    let magic = u32::from_be_bytes([frame[0], frame[1], frame[2], frame[3]]);
    if magic != WIRE_MAGIC_BE || frame[4] != WIRE_VERSION || frame[5] != WIRE_KIND_EXTENSION {
        return Err(MlaLatentError::InvalidWireHeader);
    }
    let payload_len = usize::from(u16::from_be_bytes([frame[6], frame[7]]));
    if payload_len > WIRE_MAX_PAYLOAD_BYTES || WIRE_HEADER_BYTES + payload_len != frame.len() {
        return Err(MlaLatentError::InvalidWireHeader);
    }
    let sequence = u64::from_be_bytes([
        frame[8], frame[9], frame[10], frame[11], frame[12], frame[13], frame[14], frame[15],
    ]);
    let session_id = u64::from_be_bytes([
        frame[16], frame[17], frame[18], frame[19], frame[20], frame[21], frame[22], frame[23],
    ]);
    let stored_crc = u32::from_be_bytes([frame[24], frame[25], frame[26], frame[27]]);
    if stored_crc != fnv1a_bytes(&frame[0..24]) {
        return Err(MlaLatentError::InvalidWireHeader);
    }

    let payload = &frame[WIRE_HEADER_BYTES..];
    if payload[0] != WIRE_SUBKIND_MLA_Q2_TORUS {
        return Err(MlaLatentError::InvalidWireHeader);
    }
    let chunk_hdr = MlaTorusChunkHeader {
        flags: payload[1],
        layer_id: u16::from_be_bytes([payload[2], payload[3]]),
        torus_row: u16::from_be_bytes([payload[4], payload[5]]),
        torus_col: u16::from_be_bytes([payload[6], payload[7]]),
        chunk_idx: u32::from_be_bytes([payload[8], payload[9], payload[10], payload[11]]),
        total_chunks: u16::from_be_bytes([payload[12], payload[13]]),
        chunk_len: u16::from_be_bytes([payload[14], payload[15]]),
    };
    let data = &payload[MLA_TORUS_CHUNK_HEADER_BYTES..];
    if usize::from(chunk_hdr.chunk_len) != data.len() {
        return Err(MlaLatentError::InvalidWireHeader);
    }
    Ok((session_id, sequence, chunk_hdr, data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_mobile_5g_and_10mbps_overlap_laws() -> Result<(), MlaLatentError> {
        let s50 = compute_overlap_schedule(
            RING_BLOCK_BYTES,
            MOBILE_5G_BW_BPS,
            MOBILE_DEFAULT_RTT_US,
            RING_COMP_TIME_US_AT_1TFLOPS,
        )?;
        assert_eq!(s50.t_comm_us, 119_372);
        assert_eq!(s50.headroom_x100, 921);
        assert!(s50.fully_overlapped);

        let s10 = compute_overlap_schedule(
            RING_BLOCK_BYTES,
            MOBILE_THROTTLED_BW_BPS,
            MOBILE_DEFAULT_RTT_US,
            RING_COMP_TIME_US_AT_1TFLOPS,
        )?;
        assert_eq!(s10.t_comm_us, 496_860);
        assert_eq!(s10.headroom_x100, 221);
        assert!(s10.fully_overlapped);
        Ok(())
    }

    #[test]
    fn verify_2d_torus_and_ipv6_mtu_wire_roundtrip() -> Result<(), MlaLatentError> {
        let topo = Torus2DTopology::try_new(16, 18)?;
        assert_eq!(topo.node_count(), 288);
        assert_eq!(topo.next_row_peer(3, 17)?, (3, 0));
        assert_eq!(topo.next_col_peer(15, 4)?, (0, 4));

        let pkts = Torus2DTopology::required_packets_for_block(
            RING_BLOCK_BYTES as usize,
            MLA_TORUS_TOKEN_ALIGNED_CHUNK_BYTES,
        )?;
        assert_eq!(pkts, 586);
        assert_eq!(MLA_TORUS_TOKEN_ALIGNED_CHUNK_BYTES, 1_008);

        let data = [0xA5u8; MLA_TORUS_TOKEN_ALIGNED_CHUNK_BYTES];
        let hdr = MlaTorusChunkHeader {
            flags: 1,
            layer_id: 79,
            torus_row: 3,
            torus_col: 11,
            chunk_idx: 42,
            total_chunks: 586,
            chunk_len: MLA_TORUS_TOKEN_ALIGNED_CHUNK_BYTES as u16,
        };
        let frame = encode_mla_torus_wire_frame(0xCAFE_BABE, 99, hdr, &data)?;
        assert_eq!(frame.len(), 32 + 16 + 1_008);
        assert!(frame.len() <= WIRE_MAX_FRAME_BYTES);
        assert!(frame.len() < IPV6_MIN_MTU_BYTES);

        let (sid, seq, dec_hdr, dec_data) = decode_mla_torus_wire_frame(&frame)?;
        assert_eq!(sid, 0xCAFE_BABE);
        assert_eq!(seq, 99);
        assert_eq!(dec_hdr, hdr);
        assert_eq!(dec_data, &data);
        Ok(())
    }

    #[test]
    fn verify_overlap_headroom_saturates_instead_of_truncating() -> Result<(), MlaLatentError> {
        let sched = compute_overlap_schedule(0, 1_000_000, 1, u64::MAX)?;
        assert_eq!(sched.t_comm_us, 1);
        assert_eq!(sched.headroom_x100, u64::MAX);
        assert!(sched.fully_overlapped);
        Ok(())
    }

    #[test]
    fn adv_torus_rejects_zero_dims_oob_coords_and_zero_bw() -> Result<(), MlaLatentError> {
        assert_eq!(Torus2DTopology::try_new(0, 4), Err(MlaLatentError::InvalidRingTopology));
        assert_eq!(Torus2DTopology::try_new(4, 0), Err(MlaLatentError::InvalidRingTopology));
        let topo = Torus2DTopology::try_new(u16::MAX, u16::MAX)?;
        assert_eq!(topo.next_row_peer(u16::MAX - 1, u16::MAX - 1)?, (u16::MAX - 1, 0));
        assert_eq!(topo.next_col_peer(u16::MAX - 1, u16::MAX - 1)?, (0, u16::MAX - 1));
        assert_eq!(topo.next_row_peer(u16::MAX, 0), Err(MlaLatentError::InvalidRingTopology));
        assert_eq!(
            compute_overlap_schedule(RING_BLOCK_BYTES, 0, 10, 100),
            Err(MlaLatentError::ZeroBandwidth)
        );
        assert_eq!(
            Torus2DTopology::required_packets_for_block(100, 0),
            Err(MlaLatentError::PayloadExceedsMtu)
        );
        assert_eq!(
            Torus2DTopology::required_packets_for_block(100, MLA_TORUS_MAX_DATA_PER_PACKET + 1),
            Err(MlaLatentError::PayloadExceedsMtu)
        );
        Ok(())
    }
}