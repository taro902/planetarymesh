use crate::skademlia_256bit_dht::NodeId256;
use crate::vivaldi_r4_height_coords::{VivaldiCoord, vivaldi_distance_ms};

pub const KLEINBERG_SHORT_DEGREE: usize = 8;
pub const KLEINBERG_LONG_DEGREE: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshCandidate {
    pub node_id: NodeId256,
    pub coord: VivaldiCoord,
    pub asn: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KleinbergMeshView {
    pub short_links: [NodeId256; KLEINBERG_SHORT_DEGREE],
    pub short_count: usize,
    pub long_links: [NodeId256; KLEINBERG_LONG_DEGREE],
    pub long_count: usize,
}

#[must_use]
const fn splitmix64_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[must_use]
pub fn select_small_world_neighbors(
    local_coord: VivaldiCoord,
    candidates: &[MeshCandidate],
    rng_seed: u64,
) -> KleinbergMeshView {
    let mut view = KleinbergMeshView {
        short_links: [NodeId256::ZERO; KLEINBERG_SHORT_DEGREE],
        short_count: 0,
        long_links: [NodeId256::ZERO; KLEINBERG_LONG_DEGREE],
        long_count: 0,
    };

    let mut short_dists = [f32::MAX; KLEINBERG_SHORT_DEGREE];
    let mut short_idx = [usize::MAX; KLEINBERG_SHORT_DEGREE];

    let mut i = 0;
    while i < candidates.len() {
        let d = vivaldi_distance_ms(local_coord, candidates[i].coord);
        if view.short_count < KLEINBERG_SHORT_DEGREE {
            let mut pos = view.short_count;
            while pos > 0 && d < short_dists[pos - 1] {
                short_dists[pos] = short_dists[pos - 1];
                short_idx[pos] = short_idx[pos - 1];
                pos -= 1;
            }
            short_dists[pos] = d;
            short_idx[pos] = i;
            view.short_count += 1;
        } else if d < short_dists[KLEINBERG_SHORT_DEGREE - 1] {
            let mut pos = KLEINBERG_SHORT_DEGREE - 1;
            while pos > 0 && d < short_dists[pos - 1] {
                short_dists[pos] = short_dists[pos - 1];
                short_idx[pos] = short_idx[pos - 1];
                pos -= 1;
            }
            short_dists[pos] = d;
            short_idx[pos] = i;
        }
        i += 1;
    }

    let mut s = 0;
    while s < view.short_count {
        view.short_links[s] = candidates[short_idx[s]].node_id;
        s += 1;
    }

    let mut rng = rng_seed;
    let mut long_idx = [usize::MAX; KLEINBERG_LONG_DEGREE];
    let mut slot = 0;
    while slot < KLEINBERG_LONG_DEGREE {
        let mut total_w = 0.0f32;
        let mut c = 0;
        while c < candidates.len() {
            if !is_in_slice(&short_idx[..view.short_count], c)
                && !is_in_slice(&long_idx[..view.long_count], c)
            {
                let d = vivaldi_distance_ms(local_coord, candidates[c].coord);
                let safe_d = if d < 1.0 { 1.0 } else { d };
                total_w += 1.0 / safe_d;
            }
            c += 1;
        }
        if total_w <= 0.0 {
            break;
        }

        let u01 = ((splitmix64_next(&mut rng) >> 40) as f32) / 16_777_216.0;
        let target = u01 * total_w;
        let mut acc = 0.0f32;
        let mut chosen: Option<usize> = None;

        let mut k = 0;
        while k < candidates.len() {
            if !is_in_slice(&short_idx[..view.short_count], k)
                && !is_in_slice(&long_idx[..view.long_count], k)
            {
                let d = vivaldi_distance_ms(local_coord, candidates[k].coord);
                let safe_d = if d < 1.0 { 1.0 } else { d };
                acc += 1.0 / safe_d;
                chosen = Some(k);
                if acc >= target {
                    break;
                }
            }
            k += 1;
        }

        if let Some(pick) = chosen {
            long_idx[view.long_count] = pick;
            view.long_links[view.long_count] = candidates[pick].node_id;
            view.long_count += 1;
        }
        slot += 1;
    }

    view
}

#[must_use]
fn is_in_slice(slice: &[usize], val: usize) -> bool {
    let mut i = 0;
    while i < slice.len() {
        if slice[i] == val {
            return true;
        }
        i += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kleinberg_selects_disjoint_short_and_long_neighbors() {
        let local = VivaldiCoord::origin();
        let mut cands = [MeshCandidate {
            node_id: NodeId256::ZERO,
            coord: VivaldiCoord::origin(),
            asn: 1,
        }; 20];
        for i in 0..20usize {
            let mut id = [0u8; 32];
            id[0] = (i + 1) as u8;
            cands[i] = MeshCandidate {
                node_id: NodeId256(id),
                coord: VivaldiCoord {
                    vec4: [((i + 1) * 10) as f32, 0.0, 0.0, 0.0],
                    height_ms: 2.0,
                    error: 0.1,
                },
                asn: (i + 100) as u32,
            };
        }
        let view = select_small_world_neighbors(local, &cands, 0xCAFE_1234);
        assert_eq!(view.short_count, KLEINBERG_SHORT_DEGREE);
        assert_eq!(view.long_count, KLEINBERG_LONG_DEGREE);
        assert_eq!(view.short_links[0], cands[0].node_id);
        for l in 0..view.long_count {
            for s in 0..view.short_count {
                assert_ne!(view.long_links[l], view.short_links[s]);
            }
        }
    }
}