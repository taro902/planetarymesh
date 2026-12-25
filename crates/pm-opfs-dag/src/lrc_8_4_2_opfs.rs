use alloc::vec;
use alloc::vec::Vec;

pub const OPFS_LEAF_BYTES: usize = 286_720;
pub const LRC_N: usize = 8;
pub const LRC_K: usize = 4;
pub const LRC_LOCALITY: usize = 2;

pub const LRC_GENERATOR_8X4: [[u8; LRC_K]; LRC_N] = [
    [1, 0, 0, 0],
    [0, 1, 0, 0],
    [0, 0, 1, 0],
    [0, 0, 0, 1],
    [1, 1, 0, 0],
    [0, 0, 1, 1],
    [1, 2, 3, 4],
    [1, 4, 5, 16],
];

#[inline]
pub const fn gf256_mul(mut a: u8, mut b: u8) -> u8 {
    let mut p = 0u8;
    let mut i = 0u8;
    while i < 8 {
        if (b & 1) != 0 {
            p ^= a;
        }
        let hi = a & 0x80;
        a <<= 1;
        if hi != 0 {
            a ^= 0x1D;
        }
        b >>= 1;
        i += 1;
    }
    p
}

pub const fn gf256_inv(a: u8) -> u8 {
    if a == 0 {
        return 0;
    }
    let mut acc = 1u8;
    let mut base = a;
    let mut exp = 254u8;
    while exp > 0 {
        if (exp & 1) != 0 {
            acc = gf256_mul(acc, base);
        }
        base = gf256_mul(base, base);
        exp >>= 1;
    }
    acc
}

pub fn lrc_encode_8_4_2(data_blocks: &[&[u8]; LRC_K]) -> Option<[Vec<u8>; LRC_N]> {
    let len = data_blocks[0].len();
    if len == 0 {
        return None;
    }
    for d in data_blocks.iter() {
        if d.len() != len {
            return None;
        }
    }
    let mut out = [
        vec![0u8; len],
        vec![0u8; len],
        vec![0u8; len],
        vec![0u8; len],
        vec![0u8; len],
        vec![0u8; len],
        vec![0u8; len],
        vec![0u8; len],
    ];
    for r in 0..LRC_N {
        for c in 0..LRC_K {
            let cf = LRC_GENERATOR_8X4[r][c];
            if cf == 0 {
                continue;
            }
            if cf == 1 {
                for b in 0..len {
                    out[r][b] ^= data_blocks[c][b];
                }
            } else {
                for b in 0..len {
                    out[r][b] ^= gf256_mul(data_blocks[c][b], cf);
                }
            }
        }
    }
    Some(out)
}

pub fn lrc_local_repair_single(
    missing_idx: usize,
    available: &[Option<&[u8]>; LRC_N],
) -> Option<(Vec<u8>, usize)> {
    let group_indices: [usize; 3] = match missing_idx {
        0 | 1 | 4 => [0, 1, 4],
        2 | 3 | 5 => [2, 3, 5],
        _ => return None,
    };
    let mut partners: [usize; 2] = [0, 0];
    let mut p_pos = 0usize;
    for &idx in group_indices.iter() {
        if idx != missing_idx {
            partners[p_pos] = idx;
            p_pos += 1;
        }
    }
    let a = available[partners[0]]?;
    let b = available[partners[1]]?;
    if a.len() != b.len() || a.is_empty() {
        return None;
    }
    let mut repaired = vec![0u8; a.len()];
    for i in 0..a.len() {
        repaired[i] = a[i] ^ b[i];
    }
    Some((repaired, LRC_LOCALITY))
}

fn invert_4x4_gf256(mut mat: [[u8; 4]; 4]) -> Option<[[u8; 4]; 4]> {
    let mut inv = [[0u8; 4]; 4];
    for i in 0..4 {
        inv[i][i] = 1;
    }
    for col in 0..4 {
        let mut piv: Option<usize> = None;
        for r in col..4 {
            if mat[r][col] != 0 {
                piv = Some(r);
                break;
            }
        }
        let piv_r = piv?;
        if piv_r != col {
            mat.swap(col, piv_r);
            inv.swap(col, piv_r);
        }
        let factor = gf256_inv(mat[col][col]);
        for c in 0..4 {
            mat[col][c] = gf256_mul(mat[col][c], factor);
            inv[col][c] = gf256_mul(inv[col][c], factor);
        }
        for r in 0..4 {
            if r != col && mat[r][col] != 0 {
                let f = mat[r][col];
                for c in 0..4 {
                    mat[r][c] ^= gf256_mul(f, mat[col][c]);
                    inv[r][c] ^= gf256_mul(f, inv[col][c]);
                }
            }
        }
    }
    Some(inv)
}

