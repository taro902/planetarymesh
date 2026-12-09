use crate::skademlia_256bit_dht::NodeId256;

pub const TREE_MAX_NODES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CollectiveTreeError {
    EmptyParticipants,
    TooManyParticipants { actual: usize, max: usize },
    ZeroUploadCapacity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectiveNodeSpec {
    pub node_id: NodeId256,
    pub upload_kbps: u32,
    pub download_kbps: u32,
    pub is_mobile_tbdr: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectiveTreeEdge {
    pub parent_index: usize,
    pub child_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectiveTreePlan {
    pub root_index: usize,
    pub edges: [CollectiveTreeEdge; TREE_MAX_NODES],
    pub edge_count: usize,
    pub max_depth: u32,
}

#[must_use]
pub fn build_asymmetric_collective_tree(
    nodes: &[CollectiveNodeSpec],
) -> Result<CollectiveTreePlan, CollectiveTreeError> {
    if nodes.is_empty() {
        return Err(CollectiveTreeError::EmptyParticipants);
    }
    if nodes.len() > TREE_MAX_NODES {
        return Err(CollectiveTreeError::TooManyParticipants {
            actual: nodes.len(),
            max: TREE_MAX_NODES,
        });
    }

    let n = nodes.len();
    let mut order = [0usize; TREE_MAX_NODES];
    let mut i = 0;
    while i < n {
        order[i] = i;
        i += 1;
    }

    let mut a = 0;
    while a < n {
        let mut best = a;
        let mut b = a + 1;
        while b < n {
            let nb = nodes[order[b]];
            let nbest = nodes[order[best]];
            let b_score = if nb.is_mobile_tbdr {
                nb.upload_kbps / 4
            } else {
                nb.upload_kbps
            };
            let best_score = if nbest.is_mobile_tbdr {
                nbest.upload_kbps / 4
            } else {
                nbest.upload_kbps
            };
            if b_score > best_score {
                best = b;
            }
            b += 1;
        }
        order.swap(a, best);
        a += 1;
    }

    if nodes[order[0]].upload_kbps == 0 && n > 1 {
        return Err(CollectiveTreeError::ZeroUploadCapacity);
    }

    let mut fanout_cap = [0usize; TREE_MAX_NODES];
    let mut k = 0;
    while k < n {
        let spec = nodes[order[k]];
        fanout_cap[k] = if spec.is_mobile_tbdr || spec.upload_kbps < 5_000 {
            1
        } else if spec.upload_kbps >= 100_000 {
            8
        } else if spec.upload_kbps >= 25_000 {
            4
        } else {
            2
        };
        k += 1;
    }

    let mut children_used = [0usize; TREE_MAX_NODES];
    let mut depths = [0u32; TREE_MAX_NODES];
    let mut edges = [CollectiveTreeEdge {
        parent_index: 0,
        child_index: 0,
    }; TREE_MAX_NODES];
    let mut edge_count = 0usize;
    let mut max_depth = 0u32;

    let mut child_pos = 1usize;
    let mut parent_pos = 0usize;
    while child_pos < n {
        while parent_pos < child_pos && children_used[parent_pos] >= fanout_cap[parent_pos] {
            parent_pos += 1;
        }
        let chosen_parent = if parent_pos < child_pos {
            parent_pos
        } else {
            0
        };
        children_used[chosen_parent] += 1;
        depths[child_pos] = depths[chosen_parent] + 1;
        if depths[child_pos] > max_depth {
            max_depth = depths[child_pos];
        }
        edges[edge_count] = CollectiveTreeEdge {
            parent_index: order[chosen_parent],
            child_index: order[child_pos],
        };
        edge_count += 1;
        child_pos += 1;
    }

    Ok(CollectiveTreePlan {
        root_index: order[0],
        edges,
        edge_count,
        max_depth,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collective_tree_places_high_upload_fiber_at_root_and_mobile_as_leaves() {
        let nodes = [
            CollectiveNodeSpec {
                node_id: NodeId256([1u8; 32]),
                upload_kbps: 2_000,
                download_kbps: 50_000,
                is_mobile_tbdr: true,
            },
            CollectiveNodeSpec {
                node_id: NodeId256([2u8; 32]),
                upload_kbps: 500_000,
                download_kbps: 1_000_000,
                is_mobile_tbdr: false,
            },
            CollectiveNodeSpec {
                node_id: NodeId256([3u8; 32]),
                upload_kbps: 40_000,
                download_kbps: 300_000,
                is_mobile_tbdr: false,
            },
        ];
        let Ok(plan) = build_asymmetric_collective_tree(&nodes) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(plan.root_index, 1);
        assert_eq!(plan.edge_count, 2);
        assert_eq!(plan.max_depth, 1);
    }
}