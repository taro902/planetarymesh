use alloc::vec::Vec;

use crate::{
    IPV6_MIN_MTU_BYTES, PqSigMixnetError, WIRE_HEADER_BYTES, WIRE_KIND_EXTENSION,
    WIRE_MAX_FRAME_BYTES, WIRE_MAX_PAYLOAD_BYTES, WIRE_SUBKIND_PQ_SIG_LOOPIX,
};

pub const Q24_ONE: u32 = 1u32 << 24;
pub const LN2_Q24: u64 = 11_629_080;

pub const LOOPIX_WIRE_MAGIC_BE: u32 = 0x504D_5752;
pub const LOOPIX_WIRE_VERSION: u8 = 1;
pub const LOOPIX_CELL_TYPE_TAG: u8 = 0x20;
pub const LOOPIX_CELL_HEADER_BYTES: usize = 32;
pub const LOOPIX_CELL_BODY_BYTES: usize = 1_024;
pub const LOOPIX_FIXED_PAYLOAD_BYTES: usize = LOOPIX_CELL_HEADER_BYTES + LOOPIX_CELL_BODY_BYTES;
pub const LOOPIX_FIXED_FRAME_BYTES: usize = WIRE_HEADER_BYTES + LOOPIX_FIXED_PAYLOAD_BYTES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopixPacketKind {
    RealPayload,
    DropCover,
    LoopCover,
}

impl LoopixPacketKind {
    pub const fn to_tag(self) -> u8 {
        match self {
            Self::RealPayload => 1,
            Self::DropCover => 2,
            Self::LoopCover => 3,
        }
    }

    pub const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            1 => Some(Self::RealPayload),
            2 => Some(Self::DropCover),
            3 => Some(Self::LoopCover),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopixMixRatesQ24 {
    pub lambda_payload_q24: u32,
    pub lambda_drop_q24: u32,
    pub lambda_loop_q24: u32,
    pub mu_mix_q24: u32,
}

impl LoopixMixRatesQ24 {
    pub fn validate(&self) -> Result<(), PqSigMixnetError> {
        if self.mu_mix_q24 == 0 || (self.lambda_drop_q24 == 0 && self.lambda_loop_q24 == 0) {
            return Err(PqSigMixnetError::InvalidPoissonRate);
        }
        Ok(())
    }

