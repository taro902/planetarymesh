use alloc::vec::Vec;

use crate::dcf_comparison_tree::{
    P61, blake3_xof64, ct_select_seed4, ct_select_u64, fp61_add, fp61_mul,
};
use crate::{
    IPV6_MIN_MTU_BYTES, MpcFssError, WIRE_HEADER_BYTES, WIRE_KIND_EXTENSION,
    WIRE_MAX_FRAME_BYTES, WIRE_MAX_PAYLOAD_BYTES, WIRE_SUBKIND_FSS_SILENT_OT,
};

pub const SILENT_OT_WIRE_MAGIC_BE: u32 = 0x504D_5752;
pub const SILENT_OT_WIRE_VERSION: u8 = 1;
pub const SILENT_OT_PAYLOAD_HEADER_BYTES: usize = 48;
pub const SILENT_OT_MAX_DATA_BYTES: usize =
    WIRE_MAX_PAYLOAD_BYTES - SILENT_OT_PAYLOAD_HEADER_BYTES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BaseCorrelatedOt {
    pub q_sender: [u32; 4],
    pub choice_bit: u8,
    pub t_receiver: [u32; 4],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SilentOtBatch {
    pub sender_delta: [u32; 4],
    pub sender_qs: Vec<[u32; 4]>,
    pub receiver_choices: Vec<u8>,
    pub receiver_ts: Vec<[u32; 4]>,
    pub audit_digest: [u32; 8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SilentOtWireHeader {
    pub phase_tag: u8,
    pub batch_index: u16,
    pub expanded_count: u32,
    pub data_len: u16,
    pub audit_digest: [u32; 8],
}

const fn xor128(a: [u32; 4], b: [u32; 4]) -> [u32; 4] {
    [a[0] ^ b[0], a[1] ^ b[1], a[2] ^ b[2], a[3] ^ b[3]]
}

fn fnv1a_bytes(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811C_9DC5;
    for &b in bytes {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

pub fn generate_base_cot_pair(
    sender_delta: [u32; 4],
    q_sender: [u32; 4],
    choice_bit: u8,
) -> BaseCorrelatedOt {
    let bit = choice_bit & 1;
    let t_receiver = ct_select_seed4(bit, q_sender, xor128(q_sender, sender_delta));
    BaseCorrelatedOt {
        q_sender,
        choice_bit: bit,
        t_receiver,
    }
}

pub fn expand_dealerless_silent_ot(
    sender_delta: [u32; 4],
    base_cots: &[BaseCorrelatedOt],
    target_count: usize,
    transcript_nonce: u64,
) -> Result<SilentOtBatch, MpcFssError> {
    if base_cots.len() < 4 || target_count == 0 {
        return Err(MpcFssError::InvalidBatchSize);
    }

    let base_len = base_cots.len();
    let mut sender_qs = Vec::with_capacity(target_count);
    let mut receiver_choices = Vec::with_capacity(target_count);
    let mut receiver_ts = Vec::with_capacity(target_count);

    for out_idx in 0..target_count {
        let mut block = [0u32; 16];
        block[0] = out_idx as u32;
        block[1] = transcript_nonce as u32;
        block[2] = (transcript_nonce >> 32) as u32;
        let idx_words = blake3_xof64(block, out_idx as u32, 12);

        let mut acc_q = [0u32; 4];
        let mut acc_t = [0u32; 4];
        let mut acc_c: u8 = 0;

        for &w_idx in &idx_words[0..4] {
            let b_idx = (w_idx as usize) % base_len;
            acc_q = xor128(acc_q, base_cots[b_idx].q_sender);
            acc_t = xor128(acc_t, base_cots[b_idx].t_receiver);
            acc_c ^= base_cots[b_idx].choice_bit & 1;
        }
        sender_qs.push(acc_q);
        receiver_choices.push(acc_c);
        receiver_ts.push(acc_t);
    }

    let audit_digest = compute_kos_audit_digest(
        &sender_qs,
        &receiver_ts,
        &receiver_choices,
        sender_delta,
        transcript_nonce,
    )?;

    Ok(SilentOtBatch {
        sender_delta,
        sender_qs,
        receiver_choices,
        receiver_ts,
        audit_digest,
    })
}

pub fn compute_kos_audit_digest(
    sender_qs: &[[u32; 4]],
    receiver_ts: &[[u32; 4]],
    receiver_choices: &[u8],
    sender_delta: [u32; 4],
    transcript_nonce: u64,
) -> Result<[u32; 8], MpcFssError> {
    if sender_qs.len() != receiver_ts.len() || sender_qs.len() != receiver_choices.len() {
        return Err(MpcFssError::InvalidBatchSize);
    }
    let mut chk_q_lo: u64 = 0;
    let mut chk_t_lo: u64 = 0;
    let mut chk_c_delta_lo: u64 = 0;
    let mut audit_diff: u32 = 0;

    for i in 0..sender_qs.len() {
        let q_i = sender_qs[i];
        let t_i = receiver_ts[i];
        let c_i = receiver_choices[i] & 1;
        let expected_t = ct_select_seed4(c_i, q_i, xor128(q_i, sender_delta));
        audit_diff |= (t_i[0] ^ expected_t[0])
            | (t_i[1] ^ expected_t[1])
            | (t_i[2] ^ expected_t[2])
            | (t_i[3] ^ expected_t[3]);
        let chi = ((i as u64).wrapping_mul(0x9E37_79B9) ^ transcript_nonce) % P61;
        let q_fp = (u64::from(q_i[0]) | (u64::from(q_i[1]) << 32)) % P61;
        let t_fp = (u64::from(t_i[0]) | (u64::from(t_i[1]) << 32)) % P61;
        chk_q_lo = fp61_add(chk_q_lo, fp61_mul(chi, q_fp));
        chk_t_lo = fp61_add(chk_t_lo, fp61_mul(chi, t_fp));
        chk_c_delta_lo = ct_select_u64(c_i, chk_c_delta_lo, fp61_add(chk_c_delta_lo, chi));
    }
    if core::hint::black_box(audit_diff) != 0 {
        return Err(MpcFssError::SilentOtAuditFailed);
    }

    let mut block = [0u32; 16];
    block[0] = chk_q_lo as u32;
    block[1] = (chk_q_lo >> 32) as u32;
    block[2] = chk_t_lo as u32;
    block[3] = (chk_t_lo >> 32) as u32;
    block[4] = chk_c_delta_lo as u32;
    block[5] = (chk_c_delta_lo >> 32) as u32;
    block[6] = transcript_nonce as u32;
    block[7] = (transcript_nonce >> 32) as u32;
    block[8] = sender_qs.len() as u32;
    let out = blake3_xof64(block, 0x4F54, 36);
    Ok([
        out[0], out[1], out[2], out[3], out[4], out[5], out[6], out[7],
    ])
}

pub fn encode_silent_ot_wire_frame(
    session_id: u64,
    sequence: u64,
    hdr: SilentOtWireHeader,
    data: &[u8],
) -> Result<Vec<u8>, MpcFssError> {
    if data.len() > SILENT_OT_MAX_DATA_BYTES || usize::from(hdr.data_len) != data.len() {
        return Err(MpcFssError::PayloadExceedsMtu);
    }
    let payload_len = SILENT_OT_PAYLOAD_HEADER_BYTES + data.len();
    if payload_len > WIRE_MAX_PAYLOAD_BYTES {
        return Err(MpcFssError::PayloadExceedsMtu);
    }
    let frame_len = WIRE_HEADER_BYTES + payload_len;
    if frame_len > WIRE_MAX_FRAME_BYTES || frame_len >= IPV6_MIN_MTU_BYTES {
        return Err(MpcFssError::PayloadExceedsMtu);
    }

    let mut frame = Vec::with_capacity(frame_len);
    frame.extend_from_slice(&SILENT_OT_WIRE_MAGIC_BE.to_be_bytes());
    frame.push(SILENT_OT_WIRE_VERSION);
    frame.push(WIRE_KIND_EXTENSION);
    frame.extend_from_slice(&(payload_len as u16).to_be_bytes());
    frame.extend_from_slice(&sequence.to_be_bytes());
    frame.extend_from_slice(&session_id.to_be_bytes());
    let crc = fnv1a_bytes(&frame[0..24]);
    frame.extend_from_slice(&crc.to_be_bytes());
    frame.extend_from_slice(&0u32.to_be_bytes());

    frame.push(WIRE_SUBKIND_FSS_SILENT_OT);
    frame.push(hdr.phase_tag);
    frame.extend_from_slice(&hdr.batch_index.to_be_bytes());
    frame.extend_from_slice(&hdr.expanded_count.to_be_bytes());
    frame.extend_from_slice(&hdr.data_len.to_be_bytes());
    frame.extend_from_slice(&0u16.to_be_bytes());
    frame.extend_from_slice(&0u32.to_be_bytes());
    for word in hdr.audit_digest {
        frame.extend_from_slice(&word.to_be_bytes());
    }
    frame.extend_from_slice(data);
    Ok(frame)
}

pub fn decode_silent_ot_wire_frame(
    frame: &[u8],
) -> Result<(u64, u64, SilentOtWireHeader, &[u8]), MpcFssError> {
    if frame.len() < WIRE_HEADER_BYTES + SILENT_OT_PAYLOAD_HEADER_BYTES
        || frame.len() > WIRE_MAX_FRAME_BYTES
    {
        return Err(MpcFssError::InvalidWireHeader);
    }
    let magic = u32::from_be_bytes([frame[0], frame[1], frame[2], frame[3]]);
    if magic != SILENT_OT_WIRE_MAGIC_BE
        || frame[4] != SILENT_OT_WIRE_VERSION
        || frame[5] != WIRE_KIND_EXTENSION
    {
        return Err(MpcFssError::InvalidWireHeader);
    }
    let payload_len = usize::from(u16::from_be_bytes([frame[6], frame[7]]));
    if payload_len > WIRE_MAX_PAYLOAD_BYTES || WIRE_HEADER_BYTES + payload_len != frame.len() {
        return Err(MpcFssError::InvalidWireHeader);
    }
    let sequence = u64::from_be_bytes([
        frame[8], frame[9], frame[10], frame[11], frame[12], frame[13], frame[14], frame[15],
    ]);
    let session_id = u64::from_be_bytes([
        frame[16], frame[17], frame[18], frame[19], frame[20], frame[21], frame[22], frame[23],
    ]);
    let crc = u32::from_be_bytes([frame[24], frame[25], frame[26], frame[27]]);
    if crc != fnv1a_bytes(&frame[0..24]) {
        return Err(MpcFssError::InvalidWireHeader);
    }

    let p = &frame[WIRE_HEADER_BYTES..];
    if p[0] != WIRE_SUBKIND_FSS_SILENT_OT {
        return Err(MpcFssError::InvalidWireHeader);
    }
    let mut audit_digest = [0u32; 8];
    for (idx, slot) in audit_digest.iter_mut().enumerate() {
        let base = 16 + idx * 4;
        *slot = u32::from_be_bytes([p[base], p[base + 1], p[base + 2], p[base + 3]]);
    }
    let hdr = SilentOtWireHeader {
        phase_tag: p[1],
        batch_index: u16::from_be_bytes([p[2], p[3]]),
        expanded_count: u32::from_be_bytes([p[4], p[5], p[6], p[7]]),
        data_len: u16::from_be_bytes([p[8], p[9]]),
        audit_digest,
    };
    let data = &p[SILENT_OT_PAYLOAD_HEADER_BYTES..];
    if usize::from(hdr.data_len) != data.len() {
        return Err(MpcFssError::InvalidWireHeader);
    }
    Ok((session_id, sequence, hdr, data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_dealerless_silent_ot_audit_and_wire_mtu() -> Result<(), MpcFssError> {
        let delta = [0xA1B2_C3D4, 0xE5F6_0718, 0x293A_4B5C, 0x6D7E_8F90];
        let mut base = Vec::with_capacity(16);
        for i in 0u32..16u32 {
            let q = [
                i.wrapping_mul(0x1111_1111),
                i.wrapping_mul(0x2222_2222) ^ 0xAAAA_5555,
                i.wrapping_mul(0x3333_3333),
                i.wrapping_mul(0x4444_4444) ^ 0x5555_AAAA,
            ];
            base.push(generate_base_cot_pair(delta, q, (i & 1) as u8));
        }

        let batch = expand_dealerless_silent_ot(delta, &base, 256, 0x42_2026)?;
        assert_eq!(batch.sender_qs.len(), 256);

        let recheck = compute_kos_audit_digest(
            &batch.sender_qs,
            &batch.receiver_ts,
            &batch.receiver_choices,
            delta,
            0x42_2026,
        )?;
        assert_eq!(recheck, batch.audit_digest);

        let mut forged_ts = batch.receiver_ts.clone();
        forged_ts[7][0] ^= 1;
        assert_eq!(
            compute_kos_audit_digest(
                &batch.sender_qs,
                &forged_ts,
                &batch.receiver_choices,
                delta,
                0x42_2026,
            ),
            Err(MpcFssError::SilentOtAuditFailed)
        );

        let wire_data = [0x5Cu8; 128];
        let hdr = SilentOtWireHeader {
            phase_tag: 2,
            batch_index: 1,
            expanded_count: 256,
            data_len: wire_data.len() as u16,
            audit_digest: batch.audit_digest,
        };
        let frame = encode_silent_ot_wire_frame(0xF550_0042, 7, hdr, &wire_data)?;
        assert_eq!(frame.len(), 32 + 48 + 128);
        assert!(frame.len() <= WIRE_MAX_FRAME_BYTES);
        assert!(frame.len() < IPV6_MIN_MTU_BYTES);
        assert_eq!(frame[5], WIRE_KIND_EXTENSION);
        assert_eq!(frame[32], WIRE_SUBKIND_FSS_SILENT_OT);

        let (sid, seq, dec_hdr, dec_data) = decode_silent_ot_wire_frame(&frame)?;
        assert_eq!(sid, 0xF550_0042);
        assert_eq!(seq, 7);
        assert_eq!(dec_hdr, hdr);
        assert_eq!(dec_data, &wire_data);
        Ok(())
    }

    #[test]
    fn prop_silent_ot_mtu_boundary_and_corrupt_audit() -> Result<(), MpcFssError> {
        let max_data = [0xA5u8; SILENT_OT_MAX_DATA_BYTES];
        let hdr = SilentOtWireHeader {
            phase_tag: 1,
            batch_index: 0,
            expanded_count: 64,
            data_len: max_data.len() as u16,
            audit_digest: [0x11; 8],
        };
        let frame = encode_silent_ot_wire_frame(99, 1, hdr, &max_data)?;
        assert_eq!(frame.len(), WIRE_MAX_FRAME_BYTES);
        let (_, _, dec_hdr, dec_data) = decode_silent_ot_wire_frame(&frame)?;
        assert_eq!(dec_hdr, hdr);
        assert_eq!(dec_data, &max_data[..]);

        let over = [0x5Au8; SILENT_OT_MAX_DATA_BYTES + 1];
        let bad_hdr = SilentOtWireHeader {
            data_len: over.len() as u16,
            ..hdr
        };
        assert_eq!(
            encode_silent_ot_wire_frame(99, 1, bad_hdr, &over),
            Err(MpcFssError::PayloadExceedsMtu)
        );
        let mut corrupt = frame.clone();
        corrupt[24] ^= 1;
        assert_eq!(decode_silent_ot_wire_frame(&corrupt), Err(MpcFssError::InvalidWireHeader));
        assert_eq!(decode_silent_ot_wire_frame(&frame[..10]), Err(MpcFssError::InvalidWireHeader));
        Ok(())
    }

    #[test]
    fn adv_silent_ot_wire_rejects_all_header_bitflips_and_short_batches() -> Result<(), MpcFssError> {
        let delta = [1u32, 2, 3, 4];
        let base3 = [
            generate_base_cot_pair(delta, [5; 4], 0),
            generate_base_cot_pair(delta, [6; 4], 1),
            generate_base_cot_pair(delta, [7; 4], 0),
        ];
        assert_eq!(
            expand_dealerless_silent_ot(delta, &base3, 8, 1),
            Err(MpcFssError::InvalidBatchSize)
        );
        let base4 = [
            base3[0],
            base3[1],
            base3[2],
            generate_base_cot_pair(delta, [8; 4], 1),
        ];
        assert_eq!(
            expand_dealerless_silent_ot(delta, &base4, 0, 1),
            Err(MpcFssError::InvalidBatchSize)
        );
        let hdr = SilentOtWireHeader {
            phase_tag: 1,
            batch_index: 2,
            expanded_count: 16,
            data_len: 4,
            audit_digest: [0x33; 8],
        };
        let frame = encode_silent_ot_wire_frame(10, 20, hdr, &[9, 8, 7, 6])?;
        for idx in 0..28usize {
            let mut bad = frame.clone();
            bad[idx] ^= 0x80;
            assert_eq!(decode_silent_ot_wire_frame(&bad), Err(MpcFssError::InvalidWireHeader));
        }
        let mut bad_sub = frame;
        bad_sub[WIRE_HEADER_BYTES] ^= 1;
        assert_eq!(decode_silent_ot_wire_frame(&bad_sub), Err(MpcFssError::InvalidWireHeader));
        Ok(())
    }
}