use pm_overlay_p2p::{VivaldiCoord, vivaldi_distance_ms};

pub const KV_ROUTER_MAX_NODES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KvRouterError {
    NoEligibleStageNode,
    RouterFull,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KvInferenceNode {
    pub node_id: u64,
    pub stage_id: u16,
    pub coord: VivaldiCoord,
    pub free_kv4_blocks: u32,
    pub active_queue_depth: u16,
    pub cached_prefix_hash: u64,
    pub is_throttled: bool,
}

impl KvInferenceNode {
    const EMPTY: Self = Self {
        node_id: 0,
        stage_id: 0,
        coord: VivaldiCoord::origin(),
        free_kv4_blocks: 0,
        active_queue_depth: 0,
        cached_prefix_hash: 0,
        is_throttled: false,
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KvRouteRequest {
    pub stage_id: u16,
    pub requester_coord: VivaldiCoord,
    pub required_kv4_blocks: u32,
    pub prefix_hash: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KvRouteDecision {
    pub target_node_id: u64,
    pub prefix_cache_hit: bool,
    pub estimated_rtt_ms: f32,
}

pub struct SwarmKv4BitInferenceRouter {
    nodes: [KvInferenceNode; KV_ROUTER_MAX_NODES],
    occupied: [bool; KV_ROUTER_MAX_NODES],
}

impl SwarmKv4BitInferenceRouter {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            nodes: [KvInferenceNode::EMPTY; KV_ROUTER_MAX_NODES],
            occupied: [false; KV_ROUTER_MAX_NODES],
        }
    }

    #[must_use]
    pub fn upsert_node(&mut self, node: KvInferenceNode) -> Result<(), KvRouterError> {
        let mut free_slot: Option<usize> = None;
        let mut i = 0;
        while i < KV_ROUTER_MAX_NODES {
            if self.occupied[i] {
                if self.nodes[i].node_id == node.node_id {
                    self.nodes[i] = node;
                    return Ok(());
                }
            } else if free_slot.is_none() {
                free_slot = Some(i);
            }
            i += 1;
        }
        let Some(slot) = free_slot else {
            return Err(KvRouterError::RouterFull);
        };
        self.nodes[slot] = node;
        self.occupied[slot] = true;
        Ok(())
    }

    #[must_use]
    pub fn route(&self, req: KvRouteRequest) -> Result<KvRouteDecision, KvRouterError> {
        let mut best: Option<(usize, f32, bool, f32)> = None;
        let mut i = 0;
        while i < KV_ROUTER_MAX_NODES {
            if self.occupied[i] {
                let n = self.nodes[i];
                if n.stage_id == req.stage_id && n.free_kv4_blocks >= req.required_kv4_blocks {
                    let rtt = vivaldi_distance_ms(req.requester_coord, n.coord);
                    let cache_hit = req.prefix_hash != 0 && n.cached_prefix_hash == req.prefix_hash;
                    let queue_pen = (n.active_queue_depth as f32) * 12.0;
                    let throttle_pen = if n.is_throttled { 80.0 } else { 0.0 };
                    let cache_discount = if cache_hit { 0.35 } else { 1.0 };
                    let score = (rtt + queue_pen + throttle_pen) * cache_discount;

                    match best {
                        Some((_, best_score, _, _)) if score >= best_score => {}
                        _ => best = Some((i, score, cache_hit, rtt)),
                    }
                }
            }
            i += 1;
        }

        let Some((idx, _, hit, rtt)) = best else {
            return Err(KvRouterError::NoEligibleStageNode);
        };
        Ok(KvRouteDecision {
            target_node_id: self.nodes[idx].node_id,
            prefix_cache_hit: hit,
            estimated_rtt_ms: rtt,
        })
    }
}

impl Default for SwarmKv4BitInferenceRouter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kv4_router_prefers_prefix_cache_hit_with_sufficient_vram() {
        let mut router = SwarmKv4BitInferenceRouter::new();
        assert_eq!(
            router.upsert_node(KvInferenceNode {
                node_id: 1,
                stage_id: 0,
                coord: VivaldiCoord { vec4: [5.0, 0.0, 0.0, 0.0], height_ms: 2.0, error: 0.1 },
                free_kv4_blocks: 64,
                active_queue_depth: 1,
                cached_prefix_hash: 0x1111,
                is_throttled: false,
            }),
            Ok(())
        );
        assert_eq!(
            router.upsert_node(KvInferenceNode {
                node_id: 2,
                stage_id: 0,
                coord: VivaldiCoord { vec4: [12.0, 0.0, 0.0, 0.0], height_ms: 2.0, error: 0.1 },
                free_kv4_blocks: 64,
                active_queue_depth: 1,
                cached_prefix_hash: 0xABCD,
                is_throttled: false,
            }),
            Ok(())
        );

        let Ok(dec) = router.route(KvRouteRequest {
            stage_id: 0,
            requester_coord: VivaldiCoord::origin(),
            required_kv4_blocks: 16,
            prefix_hash: 0xABCD,
        }) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(dec.target_node_id, 2);
        assert!(dec.prefix_cache_hit);
    }
}