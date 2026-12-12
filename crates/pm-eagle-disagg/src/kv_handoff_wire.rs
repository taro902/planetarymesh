use alloc::vec::Vec;

use pm_mla_latent::mla_q2_compressor::MLA_Q2_BYTES_PER_TOKEN_LAYER;
use pm_mla_latent::ring_torus_2d_overlap::{
    MLA_TORUS_TOKEN_ALIGNED_CHUNK_BYTES, MlaTorusChunkHeader, decode_mla_torus_wire_frame,
    encode_mla_torus_wire_frame,
};
use pm_mla_latent::{
    IPV6_MIN_MTU_BYTES, WIRE_MAX_FRAME_BYTES,
};

use crate::EagleDisaggError;

pub const KV_HANDOFF_FLAG_DISAGG: u8 = 0x02;
pub const KV_HANDOFF_TOKENS_PER_PAGE: usize = 64;
pub const KV_HANDOFF_PAGE_BYTES: usize =
    KV_HANDOFF_TOKENS_PER_PAGE * MLA_Q2_BYTES_PER_TOKEN_LAYER;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KvHandoffEnvelope {
    pub session_id: u64,
    pub layer_id: u16,
    pub prefill_node_id: u16,
    pub decode_node_id: u16,
    pub total_frames: u16,
    pub total_payload_bytes: usize,
}

pub fn segment_paged_kv_to_wire_frames(
    session_id: u64,
    base_sequence: u64,
    layer_id: u16,
    prefill_node_id: u16,
    decode_node_id: u16,
    page_bytes: &[u8],
) -> Result<(KvHandoffEnvelope, Vec<Vec<u8>>), EagleDisaggError> {
    if page_bytes.is_empty() {
        return Err(EagleDisaggError::WireEncodingFailed);
    }
    let chunk_cap = MLA_TORUS_TOKEN_ALIGNED_CHUNK_BYTES;
    let total_chunks = page_bytes.len().div_ceil(chunk_cap);
    if total_chunks > usize::from(u16::MAX) {
        return Err(EagleDisaggError::WireEncodingFailed);
    }

    let mut frames = Vec::with_capacity(total_chunks);
    for (idx, chunk) in page_bytes.chunks(chunk_cap).enumerate() {
        let hdr = MlaTorusChunkHeader {
            flags: KV_HANDOFF_FLAG_DISAGG,
            layer_id,
            torus_row: prefill_node_id,
            torus_col: decode_node_id,
            chunk_idx: idx as u32,
            total_chunks: total_chunks as u16,
            chunk_len: chunk.len() as u16,
        };
        let frame = encode_mla_torus_wire_frame(
            session_id,
            base_sequence.wrapping_add(idx as u64),
            hdr,
            chunk,
        )
        .map_err(|_| EagleDisaggError::WireEncodingFailed)?;
        if frame.len() > WIRE_MAX_FRAME_BYTES || frame.len() >= IPV6_MIN_MTU_BYTES {
            return Err(EagleDisaggError::WireEncodingFailed);
        }
        frames.push(frame);
    }

    let env = KvHandoffEnvelope {
        session_id,
        layer_id,
        prefill_node_id,
        decode_node_id,
        total_frames: total_chunks as u16,
        total_payload_bytes: page_bytes.len(),
    };
    Ok((env, frames))
}

pub fn reassemble_paged_kv_from_wire_frames(
    frames: &[Vec<u8>],
    expected_session_id: u64,
    expected_layer_id: u16,
) -> Result<Vec<u8>, EagleDisaggError> {
    if frames.is_empty() {
        return Err(EagleDisaggError::WireDecodingFailed);
    }
    let expected_total = frames.len();
    let mut out = Vec::with_capacity(expected_total * MLA_TORUS_TOKEN_ALIGNED_CHUNK_BYTES);

    for (expected_idx, frame) in frames.iter().enumerate() {
        let (sid, _seq, hdr, data) =
            decode_mla_torus_wire_frame(frame).map_err(|_| EagleDisaggError::WireDecodingFailed)?;
        if sid != expected_session_id
            || hdr.layer_id != expected_layer_id
            || (hdr.flags & KV_HANDOFF_FLAG_DISAGG) == 0
            || usize::from(hdr.total_chunks) != expected_total
            || hdr.chunk_idx != expected_idx as u32
        {
            return Err(EagleDisaggError::ChunkSequenceMismatch);
        }
        out.extend_from_slice(data);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pm_mla_latent::{WIRE_KIND_EXTENSION, WIRE_SUBKIND_MLA_Q2_TORUS};

    #[test]
    fn verify_paged_kv_mla_q2_handoff_wire_roundtrip() -> Result<(), EagleDisaggError> {
        assert_eq!(KV_HANDOFF_PAGE_BYTES, 9_216);
        assert_eq!(WIRE_KIND_EXTENSION, 14);
        assert_eq!(WIRE_SUBKIND_MLA_Q2_TORUS, 0x07);

        let mut page = Vec::with_capacity(KV_HANDOFF_PAGE_BYTES);
        for i in 0..KV_HANDOFF_PAGE_BYTES {
            page.push(((i * 37 + 13) & 0xFF) as u8);
        }

        let (env, frames) = segment_paged_kv_to_wire_frames(0xE3_0041, 1_000, 79, 1, 11, &page)?;
        assert_eq!(env.total_frames, 10);
        assert_eq!(frames.len(), 10);
        for frame in &frames {
            assert!(frame.len() <= WIRE_MAX_FRAME_BYTES);
            assert!(frame.len() < IPV6_MIN_MTU_BYTES);
            assert_eq!(frame[5], WIRE_KIND_EXTENSION);
            assert_eq!(frame[32], WIRE_SUBKIND_MLA_Q2_TORUS);
        }

        let rebuilt = reassemble_paged_kv_from_wire_frames(&frames, 0xE3_0041, 79)?;
        assert_eq!(rebuilt, page);

        let mut tampered = frames.clone();
        tampered[0][34] ^= 0xFF;
        assert_eq!(
            reassemble_paged_kv_from_wire_frames(&tampered, 0xE3_0041, 79),
            Err(EagleDisaggError::ChunkSequenceMismatch)
        );
        Ok(())
    }
}