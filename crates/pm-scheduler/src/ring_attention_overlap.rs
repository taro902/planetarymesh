use alloc::vec::Vec;

pub const Q824_ONE: u64 = 1u64 << 24;
pub const RING_BLOCK_TOKENS: u64 = 4_096;
pub const RING_BROWSERS: u64 = 32;
pub const RING_CONTEXT_128K: u64 = RING_BROWSERS * RING_BLOCK_TOKENS;

pub const RING_QUERY_HEADS_70B: u64 = 64;
pub const RING_KV_HEADS_70B: u64 = 8;
pub const RING_HEAD_DIM: u64 = 128;

pub const RING_BLOCK_FLOPS: u64 =
    4 * RING_QUERY_HEADS_70B * RING_BLOCK_TOKENS * RING_BLOCK_TOKENS * RING_HEAD_DIM;
pub const RING_BLOCK_KV_Q2_BYTES: u64 =
    2 * RING_KV_HEADS_70B * RING_BLOCK_TOKENS * RING_HEAD_DIM / 4;

pub const WIRE_HEADER_LEN: usize = 32;
pub const MAX_WIRE_PAYLOAD: usize = 1120;
pub const MAX_WIRE_FRAME: usize = WIRE_HEADER_LEN + MAX_WIRE_PAYLOAD;
pub const IPV6_MIN_MTU: usize = 1280;
pub const WIRE_KIND_MPC_SCHED: u8 = 14;
pub const WIRE_SUBKIND_RING_KV: u8 = 0x05;
pub const MSG_RING_KV_HANDOFF: u8 = 0x01;
pub const MSG_RING_PREMIGRATION: u8 = 0x02;
pub const RING_WIRE_SUBHEADER_LEN: usize = 24;
pub const RING_MAX_CHUNK_DATA: usize = MAX_WIRE_PAYLOAD - RING_WIRE_SUBHEADER_LEN;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RingOverlapError {
    InvalidParameter,
    InvalidDeviceClass,
    InvalidRingStep,
    InvalidWireFrame,
    OverlapBelow100Percent,
    VerificationFailed,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DeviceProfile {
    Mobile5g,
    LaptopFiber,
    DesktopFiber,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DeviceLinkSpec {
    pub profile: DeviceProfile,
    pub flops_per_sec: u64,
    pub bits_per_sec: u64,
    pub latency_us: u64,
}

impl DeviceLinkSpec {
    pub const MOBILE_5G: Self = Self {
        profile: DeviceProfile::Mobile5g,
        flops_per_sec: 500_000_000_000,
        bits_per_sec: 50_000_000,
        latency_us: 25_000,
    };

    pub const LAPTOP_FIBER: Self = Self {
        profile: DeviceProfile::LaptopFiber,
        flops_per_sec: 1_000_000_000_000,
        bits_per_sec: 100_000_000,
        latency_us: 15_000,
    };

    pub const DESKTOP_FIBER: Self = Self {
        profile: DeviceProfile::DesktopFiber,
        flops_per_sec: 2_000_000_000_000,
        bits_per_sec: 200_000_000,
        latency_us: 15_000,
    };
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RingOverlapReport {
    pub t_comp_us: u64,
    pub t_comm_us: u64,
    pub t_xfer_us: u64,
    pub overlap_q824: u64,
    pub headroom_q824: u64,
    pub full_overlap: bool,
}

pub const fn compute_ring_overlap(
    spec: DeviceLinkSpec,
) -> Result<RingOverlapReport, RingOverlapError> {
    if spec.flops_per_sec == 0 || spec.bits_per_sec == 0 {
        return Err(RingOverlapError::InvalidParameter);
    }
    let comp_num = (RING_BLOCK_FLOPS as u128) * 1_000_000u128;
    let t_comp_us = (comp_num / (spec.flops_per_sec as u128)) as u64;
    let xfer_num = (RING_BLOCK_KV_Q2_BYTES as u128) * 8u128 * 1_000_000u128;
    let t_xfer_us = (xfer_num / (spec.bits_per_sec as u128)) as u64;
    let t_comm_us = spec.latency_us.saturating_add(t_xfer_us);
    if t_comm_us == 0 {
        return Err(RingOverlapError::InvalidParameter);
    }
    let headroom_u128 = ((t_comp_us as u128) << 24) / (t_comm_us as u128);
    let headroom_q824 = if headroom_u128 > (u64::MAX as u128) {
        u64::MAX
    } else {
        headroom_u128 as u64
    };
    let full_overlap = t_comp_us >= t_comm_us;
    let overlap_q824 = if full_overlap {
        Q824_ONE
    } else {
        headroom_q824
    };
    Ok(RingOverlapReport {
        t_comp_us,
        t_comm_us,
        t_xfer_us,
        overlap_q824,
        headroom_q824,
        full_overlap,
    })
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RingStepAssignment {
    pub step: u32,
    pub compute_kv_owner: u32,
    pub send_to_peer: u32,
    pub recv_from_peer: u32,
}

pub fn build_ring_schedule(
    node_id: u32,
    num_nodes: u32,
) -> Result<Vec<RingStepAssignment>, RingOverlapError> {
    if num_nodes == 0 || node_id >= num_nodes {
        return Err(RingOverlapError::InvalidParameter);
    }
    let n64 = u64::from(num_nodes);
    let id64 = u64::from(node_id);
    let send_to = ((id64 + 1) % n64) as u32;
    let recv_from = ((id64 + n64 - 1) % n64) as u32;
    let mut plan = Vec::with_capacity(num_nodes as usize);
    let mut step = 0u32;
    while step < num_nodes {
        let kv_owner = ((id64 + n64 - u64::from(step)) % n64) as u32;
        plan.push(RingStepAssignment {
            step,
            compute_kv_owner: kv_owner,
            send_to_peer: send_to,
            recv_from_peer: recv_from,
        });
        step += 1;
    }
    Ok(plan)
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RingKvWireHeader {
    pub msg_type: u8,
    pub src_node: u8,
    pub dst_node: u8,
    pub ring_step: u8,
    pub seq_id: u32,
    pub logical_page: u32,
    pub phys_block: u32,
    pub chunk_idx: u16,
    pub total_chunks: u16,
    pub payload_len: u16,
}

pub fn encode_ring_kv_wire(
    hdr: &RingKvWireHeader,
    data: &[u8],
    out: &mut [u8],
) -> Result<usize, RingOverlapError> {
    if (hdr.msg_type != MSG_RING_KV_HANDOFF && hdr.msg_type != MSG_RING_PREMIGRATION)
        || data.len() > RING_MAX_CHUNK_DATA
        || data.len() != hdr.payload_len as usize
        || hdr.total_chunks == 0
        || hdr.chunk_idx >= hdr.total_chunks
    {
        return Err(RingOverlapError::InvalidWireFrame);
    }
    let total = RING_WIRE_SUBHEADER_LEN + data.len();
    if total > MAX_WIRE_PAYLOAD || out.len() < total {
        return Err(RingOverlapError::InvalidWireFrame);
    }
    out[0] = WIRE_SUBKIND_RING_KV;
    out[1] = hdr.msg_type;
    out[2] = hdr.src_node;
    out[3] = hdr.dst_node;
    out[4] = hdr.ring_step;
    out[5] = 0;
    let sb = hdr.seq_id.to_be_bytes();
    out[6] = sb[0];
    out[7] = sb[1];
    out[8] = sb[2];
    out[9] = sb[3];
    let lb = hdr.logical_page.to_be_bytes();
    out[10] = lb[0];
    out[11] = lb[1];
    out[12] = lb[2];
    out[13] = lb[3];
    let pb = hdr.phys_block.to_be_bytes();
    out[14] = pb[0];
    out[15] = pb[1];
    out[16] = pb[2];
    out[17] = pb[3];
    let cb = hdr.chunk_idx.to_be_bytes();
    out[18] = cb[0];
    out[19] = cb[1];
    let tb = hdr.total_chunks.to_be_bytes();
    out[20] = tb[0];
    out[21] = tb[1];
    let db = hdr.payload_len.to_be_bytes();
    out[22] = db[0];
    out[23] = db[1];
    let mut i = 0usize;
    while i < data.len() {
        out[RING_WIRE_SUBHEADER_LEN + i] = data[i];
        i += 1;
    }
    Ok(total)
}

pub fn decode_ring_kv_wire(inp: &[u8]) -> Result<(RingKvWireHeader, &[u8]), RingOverlapError> {
    if inp.len() < RING_WIRE_SUBHEADER_LEN || inp.len() > MAX_WIRE_PAYLOAD {
        return Err(RingOverlapError::InvalidWireFrame);
    }
    if inp[0] != WIRE_SUBKIND_RING_KV
        || (inp[1] != MSG_RING_KV_HANDOFF && inp[1] != MSG_RING_PREMIGRATION)
        || inp[5] != 0
    {
        return Err(RingOverlapError::InvalidWireFrame);
    }
    let chunk_idx = u16::from_be_bytes([inp[18], inp[19]]);
    let total_chunks = u16::from_be_bytes([inp[20], inp[21]]);
    let payload_len = u16::from_be_bytes([inp[22], inp[23]]);
    if total_chunks == 0
        || chunk_idx >= total_chunks
        || (payload_len as usize) > RING_MAX_CHUNK_DATA
        || inp.len() != RING_WIRE_SUBHEADER_LEN + (payload_len as usize)
    {
        return Err(RingOverlapError::InvalidWireFrame);
    }
    let hdr = RingKvWireHeader {
        msg_type: inp[1],
        src_node: inp[2],
        dst_node: inp[3],
        ring_step: inp[4],
        seq_id: u32::from_be_bytes([inp[6], inp[7], inp[8], inp[9]]),
        logical_page: u32::from_be_bytes([inp[10], inp[11], inp[12], inp[13]]),
        phys_block: u32::from_be_bytes([inp[14], inp[15], inp[16], inp[17]]),
        chunk_idx,
        total_chunks,
        payload_len,
    };
    Ok((hdr, &inp[RING_WIRE_SUBHEADER_LEN..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ensure(cond: bool) -> Result<(), RingOverlapError> {
        if cond {
            Ok(())
        } else {
            Err(RingOverlapError::VerificationFailed)
        }
    }

    #[test]
    fn test_ring_attention_100pct_overlap_all_three_classes() -> Result<(), RingOverlapError> {
        ensure(RING_CONTEXT_128K == 131_072)?;
        ensure(RING_BLOCK_TOKENS == 4_096)?;
        ensure(RING_BROWSERS == 32)?;

        let specs = [
            DeviceLinkSpec::MOBILE_5G,
            DeviceLinkSpec::LAPTOP_FIBER,
            DeviceLinkSpec::DESKTOP_FIBER,
        ];
        let mut i = 0usize;
        while i < specs.len() {
            let rep = compute_ring_overlap(specs[i])?;
            ensure(rep.full_overlap)?;
            ensure(rep.overlap_q824 == Q824_ONE)?;
            ensure(rep.t_comp_us > rep.t_comm_us)?;
            ensure(rep.headroom_q824 > Q824_ONE)?;
            i += 1;
        }

        let sched = build_ring_schedule(7, RING_BROWSERS as u32)?;
        ensure(sched.len() == 32)?;
        let mut seen = [false; 32];
        let mut s = 0usize;
        while s < sched.len() {
            let owner = sched[s].compute_kv_owner as usize;
            ensure(!seen[owner])?;
            seen[owner] = true;
            s += 1;
        }
        Ok(())
    }

    #[test]
    fn test_ring_wire_kind14_subkind05_roundtrip() -> Result<(), RingOverlapError> {
        let payload = [0xA5u8; 256];
        let hdr = RingKvWireHeader {
            msg_type: MSG_RING_KV_HANDOFF,
            src_node: 3,
            dst_node: 4,
            ring_step: 9,
            seq_id: 77,
            logical_page: 128,
            phys_block: 512,
            chunk_idx: 2,
            total_chunks: 16,
            payload_len: payload.len() as u16,
        };
        let mut wire = [0u8; MAX_WIRE_PAYLOAD];
        let n = encode_ring_kv_wire(&hdr, &payload, &mut wire)?;
        ensure(n <= MAX_WIRE_PAYLOAD)?;
        ensure(WIRE_HEADER_LEN + n <= MAX_WIRE_FRAME)?;
        ensure(MAX_WIRE_FRAME < IPV6_MIN_MTU)?;
        let (dec_hdr, dec_data) = decode_ring_kv_wire(&wire[..n])?;
        ensure(dec_hdr == hdr)?;
        ensure(dec_data == payload.as_slice())?;
        let extreme = compute_ring_overlap(DeviceLinkSpec {
            profile: DeviceProfile::DesktopFiber,
            flops_per_sec: 1,
            bits_per_sec: u64::MAX,
            latency_us: 1,
        })?;
        ensure(extreme.headroom_q824 == u64::MAX && extreme.full_overlap)
    }

    #[test]
    fn adv_ring_overlap_rejects_zero_rates_and_invalid_node_id() {
        assert_eq!(
            compute_ring_overlap(DeviceLinkSpec {
                profile: DeviceProfile::Mobile5g,
                flops_per_sec: 0,
                bits_per_sec: 1_000,
                latency_us: 1,
            }),
            Err(RingOverlapError::InvalidParameter)
        );
        assert_eq!(
            compute_ring_overlap(DeviceLinkSpec {
                profile: DeviceProfile::Mobile5g,
                flops_per_sec: 1_000,
                bits_per_sec: 0,
                latency_us: 1,
            }),
            Err(RingOverlapError::InvalidParameter)
        );
        assert_eq!(build_ring_schedule(0, 0), Err(RingOverlapError::InvalidParameter));
        assert_eq!(build_ring_schedule(4, 4), Err(RingOverlapError::InvalidParameter));
        assert_eq!(decode_ring_kv_wire(&[0u8; 4]), Err(RingOverlapError::InvalidWireFrame));
    }
}