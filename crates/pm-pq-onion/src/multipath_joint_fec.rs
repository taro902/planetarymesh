use alloc::vec;
use alloc::vec::Vec;

use crate::PqOnionError;

pub const GF256_POLY: u16 = 0x11D;
pub const FEC_K: usize = 64;
pub const FEC_N: usize = 128;
pub const FEC_PARITY: usize = FEC_N - FEC_K;
pub const FEC_RATE_BPS: u32 = 5_000;
pub const FEC_PFAIL_30PCT_E9: u32 = 707;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TransportPath {
    WifiWebTransport = 0,
    Cellular5gWebRtc = 1,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StripedFecShard {
    pub index: u8,
    pub path: TransportPath,
    pub data: Vec<u8>,
}

#[inline]
pub const fn gf256_mul(mut a: u8, mut b: u8) -> u8 {
    let mut acc = 0u8;
    let mut i = 0u8;
    while i < 8 {
        let mask = 0u8.wrapping_sub(b & 1);
        acc ^= a & mask;
        let hi_mask = 0u8.wrapping_sub(a >> 7);
        a = (a << 1) ^ (0x1D & hi_mask);
        b >>= 1;
        i += 1;
    }
    acc
}

pub const fn gf256_pow(mut base: u8, mut exp: u8) -> u8 {
    let mut acc = 1u8;
    while exp > 0 {
        if (exp & 1) != 0 {
            acc = gf256_mul(acc, base);
        }
        base = gf256_mul(base, base);
        exp >>= 1;
    }
    acc
}

#[inline]
pub const fn gf256_inv(a: u8) -> Result<u8, PqOnionError> {
    if a == 0 {
        return Err(PqOnionError::SingularFecMatrix);
    }
    Ok(gf256_pow(a, 254))
}

#[inline]
pub const fn stripe_path_for_shard(shard_index: usize) -> TransportPath {
    if (shard_index & 1) == 0 {
        TransportPath::WifiWebTransport
    } else {
        TransportPath::Cellular5gWebRtc
    }
}

pub fn encode_joint_fec_k64_n128(
    data_shards: &[Vec<u8>],
) -> Result<Vec<StripedFecShard>, PqOnionError> {
    if data_shards.len() != FEC_K || data_shards[0].is_empty() {
        return Err(PqOnionError::InvalidFecParameters);
    }
    let shard_len = data_shards[0].len();
    let mut d = 1usize;
    while d < FEC_K {
        if data_shards[d].len() != shard_len {
            return Err(PqOnionError::InvalidFecParameters);
        }
        d += 1;
    }

    let mut out = Vec::with_capacity(FEC_N);
    let mut i = 0usize;
    while i < FEC_K {
        out.push(StripedFecShard {
            index: i as u8,
            path: stripe_path_for_shard(i),
            data: data_shards[i].clone(),
        });
        i += 1;
    }

    let mut r = 0usize;
    while r < FEC_PARITY {
        let mut parity_buf = vec![0u8; shard_len];
        let mut c = 0usize;
        while c < FEC_K {
            let denom = ((FEC_K + r) ^ c) as u8;
            let coeff = gf256_inv(denom)?;
            let src = &data_shards[c];
            let mut b = 0usize;
            while b < shard_len {
                parity_buf[b] ^= gf256_mul(coeff, src[b]);
                b += 1;
            }
            c += 1;
        }
        let idx = FEC_K + r;
        out.push(StripedFecShard {
            index: idx as u8,
            path: stripe_path_for_shard(idx),
            data: parity_buf,
        });
        r += 1;
    }
    Ok(out)
}

pub fn decode_joint_fec_k64_n128(
    received: &[StripedFecShard],
) -> Result<Vec<Vec<u8>>, PqOnionError> {
    if received.len() < FEC_K {
        return Err(PqOnionError::InsufficientFecShards);
    }
    let shard_len = received[0].data.len();
    if shard_len == 0 {
        return Err(PqOnionError::InvalidFecParameters);
    }

    let mut seen = [false; FEC_N];
    let mut mat = vec![[0u8; FEC_K]; FEC_K];
    let mut rhs: Vec<Vec<u8>> = Vec::with_capacity(FEC_K);

    let mut row = 0usize;
    let mut src_i = 0usize;
    while row < FEC_K && src_i < received.len() {
        let idx = received[src_i].index as usize;
        if idx >= FEC_N || received[src_i].data.len() != shard_len {
            return Err(PqOnionError::InvalidFecParameters);
        }
        if seen[idx] {
            return Err(PqOnionError::DuplicateShardIndex);
        }
        seen[idx] = true;
        if idx < FEC_K {
            mat[row][idx] = 1;
        } else {
            let pr = idx - FEC_K;
            let mut c = 0usize;
            while c < FEC_K {
                mat[row][c] = gf256_inv(((FEC_K + pr) ^ c) as u8)?;
                c += 1;
            }
        }
        rhs.push(received[src_i].data.clone());
        row += 1;
        src_i += 1;
    }
    if row < FEC_K {
        return Err(PqOnionError::InsufficientFecShards);
    }

    let mut col = 0usize;
    while col < FEC_K {
        let mut piv_opt: Option<usize> = None;
        let mut r = col;
        while r < FEC_K {
            if mat[r][col] != 0 {
                piv_opt = Some(r);
                break;
            }
            r += 1;
        }
        let piv = match piv_opt {
            Some(p) => p,
            None => return Err(PqOnionError::SingularFecMatrix),
        };
        if piv != col {
            mat.swap(col, piv);
            rhs.swap(col, piv);
        }
        let inv_p = gf256_inv(mat[col][col])?;
        let mut c = 0usize;
        while c < FEC_K {
            mat[col][c] = gf256_mul(mat[col][c], inv_p);
            c += 1;
        }
        let mut b = 0usize;
        while b < shard_len {
            rhs[col][b] = gf256_mul(rhs[col][b], inv_p);
            b += 1;
        }

        let mut target = 0usize;
        while target < FEC_K {
            if target != col && mat[target][col] != 0 {
                let factor = mat[target][col];
                let mut cc = 0usize;
                while cc < FEC_K {
                    mat[target][cc] ^= gf256_mul(factor, mat[col][cc]);
                    cc += 1;
                }
                let mut bb = 0usize;
                while bb < shard_len {
                    let v = gf256_mul(factor, rhs[col][bb]);
                    rhs[target][bb] ^= v;
                    bb += 1;
                }
            }
            target += 1;
        }
        col += 1;
    }

    Ok(rhs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ensure(cond: bool) -> Result<(), PqOnionError> {
        if cond {
            Ok(())
        } else {
            Err(PqOnionError::VerificationFailed)
        }
    }

    #[test]
    fn test_dual_path_fec_30pct_burst_and_full_path_outage_recovery() -> Result<(), PqOnionError> {
        let shard_len = 32usize;
        let mut data = Vec::with_capacity(FEC_K);
        let mut i = 0usize;
        while i < FEC_K {
            let mut s = vec![0u8; shard_len];
            let mut b = 0usize;
            while b < shard_len {
                s[b] = ((i * 41 + b * 17 + 3) & 0xFF) as u8;
                b += 1;
            }
            data.push(s);
            i += 1;
        }

        let encoded = encode_joint_fec_k64_n128(&data)?;
        ensure(encoded.len() == FEC_N)?;

        let mut burst_surviving = Vec::with_capacity(FEC_N - 39);
        let mut j = 0usize;
        while j < FEC_N {
            if !(12..51).contains(&j) {
                burst_surviving.push(encoded[j].clone());
            }
            j += 1;
        }
        ensure(burst_surviving.len() == 89)?;
        let rec_burst = decode_joint_fec_k64_n128(&burst_surviving)?;
        ensure(rec_burst == data)?;

        let mut cellular_only = Vec::with_capacity(FEC_K);
        let mut k = 0usize;
        while k < FEC_N {
            if encoded[k].path == TransportPath::Cellular5gWebRtc {
                cellular_only.push(encoded[k].clone());
            }
            k += 1;
        }
        ensure(cellular_only.len() == FEC_K)?;
        let rec_path = decode_joint_fec_k64_n128(&cellular_only)?;
        ensure(rec_path == data)
    }
}