pub const RS_DATA_SHARDS: usize = 4;
pub const RS_PARITY_SHARDS: usize = 2;
pub const RS_TOTAL_SHARDS: usize = RS_DATA_SHARDS + RS_PARITY_SHARDS;

const GF256_REDUCE_BYTE: u8 = 0x1D;

const GENERATOR_MATRIX: [[u8; RS_DATA_SHARDS]; RS_TOTAL_SHARDS] = [
    [1, 0, 0, 0],
    [0, 1, 0, 0],
    [0, 0, 1, 0],
    [0, 0, 0, 1],
    [1, 1, 1, 1],
    [1, 2, 4, 8],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RsError {
    MismatchedShardLengths,
    InsufficientSurvivingShards { available: usize, required: usize },
    DuplicateShardIndex(usize),
    InvalidShardIndex(usize),
    SingularMatrix,
    AsnCollision { asn: u32, peer_a: usize, peer_b: usize },
    ZeroAsn(usize),
}

#[must_use]
pub const fn gf256_mul(mut a: u8, mut b: u8) -> u8 {
    let mut acc = 0u8;
    let mut i = 0;
    while i < 8 {
        let mask_b = 0u8.wrapping_sub(b & 1);
        acc ^= a & mask_b;
        let mask_hi = 0u8.wrapping_sub(a >> 7);
        a = (a << 1) ^ (GF256_REDUCE_BYTE & mask_hi);
        b >>= 1;
        i += 1;
    }
    acc
}

#[must_use]
pub const fn gf256_inv(a: u8) -> u8 {
    let a2 = gf256_mul(a, a);
    let a3 = gf256_mul(a2, a);
    let a6 = gf256_mul(a3, a3);
    let a12 = gf256_mul(a6, a6);
    let a15 = gf256_mul(a12, a3);
    let a30 = gf256_mul(a15, a15);
    let a60 = gf256_mul(a30, a30);
    let a120 = gf256_mul(a60, a60);
    let a126 = gf256_mul(a120, a6);
    let a127 = gf256_mul(a126, a);
    gf256_mul(a127, a127)
}

#[must_use]
pub fn validate_asn_disjoint_peers(peer_asns: &[u32; RS_TOTAL_SHARDS]) -> Result<(), RsError> {
    let mut i = 0;
    while i < RS_TOTAL_SHARDS {
        if peer_asns[i] == 0 {
            return Err(RsError::ZeroAsn(i));
        }
        let mut j = i + 1;
        while j < RS_TOTAL_SHARDS {
            if peer_asns[i] == peer_asns[j] {
                return Err(RsError::AsnCollision {
                    asn: peer_asns[i],
                    peer_a: i,
                    peer_b: j,
                });
            }
            j += 1;
        }
        i += 1;
    }
    Ok(())
}

#[must_use]
pub fn rs_encode_4_2(
    data: [&[u8]; RS_DATA_SHARDS],
    parity_out: [&mut [u8]; RS_PARITY_SHARDS],
) -> Result<(), RsError> {
    let len = data[0].len();
    let mut d = 1;
    while d < RS_DATA_SHARDS {
        if data[d].len() != len {
            return Err(RsError::MismatchedShardLengths);
        }
        d += 1;
    }
    if parity_out[0].len() != len || parity_out[1].len() != len {
        return Err(RsError::MismatchedShardLengths);
    }

    let [p0, p1] = parity_out;
    let mut i = 0;
    while i < len {
        let d0 = data[0][i];
        let d1 = data[1][i];
        let d2 = data[2][i];
        let d3 = data[3][i];
        p0[i] = d0 ^ d1 ^ d2 ^ d3;
        p1[i] = d0 ^ gf256_mul(2, d1) ^ gf256_mul(4, d2) ^ gf256_mul(8, d3);
        i += 1;
    }
    Ok(())
}

fn invert_4x4_gf256(sub: [[u8; RS_DATA_SHARDS]; RS_DATA_SHARDS]) -> Result<[[u8; 4]; 4], RsError> {
    let mut aug = [[0u8; 8]; 4];
    let mut r = 0;
    while r < 4 {
        let mut c = 0;
        while c < 4 {
            aug[r][c] = sub[r][c];
            c += 1;
        }
        aug[r][4 + r] = 1;
        r += 1;
    }

    let mut col = 0;
    while col < 4 {
        let mut pivot_row = col;
        while pivot_row < 4 && aug[pivot_row][col] == 0 {
            pivot_row += 1;
        }
        if pivot_row == 4 {
            return Err(RsError::SingularMatrix);
        }
        if pivot_row != col {
            aug.swap(col, pivot_row);
        }
        let inv_p = gf256_inv(aug[col][col]);
        let mut c = 0;
        while c < 8 {
            aug[col][c] = gf256_mul(aug[col][c], inv_p);
            c += 1;
        }
        let mut row = 0;
        while row < 4 {
            if row != col && aug[row][col] != 0 {
                let factor = aug[row][col];
                let mut k = 0;
                while k < 8 {
                    aug[row][k] ^= gf256_mul(factor, aug[col][k]);
                    k += 1;
                }
            }
            row += 1;
        }
        col += 1;
    }

    let mut inv = [[0u8; 4]; 4];
    let mut i = 0;
    while i < 4 {
        let mut j = 0;
        while j < 4 {
            inv[i][j] = aug[i][4 + j];
            j += 1;
        }
        i += 1;
    }
    Ok(inv)
}

#[must_use]
pub fn rs_reconstruct_4_2(
    available_shards: [Option<&[u8]>; RS_TOTAL_SHARDS],
    data_out: [&mut [u8]; RS_DATA_SHARDS],
) -> Result<(), RsError> {
    let mut indices = [0usize; RS_DATA_SHARDS];
    let mut found = 0usize;
    let mut shard_len: Option<usize> = None;

    let mut s = 0;
    while s < RS_TOTAL_SHARDS {
        if let Some(slice) = available_shards[s] {
            match shard_len {
                Some(expected) if slice.len() != expected => {
                    return Err(RsError::MismatchedShardLengths);
                }
                None => shard_len = Some(slice.len()),
                _ => {}
            }
            if found < RS_DATA_SHARDS {
                indices[found] = s;
                found += 1;
            }
        }
        s += 1;
    }

    if found < RS_DATA_SHARDS {
        return Err(RsError::InsufficientSurvivingShards {
            available: found,
            required: RS_DATA_SHARDS,
        });
    }

    let Some(len) = shard_len else {
        return Err(RsError::InsufficientSurvivingShards {
            available: 0,
            required: RS_DATA_SHARDS,
        });
    };

    let [out0, out1, out2, out3] = data_out;
    if out0.len() != len || out1.len() != len || out2.len() != len || out3.len() != len {
        return Err(RsError::MismatchedShardLengths);
    }

    let mut sub = [[0u8; RS_DATA_SHARDS]; RS_DATA_SHARDS];
    let mut r = 0;
    while r < RS_DATA_SHARDS {
        sub[r] = GENERATOR_MATRIX[indices[r]];
        r += 1;
    }
    let inv = invert_4x4_gf256(sub)?;

    let Some(src0) = available_shards[indices[0]] else {
        return Err(RsError::InvalidShardIndex(indices[0]));
    };
    let Some(src1) = available_shards[indices[1]] else {
        return Err(RsError::InvalidShardIndex(indices[1]));
    };
    let Some(src2) = available_shards[indices[2]] else {
        return Err(RsError::InvalidShardIndex(indices[2]));
    };
    let Some(src3) = available_shards[indices[3]] else {
        return Err(RsError::InvalidShardIndex(indices[3]));
    };

    let mut i = 0;
    while i < len {
        let v = [src0[i], src1[i], src2[i], src3[i]];
        out0[i] = gf256_mul(inv[0][0], v[0])
            ^ gf256_mul(inv[0][1], v[1])
            ^ gf256_mul(inv[0][2], v[2])
            ^ gf256_mul(inv[0][3], v[3]);
        out1[i] = gf256_mul(inv[1][0], v[0])
            ^ gf256_mul(inv[1][1], v[1])
            ^ gf256_mul(inv[1][2], v[2])
            ^ gf256_mul(inv[1][3], v[3]);
        out2[i] = gf256_mul(inv[2][0], v[0])
            ^ gf256_mul(inv[2][1], v[1])
            ^ gf256_mul(inv[2][2], v[2])
            ^ gf256_mul(inv[2][3], v[3]);
        out3[i] = gf256_mul(inv[3][0], v[0])
            ^ gf256_mul(inv[3][1], v[1])
            ^ gf256_mul(inv[3][2], v[2])
            ^ gf256_mul(inv[3][3], v[3]);
        i += 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rs_4_2_recovers_all_dual_erasure_patterns_and_checks_asn_disjointness() {
        let d0 = [0x11u8; 64];
        let d1 = [0x22u8; 64];
        let d2 = [0x33u8; 64];
        let d3 = [0x44u8; 64];
        let mut p0 = [0u8; 64];
        let mut p1 = [0u8; 64];

        assert_eq!(rs_encode_4_2([&d0, &d1, &d2, &d3], [&mut p0, &mut p1]), Ok(()));

        let all: [&[u8]; 6] = [&d0, &d1, &d2, &d3, &p0, &p1];
        let mut miss_a = 0;
        while miss_a < 6 {
            let mut miss_b = miss_a + 1;
            while miss_b < 6 {
                let mut avail: [Option<&[u8]>; 6] = [None; 6];
                let mut s = 0;
                while s < 6 {
                    if s != miss_a && s != miss_b {
                        avail[s] = Some(all[s]);
                    }
                    s += 1;
                }
                let mut r0 = [0u8; 64];
                let mut r1 = [0u8; 64];
                let mut r2 = [0u8; 64];
                let mut r3 = [0u8; 64];
                assert_eq!(rs_reconstruct_4_2(avail, [&mut r0, &mut r1, &mut r2, &mut r3]), Ok(()));
                assert_eq!(r0, d0);
                assert_eq!(r1, d1);
                assert_eq!(r2, d2);
                assert_eq!(r3, d3);
                miss_b += 1;
            }
            miss_a += 1;
        }

        assert_eq!(
            validate_asn_disjoint_peers(&[13335, 15169, 16509, 8075, 32934, 20940]),
            Ok(())
        );
        assert_eq!(
            validate_asn_disjoint_peers(&[13335, 15169, 13335, 8075, 32934, 20940]),
            Err(RsError::AsnCollision {
                asn: 13335,
                peer_a: 0,
                peer_b: 2,
            })
        );
    }

    #[test]
    fn adv_rs_4_2_rejects_insufficient_shards_zero_asn_and_mismatch() {
        assert_eq!(
            validate_asn_disjoint_peers(&[13335, 0, 16509, 8075, 32934, 20940]),
            Err(RsError::ZeroAsn(1))
        );
        let d0 = [1u8; 8];
        let d1 = [2u8; 8];
        let d2 = [3u8; 8];
        let d3 = [4u8; 7];
        let mut p0 = [0u8; 8];
        let mut p1 = [0u8; 8];
        assert_eq!(
            rs_encode_4_2([&d0, &d1, &d2, &d3], [&mut p0, &mut p1]),
            Err(RsError::MismatchedShardLengths)
        );
        let mut r0 = [0u8; 8];
        let mut r1 = [0u8; 8];
        let mut r2 = [0u8; 8];
        let mut r3 = [0u8; 8];
        let few = [Some(&d0[..]), Some(&d1[..]), Some(&d2[..]), None, None, None];
        assert_eq!(
            rs_reconstruct_4_2(few, [&mut r0, &mut r1, &mut r2, &mut r3]),
            Err(RsError::InsufficientSurvivingShards {
                available: 3,
                required: 4,
            })
        );
    }
}