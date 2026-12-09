use crate::skademlia_256bit_dht::{DhtPeer, NodeId256};

pub const DISJOINT_PATH_COUNT: usize = 4;
pub const LOOKUP_MAX_NODES_PER_PATH: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DisjointLookupError {
    InvalidPathIndex(usize),
    PathCapacityReached(usize),
    DuplicatePeerAcrossPaths,
    DuplicateAsnAcrossPaths { asn: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LookupPathCandidate {
    pub path_index: usize,
    pub peer: DhtPeer,
    pub queried: bool,
}

pub struct DisjointPathLookup {
    target: NodeId256,
    path_nodes: [[DhtPeer; LOOKUP_MAX_NODES_PER_PATH]; DISJOINT_PATH_COUNT],
    path_queried: [[bool; LOOKUP_MAX_NODES_PER_PATH]; DISJOINT_PATH_COUNT],
    path_lens: [usize; DISJOINT_PATH_COUNT],
}

impl DisjointPathLookup {
    #[must_use]
    pub const fn new(target: NodeId256) -> Self {
        let empty = DhtPeer {
            node_id: NodeId256::ZERO,
            asn: 0,
            ipv4_prefix_24: 0,
            rtt_us: 0,
            last_seen_secs: 0,
            reputation_q8: 0,
        };
        Self {
            target,
            path_nodes: [[empty; LOOKUP_MAX_NODES_PER_PATH]; DISJOINT_PATH_COUNT],
            path_queried: [[false; LOOKUP_MAX_NODES_PER_PATH]; DISJOINT_PATH_COUNT],
            path_lens: [0; DISJOINT_PATH_COUNT],
        }
    }

    #[must_use]
    pub const fn target(&self) -> NodeId256 {
        self.target
    }

    #[must_use]
    pub fn contains_peer(&self, node_id: NodeId256) -> bool {
        let mut p = 0;
        while p < DISJOINT_PATH_COUNT {
            let mut i = 0;
            while i < self.path_lens[p] {
                if self.path_nodes[p][i].node_id == node_id {
                    return true;
                }
                i += 1;
            }
            p += 1;
        }
        false
    }

    #[must_use]
    pub fn asn_used_in_other_path(&self, target_path: usize, asn: u32) -> bool {
        if asn == 0 {
            return false;
        }
        let mut p = 0;
        while p < DISJOINT_PATH_COUNT {
            if p != target_path {
                let mut i = 0;
                while i < self.path_lens[p] {
                    if self.path_nodes[p][i].asn == asn {
                        return true;
                    }
                    i += 1;
                }
            }
            p += 1;
        }
        false
    }

    #[must_use]
    pub fn add_candidate(
        &mut self,
        path_index: usize,
        peer: DhtPeer,
    ) -> Result<(), DisjointLookupError> {
        if path_index >= DISJOINT_PATH_COUNT {
            return Err(DisjointLookupError::InvalidPathIndex(path_index));
        }
        if self.contains_peer(peer.node_id) {
            return Err(DisjointLookupError::DuplicatePeerAcrossPaths);
        }
        if self.asn_used_in_other_path(path_index, peer.asn) {
            return Err(DisjointLookupError::DuplicateAsnAcrossPaths { asn: peer.asn });
        }
        let len = self.path_lens[path_index];
        if len >= LOOKUP_MAX_NODES_PER_PATH {
            return Err(DisjointLookupError::PathCapacityReached(path_index));
        }
        self.path_nodes[path_index][len] = peer;
        self.path_queried[path_index][len] = false;
        self.path_lens[path_index] = len + 1;
        Ok(())
    }

    pub fn seed_round_robin(&mut self, seeds: &[DhtPeer]) -> usize {
        let mut inserted = 0usize;
        let mut s = 0;
        while s < seeds.len() {
            let preferred = s % DISJOINT_PATH_COUNT;
            let mut attempt = 0;
            while attempt < DISJOINT_PATH_COUNT {
                let p = (preferred + attempt) % DISJOINT_PATH_COUNT;
                if self.add_candidate(p, seeds[s]).is_ok() {
                    inserted += 1;
                    break;
                }
                attempt += 1;
            }
            s += 1;
        }
        inserted
    }

    #[must_use]
    pub fn next_unqueried_for_path(&mut self, path_index: usize) -> Option<LookupPathCandidate> {
        if path_index >= DISJOINT_PATH_COUNT {
            return None;
        }
        let len = self.path_lens[path_index];
        let mut best_idx: Option<usize> = None;
        let mut i = 0;
        while i < len {
            if !self.path_queried[path_index][i] {
                match best_idx {
                    Some(bi)
                        if self.target.xor_distance(self.path_nodes[path_index][i].node_id)
                            >= self.target.xor_distance(self.path_nodes[path_index][bi].node_id) =>
                    {}
                    _ => best_idx = Some(i),
                }
            }
            i += 1;
        }
        let idx = best_idx?;
        self.path_queried[path_index][idx] = true;
        Some(LookupPathCandidate {
            path_index,
            peer: self.path_nodes[path_index][idx],
            queried: true,
        })
    }

    #[must_use]
    pub const fn path_len(&self, path_index: usize) -> usize {
        if path_index >= DISJOINT_PATH_COUNT {
            return 0;
        }
        self.path_lens[path_index]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disjoint_lookup_enforces_vertex_and_asn_disjointness() {
        let target = NodeId256([0xAAu8; 32]);
        let mut lookup = DisjointPathLookup::new(target);
        let mk = |b: u8, asn: u32| DhtPeer {
            node_id: NodeId256([b; 32]),
            asn,
            ipv4_prefix_24: asn,
            rtt_us: 15_000,
            last_seen_secs: 10,
            reputation_q8: 200,
        };

        assert_eq!(lookup.add_candidate(0, mk(1, 1001)), Ok(()));
        assert_eq!(
            lookup.add_candidate(1, mk(1, 1002)),
            Err(DisjointLookupError::DuplicatePeerAcrossPaths)
        );
        assert_eq!(
            lookup.add_candidate(1, mk(2, 1001)),
            Err(DisjointLookupError::DuplicateAsnAcrossPaths { asn: 1001 })
        );
        assert_eq!(lookup.add_candidate(1, mk(2, 1002)), Ok(()));
        assert!(lookup.next_unqueried_for_path(0).is_some());
        assert!(lookup.next_unqueried_for_path(0).is_none());
    }
}