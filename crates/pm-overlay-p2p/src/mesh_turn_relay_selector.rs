use crate::nat_classifier_dual_stun::NatBehaviorClass;
use crate::skademlia_256bit_dht::NodeId256;
use crate::vivaldi_r4_height_coords::{VivaldiCoord, vivaldi_distance_ms};

pub const RELAY_MIN_REPUTATION_Q8: u8 = 179;
pub const RELAY_MIN_SPARE_UPLOAD_KBPS: u32 = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RelaySelectionError {
    NoEligibleRelays,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelayCandidate {
    pub node_id: NodeId256,
    pub nat_class: NatBehaviorClass,
    pub coord: VivaldiCoord,
    pub asn: u32,
    pub reputation_q8: u8,
    pub spare_upload_kbps: u32,
    pub bilateral_credit_balance: i64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelaySelectionResult {
    pub relay_id: NodeId256,
    pub estimated_triangular_rtt_ms: f32,
    pub relay_asn: u32,
}

#[must_use]
pub fn select_best_mesh_turn_relay(
    src_coord: VivaldiCoord,
    src_asn: u32,
    dst_coord: VivaldiCoord,
    dst_asn: u32,
    candidates: &[RelayCandidate],
) -> Result<RelaySelectionResult, RelaySelectionError> {
    let mut best: Option<(usize, f32, f32)> = None;

    let mut i = 0;
    while i < candidates.len() {
        let c = candidates[i];
        let nat_ok = matches!(c.nat_class, NatBehaviorClass::OpenInternet | NatBehaviorClass::FullCone);
        let rep_ok = c.reputation_q8 >= RELAY_MIN_REPUTATION_Q8;
        let bw_ok = c.spare_upload_kbps >= RELAY_MIN_SPARE_UPLOAD_KBPS;
        let asn_ok = c.asn != 0 && c.asn != src_asn && c.asn != dst_asn;

        if nat_ok && rep_ok && bw_ok && asn_ok {
            let tri_rtt = vivaldi_distance_ms(src_coord, c.coord)
                + vivaldi_distance_ms(c.coord, dst_coord);
            let credit_bonus = if c.bilateral_credit_balance > 0 { 0.90 } else { 1.0 };
            let bw_bonus = 10_000.0 / (c.spare_upload_kbps as f32 + 10_000.0);
            let cost = tri_rtt * credit_bonus * (0.75 + 0.25 * bw_bonus);

            match best {
                Some((_, best_cost, _)) if cost >= best_cost => {}
                _ => best = Some((i, cost, tri_rtt)),
            }
        }
        i += 1;
    }

    let Some((idx, _, tri_rtt)) = best else {
        return Err(RelaySelectionError::NoEligibleRelays);
    };

    Ok(RelaySelectionResult {
        relay_id: candidates[idx].node_id,
        estimated_triangular_rtt_ms: tri_rtt,
        relay_asn: candidates[idx].asn,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_selector_enforces_reputation_nat_and_asn_disjointness() {
        let src = VivaldiCoord { vec4: [0.0, 0.0, 0.0, 0.0], height_ms: 5.0, error: 0.1 };
        let dst = VivaldiCoord { vec4: [40.0, 0.0, 0.0, 0.0], height_ms: 5.0, error: 0.1 };

        let cands = [
            RelayCandidate {
                node_id: NodeId256([1u8; 32]),
                nat_class: NatBehaviorClass::OpenInternet,
                coord: VivaldiCoord { vec4: [20.0, 0.0, 0.0, 0.0], height_ms: 2.0, error: 0.1 },
                asn: 100,
                reputation_q8: 220,
                spare_upload_kbps: 50_000,
                bilateral_credit_balance: 10_000,
            },
            RelayCandidate {
                node_id: NodeId256([2u8; 32]),
                nat_class: NatBehaviorClass::OpenInternet,
                coord: VivaldiCoord { vec4: [22.0, 0.0, 0.0, 0.0], height_ms: 2.0, error: 0.1 },
                asn: 300,
                reputation_q8: 190,
                spare_upload_kbps: 20_000,
                bilateral_credit_balance: 0,
            },
        ];

        let Ok(sel) = select_best_mesh_turn_relay(src, 100, dst, 200, &cands) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(sel.relay_id, NodeId256([2u8; 32]));
        assert_eq!(sel.relay_asn, 300);
    }
}