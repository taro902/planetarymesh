use alloc::vec::Vec;

use crate::EagleDisaggError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolRole {
    PrefillFiber,
    DecodeEdge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPhase {
    Idle,
    Prefilling,
    Handoff,
    Decoding,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolNode {
    pub node_id: u16,
    pub role: PoolRole,
    pub alive: bool,
    pub used_pages: u32,
    pub max_pages: u32,
    pub bw_mbps: u32,
    pub rtt_ms: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisaggSession {
    pub session_id: u64,
    pub phase: SessionPhase,
    pub prefill_node: Option<u16>,
    pub decode_node: Option<u16>,
    pub total_pages: u32,
    pub prefill_pages: u32,
    pub decode_pages: u32,
    pub in_flight_chunks: u32,
}

pub struct DisaggregatedMeshRouter {
    nodes: Vec<PoolNode>,
    sessions: Vec<DisaggSession>,
    pub total_pages_transferred: u64,
    pub total_reroutes: u64,
}

impl Default for DisaggregatedMeshRouter {
    fn default() -> Self {
        Self::new()
    }
}

impl DisaggregatedMeshRouter {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            sessions: Vec::new(),
            total_pages_transferred: 0,
            total_reroutes: 0,
        }
    }

    pub fn register_node(&mut self, node: PoolNode) {
        if let Some(existing) = self.nodes.iter_mut().find(|n| n.node_id == node.node_id) {
            *existing = node;
        } else {
            self.nodes.push(node);
        }
    }

    fn select_best_node(&self, role: PoolRole, needed_pages: u32) -> Option<u16> {
        self.nodes
            .iter()
            .filter(|n| {
                n.role == role
                    && n.alive
                    && n.used_pages
                        .checked_add(needed_pages)
                        .is_some_and(|next| next <= n.max_pages)
            })
            .min_by_key(|n| (n.used_pages, n.rtt_ms, n.node_id))
            .map(|n| n.node_id)
    }

    fn node_is_alive(&self, node_id: u16) -> bool {
        self.nodes
            .iter()
            .find(|n| n.node_id == node_id)
            .is_some_and(|n| n.alive)
    }

    fn adjust_node_pages(&mut self, node_id: u16, delta: i64) -> Result<(), EagleDisaggError> {
        let node = self
            .nodes
            .iter_mut()
            .find(|n| n.node_id == node_id)
            .ok_or(EagleDisaggError::NodeNotFound)?;
        let next = i64::from(node.used_pages) + delta;
        if next < 0 || next > i64::from(node.max_pages) {
            return Err(EagleDisaggError::PoolCapacityExceeded);
        }
        node.used_pages = next as u32;
        Ok(())
    }

    fn find_session_idx(&self, session_id: u64) -> Result<usize, EagleDisaggError> {
        self.sessions
            .iter()
            .position(|s| s.session_id == session_id)
            .ok_or(EagleDisaggError::SessionNotFound)
    }

    pub fn start_prefill(
        &mut self,
        session_id: u64,
        total_pages: u32,
    ) -> Result<u16, EagleDisaggError> {
        if total_pages == 0 {
            return Err(EagleDisaggError::InvalidSessionTransition);
        }
        let prefill_id = self
            .select_best_node(PoolRole::PrefillFiber, total_pages)
            .ok_or(EagleDisaggError::NodeUnavailable)?;
        if let Ok(idx) = self.find_session_idx(session_id) {
            if self.sessions[idx].phase != SessionPhase::Idle {
                return Err(EagleDisaggError::InvalidSessionTransition);
            }
            self.sessions[idx] = DisaggSession {
                session_id,
                phase: SessionPhase::Prefilling,
                prefill_node: Some(prefill_id),
                decode_node: None,
                total_pages,
                prefill_pages: 0,
                decode_pages: 0,
                in_flight_chunks: 0,
            };
        } else {
            self.sessions.push(DisaggSession {
                session_id,
                phase: SessionPhase::Prefilling,
                prefill_node: Some(prefill_id),
                decode_node: None,
                total_pages,
                prefill_pages: 0,
                decode_pages: 0,
                in_flight_chunks: 0,
            });
        }
        Ok(prefill_id)
    }

    pub fn record_prefill_page(&mut self, session_id: u64) -> Result<u32, EagleDisaggError> {
        let idx = self.find_session_idx(session_id)?;
        let s = self.sessions[idx];
        let p_id = s.prefill_node.ok_or(EagleDisaggError::InvalidSessionTransition)?;
        if s.phase != SessionPhase::Prefilling
            || !self.node_is_alive(p_id)
            || s.prefill_pages >= s.total_pages
        {
            return Err(EagleDisaggError::InvalidSessionTransition);
        }
        self.adjust_node_pages(p_id, 1)?;
        self.sessions[idx].prefill_pages += 1;
        Ok(self.sessions[idx].prefill_pages)
    }

    pub fn begin_handoff(&mut self, session_id: u64) -> Result<u16, EagleDisaggError> {
        let idx = self.find_session_idx(session_id)?;
        let s = self.sessions[idx];
        let p_id = s.prefill_node.ok_or(EagleDisaggError::InvalidSessionTransition)?;
        if s.phase != SessionPhase::Prefilling
            || !self.node_is_alive(p_id)
            || s.prefill_pages != s.total_pages
        {
            return Err(EagleDisaggError::InvalidSessionTransition);
        }
        let d_id = self
            .select_best_node(PoolRole::DecodeEdge, s.total_pages)
            .ok_or(EagleDisaggError::NodeUnavailable)?;
        self.sessions[idx].phase = SessionPhase::Handoff;
        self.sessions[idx].decode_node = Some(d_id);
        self.sessions[idx].decode_pages = 0;
        self.sessions[idx].in_flight_chunks = 0;
        Ok(d_id)
    }

    pub fn send_kv_chunk(&mut self, session_id: u64) -> Result<u32, EagleDisaggError> {
        let idx = self.find_session_idx(session_id)?;
        let s = self.sessions[idx];
        let p_id = s.prefill_node.ok_or(EagleDisaggError::InvalidSessionTransition)?;
        let d_id = s.decode_node.ok_or(EagleDisaggError::InvalidSessionTransition)?;
        if s.phase != SessionPhase::Handoff
            || !self.node_is_alive(p_id)
            || !self.node_is_alive(d_id)
            || s.decode_pages + s.in_flight_chunks >= s.total_pages
        {
            return Err(EagleDisaggError::InvalidSessionTransition);
        }
        self.sessions[idx].in_flight_chunks += 1;
        Ok(self.sessions[idx].in_flight_chunks)
    }

    pub fn ack_kv_chunk(&mut self, session_id: u64) -> Result<u32, EagleDisaggError> {
        let idx = self.find_session_idx(session_id)?;
        let s = self.sessions[idx];
        let d_id = s.decode_node.ok_or(EagleDisaggError::InvalidSessionTransition)?;
        if s.phase != SessionPhase::Handoff
            || !self.node_is_alive(d_id)
            || s.in_flight_chunks == 0
        {
            return Err(EagleDisaggError::InvalidSessionTransition);
        }
        self.adjust_node_pages(d_id, 1)?;
        self.sessions[idx].in_flight_chunks -= 1;
        self.sessions[idx].decode_pages += 1;
        self.total_pages_transferred += 1;
        Ok(self.sessions[idx].decode_pages)
    }

    pub fn commit_handoff(&mut self, session_id: u64) -> Result<(), EagleDisaggError> {
        let idx = self.find_session_idx(session_id)?;
        let s = self.sessions[idx];
        let p_id = s.prefill_node.ok_or(EagleDisaggError::InvalidSessionTransition)?;
        let d_id = s.decode_node.ok_or(EagleDisaggError::InvalidSessionTransition)?;
        if s.phase != SessionPhase::Handoff
            || !self.node_is_alive(d_id)
            || s.decode_pages != s.total_pages
            || s.in_flight_chunks != 0
        {
            return Err(EagleDisaggError::InvalidSessionTransition);
        }
        self.adjust_node_pages(p_id, -i64::from(s.prefill_pages))?;
        self.sessions[idx].phase = SessionPhase::Decoding;
        self.sessions[idx].prefill_node = None;
        self.sessions[idx].prefill_pages = 0;
        Ok(())
    }

    pub fn mark_node_failed(&mut self, node_id: u16) -> Result<(), EagleDisaggError> {
        let node = self
            .nodes
            .iter_mut()
            .find(|n| n.node_id == node_id)
            .ok_or(EagleDisaggError::NodeNotFound)?;
        node.alive = false;
        Ok(())
    }

    pub fn recover_node(&mut self, node_id: u16) -> Result<(), EagleDisaggError> {
        let node = self
            .nodes
            .iter_mut()
            .find(|n| n.node_id == node_id)
            .ok_or(EagleDisaggError::NodeNotFound)?;
        node.alive = true;
        Ok(())
    }

    pub fn reroute_failed_decode_handoff(
        &mut self,
        session_id: u64,
    ) -> Result<u16, EagleDisaggError> {
        let idx = self.find_session_idx(session_id)?;
        let s = self.sessions[idx];
        let p_id = s.prefill_node.ok_or(EagleDisaggError::InvalidSessionTransition)?;
        let old_d = s.decode_node.ok_or(EagleDisaggError::InvalidSessionTransition)?;
        if s.phase != SessionPhase::Handoff
            || !self.node_is_alive(p_id)
            || self.node_is_alive(old_d)
        {
            return Err(EagleDisaggError::InvalidSessionTransition);
        }
        let new_d = self
            .select_best_node(PoolRole::DecodeEdge, s.total_pages)
            .ok_or(EagleDisaggError::NodeUnavailable)?;
        self.adjust_node_pages(old_d, -i64::from(s.decode_pages))?;
        self.sessions[idx].decode_node = Some(new_d);
        self.sessions[idx].decode_pages = 0;
        self.sessions[idx].in_flight_chunks = 0;
        self.total_reroutes += 1;
        Ok(new_d)
    }

    pub fn finish_decode(&mut self, session_id: u64) -> Result<(), EagleDisaggError> {
        let idx = self.find_session_idx(session_id)?;
        let s = self.sessions[idx];
        let d_id = s.decode_node.ok_or(EagleDisaggError::InvalidSessionTransition)?;
        if s.phase != SessionPhase::Decoding || !self.node_is_alive(d_id) {
            return Err(EagleDisaggError::InvalidSessionTransition);
        }
        self.adjust_node_pages(d_id, -i64::from(s.decode_pages))?;
        self.sessions[idx].phase = SessionPhase::Done;
        self.sessions[idx].decode_node = None;
        self.sessions[idx].decode_pages = 0;
        Ok(())
    }

    pub fn recycle_session(&mut self, session_id: u64) -> Result<(), EagleDisaggError> {
        let idx = self.find_session_idx(session_id)?;
        if self.sessions[idx].phase != SessionPhase::Done {
            return Err(EagleDisaggError::InvalidSessionTransition);
        }
        self.sessions[idx].phase = SessionPhase::Idle;
        Ok(())
    }

    pub fn abort_failed_session(&mut self, session_id: u64) -> Result<(), EagleDisaggError> {
        let idx = self.find_session_idx(session_id)?;
        let s = self.sessions[idx];
        let abortable = match s.phase {
            SessionPhase::Prefilling => s.prefill_node.is_some_and(|p| !self.node_is_alive(p)),
            SessionPhase::Handoff => {
                s.prefill_node.is_some_and(|p| !self.node_is_alive(p))
                    && (s.decode_pages < s.total_pages
                        || s.decode_node.is_some_and(|d| !self.node_is_alive(d)))
            }
            SessionPhase::Decoding => s.decode_node.is_some_and(|d| !self.node_is_alive(d)),
            SessionPhase::Idle | SessionPhase::Done => false,
        };
        if !abortable {
            return Err(EagleDisaggError::InvalidSessionTransition);
        }
        if let Some(p_id) = s.prefill_node {
            self.adjust_node_pages(p_id, -i64::from(s.prefill_pages))?;
        }
        if let Some(d_id) = s.decode_node {
            self.adjust_node_pages(d_id, -i64::from(s.decode_pages))?;
        }
        self.sessions[idx].phase = SessionPhase::Idle;
        self.sessions[idx].prefill_node = None;
        self.sessions[idx].decode_node = None;
        self.sessions[idx].prefill_pages = 0;
        self.sessions[idx].decode_pages = 0;
        self.sessions[idx].in_flight_chunks = 0;
        Ok(())
    }

    pub fn check_all_pool_invariants(&self) -> bool {
        for s in &self.sessions {
            match s.phase {
                SessionPhase::Idle | SessionPhase::Done => {
                    if s.prefill_node.is_some()
                        || s.decode_node.is_some()
                        || s.prefill_pages != 0
                        || s.decode_pages != 0
                        || s.in_flight_chunks != 0
                    {
                        return false;
                    }
                }
                SessionPhase::Prefilling => {
                    if s.prefill_node.is_none()
                        || s.decode_node.is_some()
                        || s.decode_pages != 0
                        || s.in_flight_chunks != 0
                        || s.prefill_pages > s.total_pages
                    {
                        return false;
                    }
                }
                SessionPhase::Handoff => {
                    if s.prefill_node.is_none()
                        || s.decode_node.is_none()
                        || s.prefill_pages != s.total_pages
                        || s.decode_pages > s.total_pages
                        || s.decode_pages + s.in_flight_chunks > s.total_pages
                    {
                        return false;
                    }
                }
                SessionPhase::Decoding => {
                    if s.prefill_node.is_some()
                        || s.decode_node.is_none()
                        || s.prefill_pages != 0
                        || s.decode_pages != s.total_pages
                        || s.in_flight_chunks != 0
                    {
                        return false;
                    }
                }
            }
        }
        for n in &self.nodes {
            if n.used_pages > n.max_pages {
                return false;
            }
        }
        true
    }

    pub fn session_state(&self, session_id: u64) -> Option<DisaggSession> {
        self.sessions
            .iter()
            .copied()
            .find(|s| s.session_id == session_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_handoff_zero_page_loss_and_decode_failover() -> Result<(), EagleDisaggError> {
        let mut router = DisaggregatedMeshRouter::new();
        router.register_node(PoolNode {
            node_id: 1,
            role: PoolRole::PrefillFiber,
            alive: true,
            used_pages: 0,
            max_pages: 16,
            bw_mbps: 1_000,
            rtt_ms: 4,
        });
        router.register_node(PoolNode {
            node_id: 10,
            role: PoolRole::DecodeEdge,
            alive: true,
            used_pages: 0,
            max_pages: 8,
            bw_mbps: 50,
            rtt_ms: 25,
        });
        router.register_node(PoolNode {
            node_id: 11,
            role: PoolRole::DecodeEdge,
            alive: true,
            used_pages: 0,
            max_pages: 8,
            bw_mbps: 50,
            rtt_ms: 28,
        });

        let p_id = router.start_prefill(100, 2)?;
        assert_eq!(p_id, 1);
        router.record_prefill_page(100)?;
        router.record_prefill_page(100)?;
        assert!(router.check_all_pool_invariants());

        let d_id = router.begin_handoff(100)?;
        assert_eq!(d_id, 10);
        router.send_kv_chunk(100)?;
        router.ack_kv_chunk(100)?;
        assert!(router.check_all_pool_invariants());

        router.mark_node_failed(10)?;
        let backup_d = router.reroute_failed_decode_handoff(100)?;
        assert_eq!(backup_d, 11);
        assert_eq!(router.total_reroutes, 1);
        assert!(router.check_all_pool_invariants());

        router.send_kv_chunk(100)?;
        router.ack_kv_chunk(100)?;
        router.send_kv_chunk(100)?;
        router.ack_kv_chunk(100)?;
        router.commit_handoff(100)?;
        assert!(router.check_all_pool_invariants());

        let s = router
            .session_state(100)
            .ok_or(EagleDisaggError::SessionNotFound)?;
        assert_eq!(s.phase, SessionPhase::Decoding);
        assert_eq!(s.decode_pages, 2);
        assert_eq!(s.prefill_pages, 0);

        router.finish_decode(100)?;
        router.recycle_session(100)?;
        assert!(router.check_all_pool_invariants());
        Ok(())
    }

    #[test]
    fn verify_double_node_failure_handoff_abort_unblocks_session() -> Result<(), EagleDisaggError> {
        let mut router = DisaggregatedMeshRouter::new();
        router.register_node(PoolNode {
            node_id: 1,
            role: PoolRole::PrefillFiber,
            alive: true,
            used_pages: 0,
            max_pages: 4,
            bw_mbps: 1_000,
            rtt_ms: 4,
        });
        router.register_node(PoolNode {
            node_id: 10,
            role: PoolRole::DecodeEdge,
            alive: true,
            used_pages: 0,
            max_pages: 4,
            bw_mbps: 50,
            rtt_ms: 20,
        });
        router.start_prefill(7, 1)?;
        router.record_prefill_page(7)?;
        router.begin_handoff(7)?;
        router.send_kv_chunk(7)?;
        router.ack_kv_chunk(7)?;
        router.mark_node_failed(1)?;
        assert_eq!(
            router.abort_failed_session(7),
            Err(EagleDisaggError::InvalidSessionTransition)
        );
        router.mark_node_failed(10)?;
        router.abort_failed_session(7)?;
        assert!(router.check_all_pool_invariants());
        Ok(())
    }

    #[test]
    fn select_best_node_rejects_u32_overflow_capacity() {
        let mut router = DisaggregatedMeshRouter::new();
        router.register_node(PoolNode {
            node_id: 1,
            role: PoolRole::PrefillFiber,
            alive: true,
            used_pages: 10,
            max_pages: u32::MAX,
            bw_mbps: 1_000,
            rtt_ms: 4,
        });
        assert_eq!(
            router.start_prefill(99, u32::MAX),
            Err(EagleDisaggError::NodeUnavailable)
        );
    }

    #[test]
    fn adv_router_rejects_invalid_transitions_and_preserves_invariants() -> Result<(), EagleDisaggError> {
        let mut router = DisaggregatedMeshRouter::new();
        router.register_node(PoolNode {
            node_id: 1,
            role: PoolRole::PrefillFiber,
            alive: true,
            used_pages: 0,
            max_pages: 4,
            bw_mbps: 1_000,
            rtt_ms: 4,
        });
        assert_eq!(
            router.start_prefill(1, 0),
            Err(EagleDisaggError::InvalidSessionTransition)
        );
        assert_eq!(
            router.begin_handoff(999),
            Err(EagleDisaggError::SessionNotFound)
        );
        let _ = router.start_prefill(1, 2)?;
        assert_eq!(
            router.begin_handoff(1),
            Err(EagleDisaggError::InvalidSessionTransition)
        );
        assert_eq!(router.record_prefill_page(1)?, 1);
        assert_eq!(
            router.start_prefill(1, 2),
            Err(EagleDisaggError::InvalidSessionTransition)
        );
        assert_eq!(
            router.abort_failed_session(1),
            Err(EagleDisaggError::InvalidSessionTransition)
        );
        router.mark_node_failed(1)?;
        router.abort_failed_session(1)?;
        assert!(router.check_all_pool_invariants());
        Ok(())
    }
}