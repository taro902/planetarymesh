use alloc::vec::Vec;

use crate::vivaldi_locality::{ExpertReplicaNode, VivaldiCoordQ824};
use crate::{
    MoeError, MAX_WIRE_PAYLOAD_BYTES, MOE_WIRE_MAX_DATA_BYTES, MOE_WIRE_SUBHEADER_BYTES, Q824_ONE,
    WIRE_KIND_SPEC_MOE_MPC, WIRE_SUBKIND_SPARSE_MOE,
};

pub const MAX_ROUTES_PER_FRAME: usize = MOE_WIRE_MAX_DATA_BYTES / 16;
pub const MAX_OUTPUT_BODY_BYTES: usize = MOE_WIRE_MAX_DATA_BYTES - 32;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MoeWireMsgType {
    TokenRoutePlan = 0x01,
    ExpertActivationChunk = 0x02,
    ExpertOutputChunk = 0x03,
    VivaldiReplicaBeacon = 0x04,
    ChurnCancelHedge = 0x05,
}

impl MoeWireMsgType {
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x01 => Some(Self::TokenRoutePlan),
            0x02 => Some(Self::ExpertActivationChunk),
            0x03 => Some(Self::ExpertOutputChunk),
            0x04 => Some(Self::VivaldiReplicaBeacon),
            0x05 => Some(Self::ChurnCancelHedge),
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MoeWireHeader {
    pub msg_type: MoeWireMsgType,
    pub expert_id: u8,
    pub flags: u8,
    pub batch_id: u64,
    pub dispatch_nonce: u64,
    pub item_count: u16,
    pub chunk_idx: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoeWirePayload {
    pub wire_kind: u8,
    pub len: usize,
    pub data: [u8; MAX_WIRE_PAYLOAD_BYTES],
}

impl MoeWirePayload {
    pub fn as_slice(&self) -> &[u8] {
        &self.data[..self.len]
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct WireRouteEntry {
    pub token_idx: u16,
    pub expert_0: u8,
    pub expert_1: u8,
    pub weight_0_q824: i32,
    pub peer_0: u32,
    pub peer_1: u32,
}

fn read_u16_be(buf: &[u8], off: usize) -> Result<u16, MoeError> {
    let s = buf.get(off..off + 2).ok_or(MoeError::WirePayloadTooShort)?;
    Ok(u16::from_be_bytes([s[0], s[1]]))
}

fn read_u32_be(buf: &[u8], off: usize) -> Result<u32, MoeError> {
    let s = buf.get(off..off + 4).ok_or(MoeError::WirePayloadTooShort)?;
    Ok(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_i32_be(buf: &[u8], off: usize) -> Result<i32, MoeError> {
    let s = buf.get(off..off + 4).ok_or(MoeError::WirePayloadTooShort)?;
    Ok(i32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_u64_be(buf: &[u8], off: usize) -> Result<u64, MoeError> {
    let s = buf.get(off..off + 8).ok_or(MoeError::WirePayloadTooShort)?;
    Ok(u64::from_be_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

fn read_i64_be(buf: &[u8], off: usize) -> Result<i64, MoeError> {
    let s = buf.get(off..off + 8).ok_or(MoeError::WirePayloadTooShort)?;
    Ok(i64::from_be_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

fn write_hdr(dst: &mut [u8; MAX_WIRE_PAYLOAD_BYTES], hdr: &MoeWireHeader) {
    dst[0] = WIRE_SUBKIND_SPARSE_MOE;
    dst[1] = hdr.msg_type as u8;
    dst[2] = hdr.expert_id;
    dst[3] = hdr.flags;
    dst[4..12].copy_from_slice(&hdr.batch_id.to_be_bytes());
    dst[12..20].copy_from_slice(&hdr.dispatch_nonce.to_be_bytes());
    dst[20..22].copy_from_slice(&hdr.item_count.to_be_bytes());
    dst[22..24].copy_from_slice(&hdr.chunk_idx.to_be_bytes());
}

pub fn decode_header(payload: &[u8]) -> Result<MoeWireHeader, MoeError> {
    if payload.len() < MOE_WIRE_SUBHEADER_BYTES {
        return Err(MoeError::WirePayloadTooShort);
    }
    if payload.len() > MAX_WIRE_PAYLOAD_BYTES {
        return Err(MoeError::WirePayloadTooLarge);
    }
    if payload[0] != WIRE_SUBKIND_SPARSE_MOE {
        return Err(MoeError::InvalidWireSubKind);
    }
    let msg_type = MoeWireMsgType::from_u8(payload[1]).ok_or(MoeError::InvalidWireMsgType)?;
    Ok(MoeWireHeader {
        msg_type,
        expert_id: payload[2],
        flags: payload[3],
        batch_id: read_u64_be(payload, 4)?,
        dispatch_nonce: read_u64_be(payload, 12)?,
        item_count: read_u16_be(payload, 20)?,
        chunk_idx: read_u16_be(payload, 22)?,
    })
}

pub fn encode_route_plan(
    batch_id: u64,
    chunk_idx: u16,
    entries: &[WireRouteEntry],
) -> Result<MoeWirePayload, MoeError> {
    if entries.len() > MAX_ROUTES_PER_FRAME {
        return Err(MoeError::WirePayloadTooLarge);
    }
    let hdr = MoeWireHeader {
        msg_type: MoeWireMsgType::TokenRoutePlan,
        expert_id: 0,
        flags: 0,
        batch_id,
        dispatch_nonce: 0,
        item_count: entries.len() as u16,
        chunk_idx,
    };
    let mut data = [0u8; MAX_WIRE_PAYLOAD_BYTES];
    write_hdr(&mut data, &hdr);
    let mut off = MOE_WIRE_SUBHEADER_BYTES;
    for e in entries {
        if e.weight_0_q824 < 0 || i64::from(e.weight_0_q824) > Q824_ONE {
            return Err(MoeError::InvalidWeightSum);
        }
        data[off..off + 2].copy_from_slice(&e.token_idx.to_be_bytes());
        data[off + 2] = e.expert_0;
        data[off + 3] = e.expert_1;
        data[off + 4..off + 8].copy_from_slice(&e.weight_0_q824.to_be_bytes());
        data[off + 8..off + 12].copy_from_slice(&e.peer_0.to_be_bytes());
        data[off + 12..off + 16].copy_from_slice(&e.peer_1.to_be_bytes());
        off += 16;
    }
    Ok(MoeWirePayload {
        wire_kind: WIRE_KIND_SPEC_MOE_MPC,
        len: off,
        data,
    })
}

pub fn decode_route_plan(
    payload: &[u8],
) -> Result<(MoeWireHeader, Vec<WireRouteEntry>), MoeError> {
    let hdr = decode_header(payload)?;
    if hdr.msg_type != MoeWireMsgType::TokenRoutePlan {
        return Err(MoeError::InvalidWireMsgType);
    }
    let count = usize::from(hdr.item_count);
    if count > MAX_ROUTES_PER_FRAME {
        return Err(MoeError::WirePayloadTooLarge);
    }
    let needed = MOE_WIRE_SUBHEADER_BYTES + count * 16;
    if payload.len() < needed {
        return Err(MoeError::WirePayloadTooShort);
    }
    let mut entries = Vec::with_capacity(count);
    let mut off = MOE_WIRE_SUBHEADER_BYTES;
    for _ in 0..count {
        let w0 = read_i32_be(payload, off + 4)?;
        if w0 < 0 || i64::from(w0) > Q824_ONE {
            return Err(MoeError::InvalidWeightSum);
        }
        entries.push(WireRouteEntry {
            token_idx: read_u16_be(payload, off)?,
            expert_0: payload[off + 2],
            expert_1: payload[off + 3],
            weight_0_q824: w0,
            peer_0: read_u32_be(payload, off + 8)?,
            peer_1: read_u32_be(payload, off + 12)?,
        });
        off += 16;
    }
    Ok((hdr, entries))
}

pub fn encode_activation_chunk(
    batch_id: u64,
    dispatch_nonce: u64,
    expert_id: u8,
    chunk_idx: u16,
    is_hedge: bool,
    body: &[u8],
) -> Result<MoeWirePayload, MoeError> {
    if body.len() > MOE_WIRE_MAX_DATA_BYTES {
        return Err(MoeError::WirePayloadTooLarge);
    }
    let hdr = MoeWireHeader {
        msg_type: MoeWireMsgType::ExpertActivationChunk,
        expert_id,
        flags: if is_hedge { 0x01 } else { 0x00 },
        batch_id,
        dispatch_nonce,
        item_count: body.len() as u16,
        chunk_idx,
    };
    let mut data = [0u8; MAX_WIRE_PAYLOAD_BYTES];
    write_hdr(&mut data, &hdr);
    data[MOE_WIRE_SUBHEADER_BYTES..MOE_WIRE_SUBHEADER_BYTES + body.len()].copy_from_slice(body);
    Ok(MoeWirePayload {
        wire_kind: WIRE_KIND_SPEC_MOE_MPC,
        len: MOE_WIRE_SUBHEADER_BYTES + body.len(),
        data,
    })
}

pub fn decode_activation_chunk(payload: &[u8]) -> Result<(MoeWireHeader, &[u8]), MoeError> {
    let hdr = decode_header(payload)?;
    if hdr.msg_type != MoeWireMsgType::ExpertActivationChunk {
        return Err(MoeError::InvalidWireMsgType);
    }
    let len = usize::from(hdr.item_count);
    let body = payload
        .get(MOE_WIRE_SUBHEADER_BYTES..MOE_WIRE_SUBHEADER_BYTES + len)
        .ok_or(MoeError::WirePayloadTooShort)?;
    Ok((hdr, body))
}

pub fn encode_output_chunk(
    batch_id: u64,
    dispatch_nonce: u64,
    expert_id: u8,
    chunk_idx: u16,
    verify_digest: &[u8; 32],
    body: &[u8],
) -> Result<MoeWirePayload, MoeError> {
    if body.len() > MAX_OUTPUT_BODY_BYTES {
        return Err(MoeError::WirePayloadTooLarge);
    }
    let hdr = MoeWireHeader {
        msg_type: MoeWireMsgType::ExpertOutputChunk,
        expert_id,
        flags: 0,
        batch_id,
        dispatch_nonce,
        item_count: body.len() as u16,
        chunk_idx,
    };
    let mut data = [0u8; MAX_WIRE_PAYLOAD_BYTES];
    write_hdr(&mut data, &hdr);
    data[MOE_WIRE_SUBHEADER_BYTES..MOE_WIRE_SUBHEADER_BYTES + 32].copy_from_slice(verify_digest);
    data[MOE_WIRE_SUBHEADER_BYTES + 32..MOE_WIRE_SUBHEADER_BYTES + 32 + body.len()]
        .copy_from_slice(body);
    Ok(MoeWirePayload {
        wire_kind: WIRE_KIND_SPEC_MOE_MPC,
        len: MOE_WIRE_SUBHEADER_BYTES + 32 + body.len(),
        data,
    })
}

pub fn decode_output_chunk(
    payload: &[u8],
) -> Result<(MoeWireHeader, [u8; 32], &[u8]), MoeError> {
    let hdr = decode_header(payload)?;
    if hdr.msg_type != MoeWireMsgType::ExpertOutputChunk {
        return Err(MoeError::InvalidWireMsgType);
    }
    let d_slice = payload
        .get(MOE_WIRE_SUBHEADER_BYTES..MOE_WIRE_SUBHEADER_BYTES + 32)
        .ok_or(MoeError::WirePayloadTooShort)?;
    let mut digest = [0u8; 32];
    digest.copy_from_slice(d_slice);
    let len = usize::from(hdr.item_count);
    let body = payload
        .get(MOE_WIRE_SUBHEADER_BYTES + 32..MOE_WIRE_SUBHEADER_BYTES + 32 + len)
        .ok_or(MoeError::WirePayloadTooShort)?;
    Ok((hdr, digest, body))
}

pub fn encode_replica_beacon(epoch_seq: u64, node: &ExpertReplicaNode) -> MoeWirePayload {
    let hdr = MoeWireHeader {
        msg_type: MoeWireMsgType::VivaldiReplicaBeacon,
        expert_id: node.hosted_expert_count() as u8,
        flags: (if node.online { 0x01 } else { 0 }) | (if node.slashed { 0x02 } else { 0 }),
        batch_id: epoch_seq,
        dispatch_nonce: node.expert_bitmap,
        item_count: node.queue_depth,
        chunk_idx: node.max_queue_cap,
    };
    let mut data = [0u8; MAX_WIRE_PAYLOAD_BYTES];
    write_hdr(&mut data, &hdr);
    let off = MOE_WIRE_SUBHEADER_BYTES;
    data[off..off + 4].copy_from_slice(&node.peer_id.to_be_bytes());
    data[off + 4..off + 8].copy_from_slice(&node.asn_id.to_be_bytes());
    data[off + 8..off + 16].copy_from_slice(&node.coord.x_q824.to_be_bytes());
    data[off + 16..off + 24].copy_from_slice(&node.coord.y_q824.to_be_bytes());
    data[off + 24..off + 32].copy_from_slice(&node.coord.z_q824.to_be_bytes());
    data[off + 32..off + 40].copy_from_slice(&node.coord.height_q824.to_be_bytes());
    data[off + 40..off + 48].copy_from_slice(&node.reputation_q824.to_be_bytes());
    MoeWirePayload {
        wire_kind: WIRE_KIND_SPEC_MOE_MPC,
        len: off + 48,
        data,
    }
}

pub fn decode_replica_beacon(payload: &[u8]) -> Result<(u64, ExpertReplicaNode), MoeError> {
    let hdr = decode_header(payload)?;
    if hdr.msg_type != MoeWireMsgType::VivaldiReplicaBeacon {
        return Err(MoeError::InvalidWireMsgType);
    }
    let off = MOE_WIRE_SUBHEADER_BYTES;
    let peer_id = read_u32_be(payload, off)?;
    let asn_id = read_u32_be(payload, off + 4)?;
    let x = read_i64_be(payload, off + 8)?;
    let y = read_i64_be(payload, off + 16)?;
    let z = read_i64_be(payload, off + 24)?;
    let h = read_i64_be(payload, off + 32)?;
    let rep = read_i64_be(payload, off + 40)?;
    Ok((
        hdr.batch_id,
        ExpertReplicaNode {
            peer_id,
            asn_id,
            expert_bitmap: hdr.dispatch_nonce,
            coord: VivaldiCoordQ824::new(x, y, z, h),
            reputation_q824: rep,
            queue_depth: hdr.item_count,
            max_queue_cap: hdr.chunk_idx,
            slashed: (hdr.flags & 0x02) != 0,
            online: (hdr.flags & 0x01) != 0,
        },
    ))
}

pub fn encode_churn_cancel(
    batch_id: u64,
    dispatch_nonce: u64,
    expert_id: u8,
    departed_peer: u32,
) -> MoeWirePayload {
    let hdr = MoeWireHeader {
        msg_type: MoeWireMsgType::ChurnCancelHedge,
        expert_id,
        flags: 0,
        batch_id,
        dispatch_nonce,
        item_count: 1,
        chunk_idx: 0,
    };
    let mut data = [0u8; MAX_WIRE_PAYLOAD_BYTES];
    write_hdr(&mut data, &hdr);
    data[MOE_WIRE_SUBHEADER_BYTES..MOE_WIRE_SUBHEADER_BYTES + 4]
        .copy_from_slice(&departed_peer.to_be_bytes());
    MoeWirePayload {
        wire_kind: WIRE_KIND_SPEC_MOE_MPC,
        len: MOE_WIRE_SUBHEADER_BYTES + 4,
        data,
    }
}

pub fn decode_churn_cancel(payload: &[u8]) -> Result<(MoeWireHeader, u32), MoeError> {
    let hdr = decode_header(payload)?;
    if hdr.msg_type != MoeWireMsgType::ChurnCancelHedge {
        return Err(MoeError::InvalidWireMsgType);
    }
    let peer = read_u32_be(payload, MOE_WIRE_SUBHEADER_BYTES)?;
    Ok((hdr, peer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hedged_failover::{HedgedDispatchTable, ResponseOutcome, SlotStatus};
    use crate::sinkhorn_ot::{
        check_top2_capacity_feasible, exp2_q824, log2_q824, route_batch_top2_sinkhorn,
        uniform_feasible_caps, SinkhornConfig,
    };
    use crate::vivaldi_locality::{min_fiber_rtt_q824_from_km, ExpertReplicaDirectory};
    use crate::{
        FFN_FLOP_REDUCTION_FACTOR, NUM_EXPERTS, Q824_SHIFT, REP_TRUST_THRESHOLD_Q824, TOP_K,
    };

    #[test]
    fn q824_remez_math_and_moe_constants() {
        assert_eq!(FFN_FLOP_REDUCTION_FACTOR, 32);
        let one_exp = exp2_q824(0);
        assert!((one_exp - Q824_ONE).abs() <= 4);
        let two_exp = exp2_q824(Q824_ONE);
        assert!((two_exp - 2 * Q824_ONE).abs() <= 8);
        let log_two = log2_q824(2 * Q824_ONE);
        assert!((log_two - Q824_ONE).abs() <= 32);
        let log_one = log2_q824(Q824_ONE);
        assert!(log_one.abs() <= 32);
    }

    #[test]
    fn sinkhorn_hotspot_capacity_conservation_zero_drop() -> Result<(), MoeError> {
        let batch_size = 64usize;
        let caps = uniform_feasible_caps(batch_size, 1, 1);
        assert_eq!(caps[0], 2);
        assert!(check_top2_capacity_feasible(batch_size, &caps));

        let mut logits = alloc::vec![0i64; batch_size * NUM_EXPERTS];
        for b in 0..batch_size {
            for e in 0..NUM_EXPERTS {
                let pseudo = ((((b * 131 + e * 97) % 17) as i64) - 8) << (Q824_SHIFT - 3);
                let boost = if e < 2 { 8i64 << Q824_SHIFT } else { 0 };
                logits[b * NUM_EXPERTS + e] = pseudo + boost;
            }
        }

        let rtt_costs = [10i64 << Q824_SHIFT; NUM_EXPERTS];
        let queue_costs = [0i64; NUM_EXPERTS];
        let cfg = SinkhornConfig::default_balanced();
        let plan = route_batch_top2_sinkhorn(
            &logits,
            batch_size,
            &rtt_costs,
            &queue_costs,
            &caps,
            &cfg,
        )?;

        assert_eq!(plan.dropped_slots, 0);
        let mut total_load = 0u32;
        for e in 0..NUM_EXPERTS {
            assert!(plan.expert_loads[e] <= caps[e]);
            total_load += plan.expert_loads[e];
        }
        assert_eq!(total_load as usize, batch_size * TOP_K);

        for a in &plan.assignments {
            assert_eq!(a.assigned_count, 2);
            assert_ne!(a.expert_0, a.expert_1);
            assert_eq!(a.weight_0_q824 + a.weight_1_q824, Q824_ONE);
            assert!(a.weight_0_q824 >= a.weight_1_q824);
        }
        Ok(())
    }

    #[test]
    fn vivaldi_fiber_guard_and_asn_disjoint_cascade() -> Result<(), MoeError> {
        let mut src = VivaldiCoordQ824::new(0, 0, 0, Q824_ONE);
        let remote = VivaldiCoordQ824::new(30 << Q824_SHIFT, 40 << Q824_SHIFT, 0, Q824_ONE);
        let pred = src.predict_rtt_ms_q824(&remote);
        assert_eq!(pred, 52 << Q824_SHIFT);

        let min_5000km = min_fiber_rtt_q824_from_km(5000);
        assert_eq!(min_5000km, 50 << Q824_SHIFT);
        let spoof_res = src.apply_rtt_sample_guarded(&remote, 10 << Q824_SHIFT, 5000);
        assert_eq!(spoof_res, Err(MoeError::RttSpoofRejected));
        src.apply_rtt_sample_guarded(&remote, 60 << Q824_SHIFT, 5000)?;

        let mut dir = ExpertReplicaDirectory::new();
        dir.upsert_peer(ExpertReplicaNode {
            peer_id: 10,
            asn_id: 100,
            expert_bitmap: 0b11,
            coord: VivaldiCoordQ824::new(5 << Q824_SHIFT, 0, 0, Q824_ONE),
            reputation_q824: REP_TRUST_THRESHOLD_Q824 + Q824_ONE / 10,
            queue_depth: 1,
            max_queue_cap: 16,
            slashed: false,
            online: true,
        });
        dir.upsert_peer(ExpertReplicaNode {
            peer_id: 11,
            asn_id: 100,
            expert_bitmap: 0b11,
            coord: VivaldiCoordQ824::new(6 << Q824_SHIFT, 0, 0, Q824_ONE),
            reputation_q824: REP_TRUST_THRESHOLD_Q824 + Q824_ONE / 10,
            queue_depth: 1,
            max_queue_cap: 16,
            slashed: false,
            online: true,
        });
        dir.upsert_peer(ExpertReplicaNode {
            peer_id: 12,
            asn_id: 200,
            expert_bitmap: 0b11,
            coord: VivaldiCoordQ824::new(9 << Q824_SHIFT, 0, 0, Q824_ONE),
            reputation_q824: REP_TRUST_THRESHOLD_Q824 + Q824_ONE / 10,
            queue_depth: 1,
            max_queue_cap: 16,
            slashed: false,
            online: true,
        });
        dir.upsert_peer(ExpertReplicaNode {
            peer_id: 13,
            asn_id: 300,
            expert_bitmap: 0b11,
            coord: VivaldiCoordQ824::new(15 << Q824_SHIFT, 0, 0, Q824_ONE),
            reputation_q824: REP_TRUST_THRESHOLD_Q824 + Q824_ONE / 10,
            queue_depth: 1,
            max_queue_cap: 16,
            slashed: false,
            online: true,
        });
        dir.upsert_peer(ExpertReplicaNode {
            peer_id: 99,
            asn_id: 999,
            expert_bitmap: u64::MAX,
            coord: VivaldiCoordQ824::new(1 << Q824_SHIFT, 0, 0, Q824_ONE),
            reputation_q824: REP_TRUST_THRESHOLD_Q824 - 1,
            queue_depth: 0,
            max_queue_cap: 16,
            slashed: false,
            online: true,
        });

        let cascade = dir.select_asn_disjoint_cascade(&src, 0, Q824_ONE)?;
        assert_eq!(cascade.primary_peer, 10);
        assert_eq!(cascade.hedge_peer, Some(12));
        assert_eq!(cascade.backup_peer, Some(13));
        Ok(())
    }

    #[test]
    fn hedged_failover_byzantine_slash_and_idempotency() -> Result<(), MoeError> {
        let cascade = crate::vivaldi_locality::ReplicaCascade {
            expert_id: 7,
            primary_peer: 10,
            primary_rtt_q824: 12 << Q824_SHIFT,
            hedge_peer: Some(20),
            backup_peer: Some(30),
        };
        let mut table = HedgedDispatchTable::new(10);
        let cmd = table.dispatch_primary(0, cascade, 1_000, 15_000, 5_000, 60_000);
        assert_eq!(cmd.target_peer, 10);

        let hedges = table.poll_hedges_and_timeouts(25_000);
        assert_eq!(hedges.len(), 1);
        assert_eq!(hedges[0].target_peer, 20);
        assert!(hedges[0].is_hedge);

        let byz = table.accept_verified_response(0, 10, cmd.dispatch_nonce, false, [0xEE; 32])?;
        assert_eq!(
            byz,
            ResponseOutcome::ByzantineSlashedFailover {
                slashed_peer: 10,
                next_peer: None,
            }
        );

        let win = table.accept_verified_response(0, 20, cmd.dispatch_nonce, true, [0xAA; 32])?;
        assert_eq!(win, ResponseOutcome::CommittedHedge);

        let dup = table.accept_verified_response(0, 30, cmd.dispatch_nonce, true, [0xBB; 32])?;
        assert_eq!(dup, ResponseOutcome::DuplicateIgnored);

        let slot = table.slot(0).ok_or(MoeError::UnknownDispatchSlot)?;
        assert_eq!(slot.status, SlotStatus::Completed);
        assert_eq!(slot.commit_count, 1);
        assert_eq!(slot.committed_digest, [0xAA; 32]);
        assert_eq!(table.telemetry().byzantine_slashes, 1);
        assert_eq!(table.telemetry().late_duplicates_ignored, 1);
        Ok(())
    }

    #[test]
    fn wire_multiplexing_all_5_message_types_within_1120b() -> Result<(), MoeError> {
        let route = WireRouteEntry {
            token_idx: 3,
            expert_0: 12,
            expert_1: 47,
            weight_0_q824: 10_000_000,
            peer_0: 1001,
            peer_1: 2002,
        };
        let rp = encode_route_plan(42, 0, &[route])?;
        assert_eq!(rp.wire_kind, WIRE_KIND_SPEC_MOE_MPC);
        assert!(rp.len <= MAX_WIRE_PAYLOAD_BYTES);
        let (_, dec_routes) = decode_route_plan(rp.as_slice())?;
        assert_eq!(dec_routes, alloc::vec![route]);

        let act = encode_activation_chunk(42, 99, 12, 0, true, &[0x5A; 128])?;
        assert!(act.len <= MAX_WIRE_PAYLOAD_BYTES);
        let (ah, ab) = decode_activation_chunk(act.as_slice())?;
        assert_eq!(ah.flags, 0x01);
        assert_eq!(ab, &[0x5A; 128]);

        let out = encode_output_chunk(42, 99, 12, 0, &[0x77; 32], &[0x3C; 64])?;
        assert!(out.len <= MAX_WIRE_PAYLOAD_BYTES);
        let (_, od, ob) = decode_output_chunk(out.as_slice())?;
        assert_eq!(od, [0x77; 32]);
        assert_eq!(ob, &[0x3C; 64]);

        let node = ExpertReplicaNode {
            peer_id: 777,
            asn_id: 64512,
            expert_bitmap: (1u64 << 12) | (1u64 << 47),
            coord: VivaldiCoordQ824::new(10 << Q824_SHIFT, -5 << Q824_SHIFT, 2 << Q824_SHIFT, Q824_ONE),
            reputation_q824: REP_TRUST_THRESHOLD_Q824,
            queue_depth: 3,
            max_queue_cap: 32,
            slashed: false,
            online: true,
        };
        let bc = encode_replica_beacon(88, &node);
        assert!(bc.len <= MAX_WIRE_PAYLOAD_BYTES);
        let (ep, dec_node) = decode_replica_beacon(bc.as_slice())?;
        assert_eq!(ep, 88);
        assert_eq!(dec_node, node);

        let cc = encode_churn_cancel(42, 99, 12, 1001);
        assert!(cc.len <= MAX_WIRE_PAYLOAD_BYTES);
        let (_, dp) = decode_churn_cancel(cc.as_slice())?;
        assert_eq!(dp, 1001);
        Ok(())
    }
}