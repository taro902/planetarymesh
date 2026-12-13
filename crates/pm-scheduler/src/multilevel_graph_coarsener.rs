pub const COARSEN_MAX_NODES: usize = 64;
pub const COARSEN_MAX_EDGES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CoarsenError {
    EmptyGraph,
    TooManyNodes(usize),
    TooManyEdges(usize),
    InvalidEdgeEndpoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphEdge {
    pub u: u16,
    pub v: u16,
    pub weight: u32,
}

impl GraphEdge {
    const EMPTY: Self = Self {
        u: 0,
        v: 0,
        weight: 0,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoarseGraph {
    pub coarse_node_count: usize,
    pub coarse_node_weights: [u32; COARSEN_MAX_NODES],
    pub fine_to_coarse: [u16; COARSEN_MAX_NODES],
    pub coarse_edges: [GraphEdge; COARSEN_MAX_EDGES],
    pub coarse_edge_count: usize,
}

#[must_use]
pub fn coarsen_heavy_edge_matching(
    node_weights: &[u32],
    edges: &[GraphEdge],
) -> Result<CoarseGraph, CoarsenError> {
    let n = node_weights.len();
    if n == 0 {
        return Err(CoarsenError::EmptyGraph);
    }
    if n > COARSEN_MAX_NODES {
        return Err(CoarsenError::TooManyNodes(n));
    }
    if edges.len() > COARSEN_MAX_EDGES {
        return Err(CoarsenError::TooManyEdges(edges.len()));
    }

    let mut e_idx = 0;
    while e_idx < edges.len() {
        if (edges[e_idx].u as usize) >= n || (edges[e_idx].v as usize) >= n {
            return Err(CoarsenError::InvalidEdgeEndpoint);
        }
        e_idx += 1;
    }

    let mut matched = [false; COARSEN_MAX_NODES];
    let mut fine_to_coarse = [0u16; COARSEN_MAX_NODES];
    let mut coarse_weights = [0u32; COARSEN_MAX_NODES];
    let mut coarse_count = 0usize;

    let mut u = 0;
    while u < n {
        if !matched[u] {
            let mut best_v: Option<usize> = None;
            let mut best_w = 0u32;
            let mut k = 0;
            while k < edges.len() {
                let e = edges[k];
                let other = if (e.u as usize) == u {
                    Some(e.v as usize)
                } else if (e.v as usize) == u {
                    Some(e.u as usize)
                } else {
                    None
                };
                if let Some(v) = other
                    && v != u && !matched[v] && e.weight > best_w {
                        best_w = e.weight;
                        best_v = Some(v);
                    }
                k += 1;
            }

            let cid = coarse_count as u16;
            matched[u] = true;
            fine_to_coarse[u] = cid;
            coarse_weights[coarse_count] = node_weights[u];

            if let Some(v) = best_v {
                matched[v] = true;
                fine_to_coarse[v] = cid;
                coarse_weights[coarse_count] =
                    coarse_weights[coarse_count].saturating_add(node_weights[v]);
            }
            coarse_count += 1;
        }
        u += 1;
    }

    let mut coarse_edges = [GraphEdge::EMPTY; COARSEN_MAX_EDGES];
    let mut coarse_edge_count = 0usize;

    let mut i = 0;
    while i < edges.len() {
        let cu = fine_to_coarse[edges[i].u as usize];
        let cv = fine_to_coarse[edges[i].v as usize];
        if cu != cv {
            let (a, b) = if cu < cv { (cu, cv) } else { (cv, cu) };
            let mut merged = false;
            let mut j = 0;
            while j < coarse_edge_count {
                if coarse_edges[j].u == a && coarse_edges[j].v == b {
                    coarse_edges[j].weight =
                        coarse_edges[j].weight.saturating_add(edges[i].weight);
                    merged = true;
                    break;
                }
                j += 1;
            }
            if !merged && coarse_edge_count < COARSEN_MAX_EDGES {
                coarse_edges[coarse_edge_count] = GraphEdge {
                    u: a,
                    v: b,
                    weight: edges[i].weight,
                };
                coarse_edge_count += 1;
            }
        }
        i += 1;
    }

    Ok(CoarseGraph {
        coarse_node_count: coarse_count,
        coarse_node_weights: coarse_weights,
        fine_to_coarse,
        coarse_edges,
        coarse_edge_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavy_edge_coarsening_conserves_vertex_weights_and_collapses_heavy_pair() {
        let weights = [10u32, 20, 15, 25];
        let edges = [
            GraphEdge { u: 0, v: 1, weight: 100 },
            GraphEdge { u: 1, v: 2, weight: 5 },
            GraphEdge { u: 2, v: 3, weight: 80 },
        ];
        let Ok(cg) = coarsen_heavy_edge_matching(&weights, &edges) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(cg.coarse_node_count, 2);
        assert_eq!(cg.coarse_node_weights[0] + cg.coarse_node_weights[1], 70);
        assert_eq!(cg.coarse_edge_count, 1);
        assert_eq!(cg.coarse_edges[0].weight, 5);
    }
}