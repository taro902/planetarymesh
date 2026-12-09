use alloc::vec;
use alloc::vec::Vec;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ForestNodeSpec {
    pub node_id: u32,
    pub upload_kbps: u32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DirectedTreeEdge {
    pub parent: u32,
    pub child: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StripeSpanningTree {
    pub stripe_id: usize,
    pub root_node: u32,
    pub interior_nodes: Vec<u32>,
    pub edges: Vec<DirectedTreeEdge>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisjointSpanningForest {
    pub num_stripes: usize,
    pub trees: Vec<StripeSpanningTree>,
}

pub fn build_interior_disjoint_forest(
    nodes: &[ForestNodeSpec],
    num_stripes: usize,
) -> Option<DisjointSpanningForest> {
    if num_stripes == 0 || nodes.len() < num_stripes {
        return None;
    }
    let mut sorted = nodes.to_vec();
    sorted.sort_by(|a, b| b.upload_kbps.cmp(&a.upload_kbps).then(a.node_id.cmp(&b.node_id)));

    let mut groups: Vec<Vec<u32>> = vec![Vec::new(); num_stripes];
    for (idx, spec) in sorted.iter().enumerate() {
        let band = idx / num_stripes;
        let slot = idx % num_stripes;
        let g_idx = if (band & 1) == 0 {
            slot
        } else {
            num_stripes - 1 - slot
        };
        groups[g_idx].push(spec.node_id);
    }

    let mut trees = Vec::with_capacity(num_stripes);
    for s in 0..num_stripes {
        let g = &groups[s];
        let root = g[0];
        let mut edges = Vec::with_capacity(nodes.len() - 1);
        for i in 1..g.len() {
            let parent = g[(i - 1) / 2];
            edges.push(DirectedTreeEdge {
                parent,
                child: g[i],
            });
        }
        let mut leaf_cursor = 0usize;
        for other_s in 0..num_stripes {
            if other_s == s {
                continue;
            }
            for &leaf_id in groups[other_s].iter() {
                let parent = g[leaf_cursor % g.len()];
                edges.push(DirectedTreeEdge {
                    parent,
                    child: leaf_id,
                });
                leaf_cursor += 1;
            }
        }
        trees.push(StripeSpanningTree {
            stripe_id: s,
            root_node: root,
            interior_nodes: g.clone(),
            edges,
        });
    }

    Some(DisjointSpanningForest { num_stripes, trees })
}

pub fn verify_interior_disjointness(forest: &DisjointSpanningForest, total_nodes: usize) -> bool {
    if forest.trees.len() != forest.num_stripes || total_nodes < forest.num_stripes {
        return false;
    }
    let mut seen_interiors: Vec<u32> = Vec::new();
    for tree in forest.trees.iter() {
        if tree.edges.len() != total_nodes - 1 {
            return false;
        }
        let mut tree_parents: Vec<u32> = Vec::new();
        for edge in tree.edges.iter() {
            if !tree.interior_nodes.contains(&edge.parent) {
                return false;
            }
            if !tree_parents.contains(&edge.parent) {
                tree_parents.push(edge.parent);
            }
        }
        for &p in tree_parents.iter() {
            if seen_interiors.contains(&p) {
                return false;
            }
            seen_interiors.push(p);
        }
    }
    true
}

pub fn stripes_impacted_by_single_failure(forest: &DisjointSpanningForest, failed_node: u32) -> usize {
    let mut count = 0usize;
    for tree in forest.trees.iter() {
        if tree.edges.iter().any(|e| e.parent == failed_node) {
            count += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitstream_forest_guarantees_pairwise_disjoint_interiors_and_1_over_k_fault_blast() {
        let mut nodes = Vec::new();
        for i in 0u32..32 {
            nodes.push(ForestNodeSpec {
                node_id: i,
                upload_kbps: 2_000 + (i % 7) * 1_500,
            });
        }
        let Some(forest) = build_interior_disjoint_forest(&nodes, 4) else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert!(verify_interior_disjointness(&forest, 32));
        for n in 0u32..32 {
            assert!(stripes_impacted_by_single_failure(&forest, n) <= 1);
        }
    }
}