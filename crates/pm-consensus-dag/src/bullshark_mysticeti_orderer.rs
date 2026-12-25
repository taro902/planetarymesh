use crate::dag_vertex_store::{DagVertexStore, quorum_threshold};
use alloc::collections::BTreeSet;
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommittedWave {
    pub wave: u64,
    pub anchor_round: u64,
    pub anchor_leader: u16,
    pub anchor_digest: [u8; 32],
    pub ordered_digests: Vec<[u8; 32]>,
}

#[derive(Clone, Debug)]
pub struct DagBftOrderer {
    pub last_committed_wave: Option<u64>,
    pub committed_digests: BTreeSet<[u8; 32]>,
    pub committed_log: Vec<[u8; 32]>,
}

impl DagBftOrderer {
    pub fn new() -> Self {
        Self {
            last_committed_wave: None,
            committed_digests: BTreeSet::new(),
            committed_log: Vec::new(),
        }
    }

    pub const fn wave_anchor_round(wave: u64) -> u64 {
        wave.saturating_mul(2)
    }

    pub const fn wave_leader(wave: u64, committee_size: usize) -> u16 {
        if committee_size == 0 {
            return 0;
        }
        (wave % (committee_size as u64)) as u16
    }

    pub fn support_votes_for_anchor(
        store: &DagVertexStore,
        anchor_round: u64,
        anchor_digest: &[u8; 32],
    ) -> usize {
        let Some(vote_round) = anchor_round.checked_add(1) else {
            return 0;
        };
        let mut votes = 0usize;
        for dig in store.vertices_in_round(vote_round) {
            if let Some(v) = store.get(dig)
                && v.parents.binary_search(anchor_digest).is_ok()
            {
                votes += 1;
            }
        }
        votes
    }

    pub fn try_commit_up_to_wave(
        &mut self,
        store: &DagVertexStore,
        max_wave: u64,
    ) -> Vec<CommittedWave> {
        let mut newly_committed = Vec::new();
        if store.committee_size == 0 || store.committee_size > usize::from(u16::MAX) {
            return newly_committed;
        }
        let quorum = quorum_threshold(store.committee_size);
        let start_wave = match self.last_committed_wave {
            None => 0,
            Some(w) => {
                let Some(next) = w.checked_add(1) else {
                    return newly_committed;
                };
                next
            }
        };
        let mut w = start_wave;
        while w <= max_wave {
            let Some(anchor_round) = w.checked_mul(2) else {
                break;
            };
            let leader = Self::wave_leader(w, store.committee_size);
            let Some(anchor) = store.get_by_round_author(anchor_round, leader) else {
                break;
            };
            let votes = Self::support_votes_for_anchor(store, anchor_round, &anchor.digest);
            if votes < quorum {
                break;
            }
            let anchor_digest = anchor.digest;
            let ordered = self.collect_causal_history_sorted(store, anchor_digest);
            for &d in ordered.iter() {
                self.committed_digests.insert(d);
                self.committed_log.push(d);
            }
            self.last_committed_wave = Some(w);
            newly_committed.push(CommittedWave {
                wave: w,
                anchor_round,
                anchor_leader: leader,
                anchor_digest,
                ordered_digests: ordered,
            });
            let Some(next_w) = w.checked_add(1) else {
                break;
            };
            w = next_w;
        }
        newly_committed
    }

    fn collect_causal_history_sorted(
        &self,
        store: &DagVertexStore,
        root_digest: [u8; 32],
    ) -> Vec<[u8; 32]> {
        let mut stack = alloc::vec![root_digest];
        let mut visited: BTreeSet<[u8; 32]> = BTreeSet::new();
        let mut collected: Vec<(u64, u16, [u8; 32])> = Vec::new();

        while let Some(cur) = stack.pop() {
            if self.committed_digests.contains(&cur) || visited.contains(&cur) {
                continue;
            }
            visited.insert(cur);
            if let Some(v) = store.get(&cur) {
                collected.push((v.round, v.author_idx, v.digest));
                for &p in v.parents.iter() {
                    if !self.committed_digests.contains(&p) && !visited.contains(&p) {
                        stack.push(p);
                    }
                }
            }
        }
        collected.sort();
        collected.into_iter().map(|(_, _, d)| d).collect()
    }
}

impl Default for DagBftOrderer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dag_vertex_store::{DagVertex, InsertVertexResult};

    #[test]
    fn bullshark_orderer_commits_deterministic_total_order_across_nodes() {
        let Some(mut store_a) = DagVertexStore::new(7, 4) else {
            assert!(core::hint::black_box(false));
            return;
        };
        let Some(mut store_b) = DagVertexStore::new(7, 4) else {
            assert!(core::hint::black_box(false));
            return;
        };
        let bm = [0b0000_0111, 0, 0, 0, 0, 0, 0, 0];
        let mut r0_digs = Vec::new();
        for author in 0u16..4 {
            let v = DagVertex::new(7, 0, author, Vec::new(), alloc::vec![[author as u8; 32]], [0u8; 64], bm);
            r0_digs.push(v.digest);
            assert!(matches!(store_a.insert(v.clone()), InsertVertexResult::Inserted(_)));
            assert!(matches!(store_b.insert(v), InsertVertexResult::Inserted(_)));
        }
        for author in (0u16..4).rev() {
            let v = DagVertex::new(7, 1, author, r0_digs.clone(), Vec::new(), [0u8; 64], bm);
            assert!(matches!(store_a.insert(v.clone()), InsertVertexResult::Inserted(_)));
            assert!(matches!(store_b.insert(v), InsertVertexResult::Inserted(_)));
        }

        let mut ord_a = DagBftOrderer::new();
        let mut ord_b = DagBftOrderer::new();
        let c_a = ord_a.try_commit_up_to_wave(&store_a, 1);
        let c_b = ord_b.try_commit_up_to_wave(&store_b, 1);
        assert_eq!(c_a.len(), 1);
        assert_eq!(c_a, c_b);
        assert_eq!(ord_a.committed_log, ord_b.committed_log);
    }
}