pub fn lrc_reconstruct_all_data(
    available: &[Option<&[u8]>; LRC_N],
) -> Option<[Vec<u8>; LRC_K]> {
    let mut present_indices = Vec::with_capacity(LRC_N);
    let mut block_len = 0usize;
    for (idx, slot) in available.iter().enumerate() {
        if let Some(blk) = slot {
            if blk.is_empty() {
                return None;
            }
            if block_len == 0 {
                block_len = blk.len();
            } else if blk.len() != block_len {
                return None;
            }
            present_indices.push(idx);
        }
    }
    if block_len == 0 || present_indices.len() < LRC_K {
        return None;
    }

    let p_len = present_indices.len();
    for i0 in 0..p_len {
        for i1 in (i0 + 1)..p_len {
            for i2 in (i1 + 1)..p_len {
                for i3 in (i2 + 1)..p_len {
                    let idxs = [
                        present_indices[i0],
                        present_indices[i1],
                        present_indices[i2],
                        present_indices[i3],
                    ];
                    let sub = [
                        LRC_GENERATOR_8X4[idxs[0]],
                        LRC_GENERATOR_8X4[idxs[1]],
                        LRC_GENERATOR_8X4[idxs[2]],
                        LRC_GENERATOR_8X4[idxs[3]],
                    ];
                    if let Some(inv_mat) = invert_4x4_gf256(sub) {
                        let s0 = available[idxs[0]]?;
                        let s1 = available[idxs[1]]?;
                        let s2 = available[idxs[2]]?;
                        let s3 = available[idxs[3]]?;
                        let srcs = [s0, s1, s2, s3];
                        let mut data_out = [
                            vec![0u8; block_len],
                            vec![0u8; block_len],
                            vec![0u8; block_len],
                            vec![0u8; block_len],
                        ];
                        for r in 0..LRC_K {
                            for c in 0..4 {
                                let cf = inv_mat[r][c];
                                if cf == 0 {
                                    continue;
                                }
                                for b in 0..block_len {
                                    data_out[r][b] ^= gf256_mul(srcs[c][b], cf);
                                }
                            }
                        }
                        return Some(data_out);
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lrc_8_4_2_recovers_all_56_triple_erasures_and_local_repairs_in_2_reads() {
        let mut d0 = vec![0u8; 64];
        let mut d1 = vec![0u8; 64];
        let mut d2 = vec![0u8; 64];
        let mut d3 = vec![0u8; 64];
        for i in 0..64 {
            d0[i] = (i as u8).wrapping_mul(3).wrapping_add(1);
            d1[i] = (i as u8).wrapping_mul(7).wrapping_add(5);
            d2[i] = (i as u8).wrapping_mul(11).wrapping_add(9);
            d3[i] = (i as u8).wrapping_mul(17).wrapping_add(13);
        }
        let Some(encoded) = lrc_encode_8_4_2(&[&d0, &d1, &d2, &d3]) else {
            assert!(core::hint::black_box(false));
            return;
        };

        for missing in 0..6 {
            let mut avail: [Option<&[u8]>; LRC_N] = [None; LRC_N];
            for i in 0..LRC_N {
                if i != missing {
                    avail[i] = Some(encoded[i].as_slice());
                }
            }
            let Some((repaired, chunks_read)) = lrc_local_repair_single(missing, &avail) else {
                assert!(core::hint::black_box(false));
                return;
            };
            assert_eq!(chunks_read, 2);
            assert_eq!(repaired, encoded[missing]);
        }

        let mut triple_patterns_checked = 0usize;
        for e0 in 0..LRC_N {
            for e1 in (e0 + 1)..LRC_N {
                for e2 in (e1 + 1)..LRC_N {
                    let mut avail: [Option<&[u8]>; LRC_N] = [None; LRC_N];
                    for i in 0..LRC_N {
                        if i != e0 && i != e1 && i != e2 {
                            avail[i] = Some(encoded[i].as_slice());
                        }
                    }
                    let Some(rec) = lrc_reconstruct_all_data(&avail) else {
                        assert!(core::hint::black_box(false));
                        return;
                    };
                    assert_eq!(rec[0], d0);
                    assert_eq!(rec[1], d1);
                    assert_eq!(rec[2], d2);
                    assert_eq!(rec[3], d3);
                    triple_patterns_checked += 1;
                }
            }
        }
        assert_eq!(triple_patterns_checked, 56);
    }
}