    pub fn aggregate_lambda_q24(&self) -> u64 {
        u64::from(self.lambda_payload_q24)
            + u64::from(self.lambda_drop_q24)
            + u64::from(self.lambda_loop_q24)
    }
}

pub fn neg_ln_q24(u_q24: u32) -> Result<u64, PqSigMixnetError> {
    if u_q24 == 0 || u_q24 > Q24_ONE {
        return Err(PqSigMixnetError::InvalidUniformSample);
    }
    if u_q24 == Q24_ONE {
        return Ok(0);
    }
    let mut e: u64 = 0;
    let mut m: u64 = u64::from(u_q24);
    let half = u64::from(Q24_ONE >> 1);
    while m < half {
        m <<= 1;
        e += 1;
    }
    let z: u64 = u64::from(Q24_ONE) - m;
    let mut term: u64 = z;
    let mut series: u64 = z;
    for k in 2u64..=12u64 {
        term = (term * z) >> 24;
        series += term / k;
    }
    Ok(e * LN2_Q24 + series)
}

pub fn sample_exponential_delay_ms(
    u_q24: u32,
    mu_per_sec_q24: u32,
    min_ms: u32,
    max_ms: u32,
) -> Result<u32, PqSigMixnetError> {
    if mu_per_sec_q24 == 0 || min_ms > max_ms {
        return Err(PqSigMixnetError::InvalidPoissonRate);
    }
    let neg_ln = neg_ln_q24(u_q24)?;
    let delay_ms_u128 = (u128::from(neg_ln) * 1_000u128) / u128::from(mu_per_sec_q24);
    let clamped = (delay_ms_u128 as u64).clamp(u64::from(min_ms), u64::from(max_ms));
    Ok(clamped as u32)
}

fn fnv1a_bytes(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811C_9DC5;
    for &b in bytes {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopixCellMeta {
    pub kind: LoopixPacketKind,
    pub hop_remaining: u8,
    pub delay_ms: u32,
    pub loop_probe_id: u64,
    pub body_len: u16,
}

pub fn encode_loopix_wire_frame(
    session_id: u64,
    sequence: u64,
    info: LoopixCellMeta,
    body: &[u8],
    pad_seed: u64,
) -> Result<Vec<u8>, PqSigMixnetError> {
    if body.len() > LOOPIX_CELL_BODY_BYTES || usize::from(info.body_len) != body.len() {
        return Err(PqSigMixnetError::PayloadExceedsMtu);
    }
    if LOOPIX_FIXED_PAYLOAD_BYTES > WIRE_MAX_PAYLOAD_BYTES
        || LOOPIX_FIXED_FRAME_BYTES > WIRE_MAX_FRAME_BYTES
        || LOOPIX_FIXED_FRAME_BYTES >= IPV6_MIN_MTU_BYTES
    {
        return Err(PqSigMixnetError::PayloadExceedsMtu);
    }

    let mut frame = Vec::with_capacity(LOOPIX_FIXED_FRAME_BYTES);
    frame.extend_from_slice(&LOOPIX_WIRE_MAGIC_BE.to_be_bytes());
    frame.push(LOOPIX_WIRE_VERSION);
    frame.push(WIRE_KIND_EXTENSION);
    frame.extend_from_slice(&(LOOPIX_FIXED_PAYLOAD_BYTES as u16).to_be_bytes());
    frame.extend_from_slice(&sequence.to_be_bytes());
    frame.extend_from_slice(&session_id.to_be_bytes());
    let crc = fnv1a_bytes(&frame[0..24]);
    frame.extend_from_slice(&crc.to_be_bytes());
    frame.extend_from_slice(&0u32.to_be_bytes());

    frame.push(WIRE_SUBKIND_PQ_SIG_LOOPIX);
    frame.push(LOOPIX_CELL_TYPE_TAG);
    frame.push(info.kind.to_tag());
    frame.push(info.hop_remaining);
    frame.extend_from_slice(&info.delay_ms.to_be_bytes());
    frame.extend_from_slice(&info.loop_probe_id.to_be_bytes());
    frame.extend_from_slice(&info.body_len.to_be_bytes());
    frame.extend_from_slice(&0u16.to_be_bytes());
    frame.extend_from_slice(&pad_seed.to_be_bytes());
    frame.extend_from_slice(&0u32.to_be_bytes());

    frame.extend_from_slice(body);
    let mut prng = pad_seed ^ sequence.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for _ in body.len()..LOOPIX_CELL_BODY_BYTES {
        prng = prng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        frame.push((prng >> 56) as u8);
    }
    Ok(frame)
}

pub fn decode_loopix_wire_frame(
    frame: &[u8],
) -> Result<(u64, u64, LoopixCellMeta, &[u8]), PqSigMixnetError> {
    if frame.len() != LOOPIX_FIXED_FRAME_BYTES {
        return Err(PqSigMixnetError::InvalidWireHeader);
    }
    let magic = u32::from_be_bytes([frame[0], frame[1], frame[2], frame[3]]);
    if magic != LOOPIX_WIRE_MAGIC_BE
        || frame[4] != LOOPIX_WIRE_VERSION
        || frame[5] != WIRE_KIND_EXTENSION
    {
        return Err(PqSigMixnetError::InvalidWireHeader);
    }
    let payload_len = usize::from(u16::from_be_bytes([frame[6], frame[7]]));
    if payload_len != LOOPIX_FIXED_PAYLOAD_BYTES {
        return Err(PqSigMixnetError::InvalidWireHeader);
    }
    let sequence = u64::from_be_bytes([
        frame[8], frame[9], frame[10], frame[11], frame[12], frame[13], frame[14], frame[15],
    ]);
    let session_id = u64::from_be_bytes([
        frame[16], frame[17], frame[18], frame[19], frame[20], frame[21], frame[22], frame[23],
    ]);
    let crc = u32::from_be_bytes([frame[24], frame[25], frame[26], frame[27]]);
    if core::hint::black_box(crc ^ fnv1a_bytes(&frame[0..24])) != 0 {
        return Err(PqSigMixnetError::InvalidWireHeader);
    }

    let p = &frame[WIRE_HEADER_BYTES..];
    if p[0] != WIRE_SUBKIND_PQ_SIG_LOOPIX || p[1] != LOOPIX_CELL_TYPE_TAG {
        return Err(PqSigMixnetError::InvalidWireHeader);
    }
    let kind = LoopixPacketKind::from_tag(p[2]).ok_or(PqSigMixnetError::InvalidWireHeader)?;
    let hop_remaining = p[3];
    let delay_ms = u32::from_be_bytes([p[4], p[5], p[6], p[7]]);
    let loop_probe_id = u64::from_be_bytes([
        p[8], p[9], p[10], p[11], p[12], p[13], p[14], p[15],
    ]);
    let body_len = u16::from_be_bytes([p[16], p[17]]);
    if usize::from(body_len) > LOOPIX_CELL_BODY_BYTES {
        return Err(PqSigMixnetError::InvalidWireHeader);
    }
    let body = &p[LOOPIX_CELL_HEADER_BYTES..LOOPIX_CELL_HEADER_BYTES + usize::from(body_len)];
    Ok((
        session_id,
        sequence,
        LoopixCellMeta {
            kind,
            hop_remaining,
            delay_ms,
            loop_probe_id,
            body_len,
        },
        body,
    ))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledMixCell {
    pub release_time_ms: u64,
    pub kind: LoopixPacketKind,
    pub loop_probe_id: u64,
    pub frame: Vec<u8>,
}

pub struct LoopixMixNode {
    capacity: usize,
    queue: Vec<ScheduledMixCell>,
    pub dropped_cover_count: u64,
    pub forwarded_real_count: u64,
    pub forwarded_loop_count: u64,
}

impl LoopixMixNode {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            capacity,
            queue: Vec::with_capacity(capacity),
            dropped_cover_count: 0,
            forwarded_real_count: 0,
            forwarded_loop_count: 0,
        }
    }

    pub fn queued_len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    pub fn ingress_cell(
        &mut self,
        arrival_ms: u64,
        frame: Vec<u8>,
    ) -> Result<u64, PqSigMixnetError> {
        if self.queue.len() >= self.capacity {
            return Err(PqSigMixnetError::MixBufferFull);
        }
        let (_sid, _seq, info, _body) = decode_loopix_wire_frame(&frame)?;
        let release_time_ms = arrival_ms.saturating_add(u64::from(info.delay_ms));
        self.queue.push(ScheduledMixCell {
            release_time_ms,
            kind: info.kind,
            loop_probe_id: info.loop_probe_id,
            frame,
        });
        Ok(release_time_ms)
    }

    pub fn release_ready(&mut self, now_ms: u64) -> Vec<ScheduledMixCell> {
        self.queue.sort_by_key(|c| c.release_time_ms);
        let mut ready = Vec::new();
        let mut remaining = Vec::new();
        for cell in self.queue.drain(..) {
            if cell.release_time_ms <= now_ms {
                match cell.kind {
                    LoopixPacketKind::DropCover => {
                        self.dropped_cover_count += 1;
                    }
                    LoopixPacketKind::RealPayload => {
                        self.forwarded_real_count += 1;
                        ready.push(cell);
                    }
                    LoopixPacketKind::LoopCover => {
                        self.forwarded_loop_count += 1;
                        ready.push(cell);
                    }
                }
            } else {
                remaining.push(cell);
            }
        }
        self.queue = remaining;
        ready
    }
}

pub fn detect_trickle_attack(loops_sent: u32, loops_returned: u32, min_return_pct: u32) -> bool {
    if loops_sent == 0 {
        return false;
    }
    let pct = (u64::from(loops_returned) * 100u64) / u64::from(loops_sent);
    pct < u64::from(min_return_pct)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_loopix_poisson_delay_fixed_size_and_reordering() -> Result<(), PqSigMixnetError> {
        let rates = LoopixMixRatesQ24 {
            lambda_payload_q24: Q24_ONE / 2,
            lambda_drop_q24: Q24_ONE / 4,
            lambda_loop_q24: Q24_ONE / 4,
            mu_mix_q24: Q24_ONE * 20,
        };
        rates.validate()?;
        assert_eq!(rates.aggregate_lambda_q24(), u64::from(Q24_ONE));

        let d_fast = sample_exponential_delay_ms(Q24_ONE - 1_000_000, rates.mu_mix_q24, 1, 500)?;
        let d_slow = sample_exponential_delay_ms(1_000_000, rates.mu_mix_q24, 1, 500)?;
        assert!(d_slow > d_fast);

        let real_frame = encode_loopix_wire_frame(
            0x43_0001,
            1,
            LoopixCellMeta {
                kind: LoopixPacketKind::RealPayload,
                hop_remaining: 3,
                delay_ms: 80,
                loop_probe_id: 0,
                body_len: 12,
            },
            b"secret-share",
            0x1111,
        )?;
        let drop_frame = encode_loopix_wire_frame(
            0x43_0001,
            2,
            LoopixCellMeta {
                kind: LoopixPacketKind::DropCover,
                hop_remaining: 1,
                delay_ms: 20,
                loop_probe_id: 0,
                body_len: 0,
            },
            &[],
            0x2222,
        )?;
        let loop_frame = encode_loopix_wire_frame(
            0x43_0001,
            3,
            LoopixCellMeta {
                kind: LoopixPacketKind::LoopCover,
                hop_remaining: 3,
                delay_ms: 30,
                loop_probe_id: 777,
                body_len: 4,
            },
            b"ping",
            0x3333,
        )?;

        assert_eq!(real_frame.len(), LOOPIX_FIXED_FRAME_BYTES);
        assert_eq!(drop_frame.len(), LOOPIX_FIXED_FRAME_BYTES);
        assert_eq!(loop_frame.len(), LOOPIX_FIXED_FRAME_BYTES);
        const { assert!(LOOPIX_FIXED_FRAME_BYTES <= WIRE_MAX_FRAME_BYTES); }
        const { assert!(LOOPIX_FIXED_FRAME_BYTES < IPV6_MIN_MTU_BYTES); }

        let mut mix = LoopixMixNode::with_capacity(16);
        mix.ingress_cell(1_000, real_frame)?;
        mix.ingress_cell(1_005, drop_frame)?;
        mix.ingress_cell(1_010, loop_frame)?;

        let batch1 = mix.release_ready(1_050);
        assert_eq!(mix.dropped_cover_count, 1);
        assert_eq!(batch1.len(), 1);
        assert_eq!(batch1[0].kind, LoopixPacketKind::LoopCover);
        assert_eq!(batch1[0].loop_probe_id, 777);

        let batch2 = mix.release_ready(1_100);
        assert_eq!(batch2.len(), 1);
        assert_eq!(batch2[0].kind, LoopixPacketKind::RealPayload);
        assert!(mix.is_empty());

        assert!(!detect_trickle_attack(20, 19, 80));
        assert!(detect_trickle_attack(20, 10, 80));
        Ok(())
    }

    #[test]
    fn adv_loopix_mix_enforces_capacity_and_trickle_edge_cases() -> Result<(), PqSigMixnetError> {
        let frame = encode_loopix_wire_frame(
            1,
            1,
            LoopixCellMeta {
                kind: LoopixPacketKind::RealPayload,
                hop_remaining: 3,
                delay_ms: 10,
                loop_probe_id: 0,
                body_len: 2,
            },
            b"ok",
            0x11,
        )?;
        let mut mix = LoopixMixNode::with_capacity(1);
        let _ = mix.ingress_cell(0, frame.clone())?;
        assert_eq!(mix.ingress_cell(1, frame.clone()), Err(PqSigMixnetError::MixBufferFull));
        let mut bad = frame;
        bad[32] ^= 1;
        assert_eq!(decode_loopix_wire_frame(&bad), Err(PqSigMixnetError::InvalidWireHeader));
        assert!(!detect_trickle_attack(0, 0, 80));
        assert!(!detect_trickle_attack(10, 8, 80));
        assert!(detect_trickle_attack(10, 7, 80));
        Ok(())
    }
}