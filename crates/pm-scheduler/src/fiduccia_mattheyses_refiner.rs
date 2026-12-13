pub const FM_MAX_VERTICES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FmRefinerError {
    EmptyGraph,
    TooManyVertices(usize),
    InvalidEdgeEndpoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FmEdge {
    pub u: u16,
    pub v: u16,
    pub weight: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FmPartitionResult {
    pub side: [u8; FM_MAX_VERTICES],
    pub vertex_count: usize,
    pub initial_cut: u64,
    pub refined_cut: u64,
    pub weight_side_0: u64,
    pub weight_side_1: u64,
}

#[must_use]
fn compute_cut_weight(side: &[u8; FM_MAX_VERTICES], edges: &[FmEdge]) -> u64 {
    let mut cut = 0u64;
    let mut i = 0;
    while i < edges.len() {
        if side[edges[i].u as usize] != side[edges[i].v as usize] {
            cut = cut.saturating_add(edges[i].weight as u64);
        }
        i += 1;
    }
    cut
}

#[must_use]
fn vertex_move_gain(v: usize, side: &[u8; FM_MAX_VERTICES], edges: &[FmEdge]) -> i64 {
    let mut ext = 0i64;
    let mut int = 0i64;
    let sv = side[v];
    let mut i = 0;
    while i < edges.len() {
        let e = edges[i];
        let other = if (e.u as usize) == v {
            Some(e.v as usize)
        } else if (e.v as usize) == v {
            Some(e.u as usize)
        } else {
            None
        };
        if let Some(o) = other
            && o != v {
                if side[o] == sv {
                    int += e.weight as i64;
                } else {
                    ext += e.weight as i64;
                }
            }
        i += 1;
    }
    ext - int
}

#[must_use]
pub fn refine_bipartition_fm(
    vertex_weights: &[u32],
    edges: &[FmEdge],
    initial_side: &[u8],
    max_imbalance_bps: u32,
    max_passes: usize,
) -> Result<FmPartitionResult, FmRefinerError> {
    let n = vertex_weights.len();
    if n == 0 || initial_side.len() != n {
        return Err(FmRefinerError::EmptyGraph);
    }
    if n > FM_MAX_VERTICES {
        return Err(FmRefinerError::TooManyVertices(n));
    }
    let mut e_i = 0;
    while e_i < edges.len() {
        if (edges[e_i].u as usize) >= n || (edges[e_i].v as usize) >= n {
            return Err(FmRefinerError::InvalidEdgeEndpoint);
        }
        e_i += 1;
    }

    let mut side = [0u8; FM_MAX_VERTICES];
    let mut total_weight = 0u64;
    let mut i = 0;
    while i < n {
        side[i] = initial_side[i] & 1;
        total_weight += vertex_weights[i] as u64;
        i += 1;
    }

    let max_side_weight =
        (total_weight.saturating_mul((5_000 + max_imbalance_bps.min(4_500)) as u64)) / 10_000;
    let initial_cut = compute_cut_weight(&side, edges);
    let mut best_side = side;
    let mut best_cut = initial_cut;

    let mut pass = 0;
    while pass < max_passes {
        let mut work_side = best_side;
        let mut locked = [false; FM_MAX_VERTICES];
        let mut w0 = 0u64;
        let mut w1 = 0u64;
        let mut k = 0;
        while k < n {
            if work_side[k] == 0 {
                w0 += vertex_weights[k] as u64;
            } else {
                w1 += vertex_weights[k] as u64;
            }
            k += 1;
        }

        let mut pass_improved = false;
        let mut step = 0;
        while step < n {
            let mut best_v: Option<usize> = None;
            let mut best_gain = i64::MIN;

            let mut v = 0;
            while v < n {
                if !locked[v] {
                    let vw = vertex_weights[v] as u64;
                    let legal = if work_side[v] == 0 {
                        w1.saturating_add(vw) <= max_side_weight
                    } else {
                        w0.saturating_add(vw) <= max_side_weight
                    };
                    if legal {
                        let g = vertex_move_gain(v, &work_side, edges);
                        if g > best_gain {
                            best_gain = g;
                            best_v = Some(v);
                        }
                    }
                }
                v += 1;
            }

            let Some(chosen) = best_v else {
                break;
            };
            locked[chosen] = true;
            let vw = vertex_weights[chosen] as u64;
            if work_side[chosen] == 0 {
                work_side[chosen] = 1;
                w0 = w0.saturating_sub(vw);
                w1 = w1.saturating_add(vw);
            } else {
                work_side[chosen] = 0;
                w1 = w1.saturating_sub(vw);
                w0 = w0.saturating_add(vw);
            }

            let cur_cut = compute_cut_weight(&work_side, edges);
            if cur_cut < best_cut {
                best_cut = cur_cut;
                best_side = work_side;
                pass_improved = true;
            }
            step += 1;
        }

        if !pass_improved {
            break;
        }
        pass += 1;
    }

    let mut final_w0 = 0u64;
    let mut final_w1 = 0u64;
    let mut m = 0;
    while m < n {
        if best_side[m] == 0 {
            final_w0 += vertex_weights[m] as u64;
        } else {
            final_w1 += vertex_weights[m] as u64;
        }
        m += 1;
    }

    Ok(FmPartitionResult {
        side: best_side,
        vertex_count: n,
        initial_cut,
        refined_cut: best_cut,
        weight_side_0: final_w0,
        weight_side_1: final_w1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fm_refiner_reduces_suboptimal_cut_while_respecting_balance() {
        let weights = [10u32, 10, 10, 10];
        let edges = [
            FmEdge { u: 0, v: 1, weight: 50 },
            FmEdge { u: 2, v: 3, weight: 50 },
            FmEdge { u: 1, v: 2, weight: 2 },
        ];
        let bad_init = [0u8, 1, 0, 1];
        let Ok(res) = refine_bipartition_fm(&weights, &edges, &bad_init, 2_500, 4) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(res.initial_cut, 102);
        assert_eq!(res.refined_cut, 2);
        assert_eq!(res.side[0], res.side[1]);
        assert_eq!(res.side[2], res.side[3]);
    }
}