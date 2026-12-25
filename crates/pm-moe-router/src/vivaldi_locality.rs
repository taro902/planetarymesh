use alloc::vec::Vec;

use crate::sinkhorn_ot::{div_q824, mul_q824};
use crate::{
    MoeError, FIBER_SPEED_KM_PER_MS, NUM_EXPERTS, Q824_ONE, Q824_SHIFT, REP_TRUST_THRESHOLD_Q824,
};

const MAX_SPRING_STEP_Q824: i64 = 12i64 << Q824_SHIFT;
const DEFAULT_CE_Q824: i64 = Q824_ONE / 4;
const DEFAULT_CC_Q824: i64 = Q824_ONE / 4;
const MAX_COORD_Q824: i64 = 500i64 << Q824_SHIFT;
const MIN_HEIGHT_Q824: i64 = Q824_ONE / 16;

pub const fn isqrt_u128(n: u128) -> u128 {
    if n == 0 {
        return 0;
    }
    let shift = (128 - n.leading_zeros()).div_ceil(2);
    let mut x = 1u128 << shift;
    loop {
        let y = (x + n / x) >> 1;
        if y >= x {
            return x;
        }
        x = y;
    }
}

pub const fn min_fiber_rtt_q824_from_km(distance_km: u64) -> i64 {
    let num = (distance_km as u128) * 2u128 * (Q824_ONE as u128);
    let q = num / (FIBER_SPEED_KM_PER_MS as u128);
    if q > (i64::MAX as u128) {
        i64::MAX
    } else {
        q as i64
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct VivaldiCoordQ824 {
    pub x_q824: i64,
    pub y_q824: i64,
    pub z_q824: i64,
    pub height_q824: i64,
    pub error_q824: i64,
}

impl VivaldiCoordQ824 {
    pub const fn new(x_q824: i64, y_q824: i64, z_q824: i64, height_q824: i64) -> Self {
        let h = if height_q824 < MIN_HEIGHT_Q824 {
            MIN_HEIGHT_Q824
        } else {
            height_q824
        };
        Self {
            x_q824,
            y_q824,
            z_q824,
            height_q824: h,
            error_q824: Q824_ONE,
        }
    }

    pub const fn predict_rtt_ms_q824(&self, other: &Self) -> i64 {
        let dx = ((self.x_q824 as i128) - (other.x_q824 as i128)).unsigned_abs();
        let dy = ((self.y_q824 as i128) - (other.y_q824 as i128)).unsigned_abs();
        let dz = ((self.z_q824 as i128) - (other.z_q824 as i128)).unsigned_abs();
        let sq = dx
            .saturating_mul(dx)
            .saturating_add(dy.saturating_mul(dy))
            .saturating_add(dz.saturating_mul(dz));
        let root = isqrt_u128(sq);
        let euclid = if root > (i64::MAX as u128) {
            i64::MAX
        } else {
            root as i64
        };
        euclid
            .saturating_add(self.height_q824)
            .saturating_add(other.height_q824)
    }

    pub fn apply_rtt_sample_guarded(
        &mut self,
        remote: &Self,
        measured_rtt_ms_q824: i64,
        geo_lower_bound_km: u64,
    ) -> Result<(), MoeError> {
        let min_fiber = min_fiber_rtt_q824_from_km(geo_lower_bound_km);
        if measured_rtt_ms_q824 < min_fiber || measured_rtt_ms_q824 <= 0 {
            return Err(MoeError::RttSpoofRejected);
        }

        let err_sum = self.error_q824.saturating_add(remote.error_q824);
        let weight = if err_sum <= 0 {
            Q824_ONE / 2
        } else {
            div_q824(self.error_q824, err_sum)
        };

        let pred = self.predict_rtt_ms_q824(remote);
        let diff = measured_rtt_ms_q824.saturating_sub(pred);
        let abs_diff = diff.unsigned_abs() as i64;
        let rel_err = div_q824(abs_diff, measured_rtt_ms_q824);
        let ce_w = mul_q824(DEFAULT_CE_Q824, weight);
        let one_m = Q824_ONE.saturating_sub(ce_w);
        self.error_q824 = mul_q824(rel_err, ce_w)
            .saturating_add(mul_q824(self.error_q824, one_m))
            .clamp(Q824_ONE / 64, Q824_ONE * 2);

        let raw_step = mul_q824(mul_q824(DEFAULT_CC_Q824, weight), diff);
        let step = raw_step.clamp(-MAX_SPRING_STEP_Q824, MAX_SPRING_STEP_Q824);

        let dx = self.x_q824.saturating_sub(remote.x_q824);
        let dy = self.y_q824.saturating_sub(remote.y_q824);
        let dz = self.z_q824.saturating_sub(remote.z_q824);
        let ux_abs = dx.unsigned_abs() as u128;
        let uy_abs = dy.unsigned_abs() as u128;
        let uz_abs = dz.unsigned_abs() as u128;
        let norm_sq = ux_abs
            .saturating_mul(ux_abs)
            .saturating_add(uy_abs.saturating_mul(uy_abs))
            .saturating_add(uz_abs.saturating_mul(uz_abs));
        let norm_u = isqrt_u128(norm_sq);
        let norm = if norm_u > (i64::MAX as u128) {
            i64::MAX
        } else {
            norm_u as i64
        };

        if norm > 0 {
            let ux = div_q824(dx, norm);
            let uy = div_q824(dy, norm);
            let uz = div_q824(dz, norm);
            self.x_q824 = self
                .x_q824
                .saturating_add(mul_q824(step, ux))
                .clamp(-MAX_COORD_Q824, MAX_COORD_Q824);
            self.y_q824 = self
                .y_q824
                .saturating_add(mul_q824(step, uy))
                .clamp(-MAX_COORD_Q824, MAX_COORD_Q824);
            self.z_q824 = self
                .z_q824
                .saturating_add(mul_q824(step, uz))
                .clamp(-MAX_COORD_Q824, MAX_COORD_Q824);
        }
        let h_delta = step / 4;
        self.height_q824 = self
            .height_q824
            .saturating_add(h_delta)
            .clamp(MIN_HEIGHT_Q824, MAX_COORD_Q824);
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ExpertReplicaNode {
    pub peer_id: u32,
    pub asn_id: u32,
    pub expert_bitmap: u64,
    pub coord: VivaldiCoordQ824,
    pub reputation_q824: i64,
    pub queue_depth: u16,
    pub max_queue_cap: u16,
    pub slashed: bool,
    pub online: bool,
}

impl ExpertReplicaNode {
    pub const fn hosts_expert(&self, expert_id: usize) -> bool {
        if expert_id >= NUM_EXPERTS {
            return false;
        }
        ((self.expert_bitmap >> (expert_id as u32)) & 1) == 1
    }

    pub const fn hosted_expert_count(&self) -> u32 {
        self.expert_bitmap.count_ones()
    }

    pub const fn is_eligible(&self, expert_id: usize) -> bool {
        self.online
            && !self.slashed
            && self.reputation_q824 >= REP_TRUST_THRESHOLD_Q824
            && self.queue_depth < self.max_queue_cap
            && self.hosts_expert(expert_id)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ReplicaCascade {
    pub expert_id: u8,
    pub primary_peer: u32,
    pub primary_rtt_q824: i64,
    pub hedge_peer: Option<u32>,
    pub backup_peer: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct ExpertReplicaDirectory {
    peers: Vec<ExpertReplicaNode>,
}

impl ExpertReplicaDirectory {
    pub const fn new() -> Self {
        Self { peers: Vec::new() }
    }

    pub fn upsert_peer(&mut self, node: ExpertReplicaNode) {
        for existing in &mut self.peers {
            if existing.peer_id == node.peer_id {
                *existing = node;
                return;
            }
        }
        self.peers.push(node);
    }

    pub fn slash_peer_byzantine(&mut self, peer_id: u32) {
        for peer in &mut self.peers {
            if peer.peer_id == peer_id {
                peer.slashed = true;
                peer.reputation_q824 = 0;
                peer.online = false;
                return;
            }
        }
    }

    pub fn mark_peer_churned(&mut self, peer_id: u32) {
        for peer in &mut self.peers {
            if peer.peer_id == peer_id {
                peer.online = false;
                return;
            }
        }
    }

    pub fn select_asn_disjoint_cascade(
        &self,
        src_coord: &VivaldiCoordQ824,
        expert_id: usize,
        queue_penalty_per_item_q824: i64,
    ) -> Result<ReplicaCascade, MoeError> {
        if expert_id >= NUM_EXPERTS {
            return Err(MoeError::InvalidExpertId);
        }
        let mut ranked: Vec<(i64, i64, u32, u32)> = Vec::new();
        for p in &self.peers {
            if p.is_eligible(expert_id) {
                let rtt = src_coord.predict_rtt_ms_q824(&p.coord);
                let q_pen = queue_penalty_per_item_q824.saturating_mul(i64::from(p.queue_depth));
                let score = rtt.saturating_add(q_pen);
                ranked.push((score, rtt, p.asn_id, p.peer_id));
            }
        }
        if ranked.is_empty() {
            return Err(MoeError::NoHealthyReplica);
        }
        ranked.sort_unstable_by(|a, b| a.0.cmp(&b.0).then_with(|| a.3.cmp(&b.3)));

        let (_, primary_rtt, primary_asn, primary_peer) = ranked[0];
        let mut hedge_peer: Option<u32> = None;
        let mut hedge_asn: Option<u32> = None;
        for &(_, _, asn, pid) in &ranked[1..] {
            if asn != primary_asn {
                hedge_peer = Some(pid);
                hedge_asn = Some(asn);
                break;
            }
        }
        if hedge_peer.is_none() && ranked.len() > 1 {
            hedge_peer = Some(ranked[1].3);
            hedge_asn = Some(ranked[1].2);
        }

        let mut backup_peer: Option<u32> = None;
        for &(_, _, asn, pid) in &ranked[1..] {
            if Some(pid) != hedge_peer && asn != primary_asn && Some(asn) != hedge_asn {
                backup_peer = Some(pid);
                break;
            }
        }
        if backup_peer.is_none() {
            for &(_, _, _, pid) in &ranked[1..] {
                if Some(pid) != hedge_peer {
                    backup_peer = Some(pid);
                    break;
                }
            }
        }

        Ok(ReplicaCascade {
            expert_id: expert_id as u8,
            primary_peer,
            primary_rtt_q824: primary_rtt,
            hedge_peer,
            backup_peer,
        })
    }

    pub fn compute_locality_cost_vectors(
        &self,
        src_coord: &VivaldiCoordQ824,
        queue_penalty_per_item_q824: i64,
    ) -> ([i64; NUM_EXPERTS], [i64; NUM_EXPERTS], [bool; NUM_EXPERTS]) {
        let mut rtt_costs = [0i64; NUM_EXPERTS];
        let mut queue_costs = [0i64; NUM_EXPERTS];
        let mut available = [false; NUM_EXPERTS];
        for e in 0..NUM_EXPERTS {
            if let Ok(cascade) =
                self.select_asn_disjoint_cascade(src_coord, e, queue_penalty_per_item_q824)
            {
                rtt_costs[e] = cascade.primary_rtt_q824;
                let mut q_val = 0i64;
                for p in &self.peers {
                    if p.peer_id == cascade.primary_peer {
                        q_val = i64::from(p.queue_depth) << Q824_SHIFT;
                        break;
                    }
                }
                queue_costs[e] = q_val;
                available[e] = true;
            }
        }
        (rtt_costs, queue_costs, available)
    }
}