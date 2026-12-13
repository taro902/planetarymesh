use pm_numerics::{MERSENNE_P61, mersenne61_add, mersenne61_mul, mersenne61_reduce_u64};

use crate::fiat_shamir_transcript::FiatShamirTranscript;

pub const FREIVALDS_INDEPENDENT_ROUNDS: usize = 2;
pub const FREIVALDS_MAX_BATCH_LAYERS: usize = 1_024;
pub const FREIVALDS_MAX_DIM: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FreivaldsError {
    EmptyBatch,
    BatchExceeds1024Layers(usize),
    InvalidMatrixDimensions,
    DimensionMismatch,
    DimensionExceedsWorkspace(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreivaldsChallengeTuple {
    pub alpha: u64,
    pub left_seed: u64,
    pub right_seed: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct FreivaldsLayerTriple<'a> {
    pub m: usize,
    pub k: usize,
    pub n: usize,
    pub a_m61: &'a [u64],
    pub b_m61: &'a [u64],
    pub c_m61: &'a [u64],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreivaldsResult {
    pub passed: bool,
    pub round_lhs: [u64; FREIVALDS_INDEPENDENT_ROUNDS],
    pub round_rhs: [u64; FREIVALDS_INDEPENDENT_ROUNDS],
    pub layers_verified: usize,
}

#[must_use]
pub fn derive_independent_challenges(
    transcript: &mut FiatShamirTranscript,
) -> [FreivaldsChallengeTuple; FREIVALDS_INDEPENDENT_ROUNDS] {
    let c0 = FreivaldsChallengeTuple {
        alpha: transcript.challenge_m61_nonzero(b"alpha_round_0"),
        left_seed: transcript.challenge_m61_nonzero(b"r_left_round_0"),
        right_seed: transcript.challenge_m61_nonzero(b"r_right_round_0"),
    };
    let c1 = FreivaldsChallengeTuple {
        alpha: transcript.challenge_m61_nonzero(b"alpha_round_1"),
        left_seed: transcript.challenge_m61_nonzero(b"r_left_round_1"),
        right_seed: transcript.challenge_m61_nonzero(b"r_right_round_1"),
    };
    [c0, c1]
}

fn fill_vandermonde_challenge_vec(seed: u64, len: usize, out: &mut [u64]) {
    let mut cur = 1u64;
    let mut i = 0;
    while i < len {
        out[i] = cur;
        cur = mersenne61_mul(cur, seed);
        i += 1;
    }
}

fn eval_layer_bilinear_pair(
    layer: &FreivaldsLayerTriple<'_>,
    r_left: &[u64],
    r_right: &[u64],
) -> Result<(u64, u64), FreivaldsError> {
    if layer.m == 0 || layer.k == 0 || layer.n == 0 {
        return Err(FreivaldsError::InvalidMatrixDimensions);
    }
    if layer.m > FREIVALDS_MAX_DIM || layer.k > FREIVALDS_MAX_DIM || layer.n > FREIVALDS_MAX_DIM {
        return Err(FreivaldsError::DimensionExceedsWorkspace(
            layer.m.max(layer.k).max(layer.n),
        ));
    }
    if layer.a_m61.len() != layer.m * layer.k
        || layer.b_m61.len() != layer.k * layer.n
        || layer.c_m61.len() != layer.m * layer.n
    {
        return Err(FreivaldsError::DimensionMismatch);
    }

    let mut va = [0u64; FREIVALDS_MAX_DIM];
    let mut j = 0;
    while j < layer.k {
        let mut acc = 0u64;
        let mut i = 0;
        while i < layer.m {
            let term = mersenne61_mul(r_left[i], layer.a_m61[i * layer.k + j]);
            acc = mersenne61_add(acc, term);
            i += 1;
        }
        va[j] = acc;
        j += 1;
    }

    let mut br = [0u64; FREIVALDS_MAX_DIM];
    let mut kk = 0;
    while kk < layer.k {
        let mut acc = 0u64;
        let mut col = 0;
        while col < layer.n {
            let term = mersenne61_mul(layer.b_m61[kk * layer.n + col], r_right[col]);
            acc = mersenne61_add(acc, term);
            col += 1;
        }
        br[kk] = acc;
        kk += 1;
    }

    let mut lhs_scalar = 0u64;
    let mut t = 0;
    while t < layer.k {
        lhs_scalar = mersenne61_add(lhs_scalar, mersenne61_mul(va[t], br[t]));
        t += 1;
    }

    let mut rhs_scalar = 0u64;
    let mut row = 0;
    while row < layer.m {
        let mut cr = 0u64;
        let mut col = 0;
        while col < layer.n {
            let term = mersenne61_mul(layer.c_m61[row * layer.n + col], r_right[col]);
            cr = mersenne61_add(cr, term);
            col += 1;
        }
        rhs_scalar = mersenne61_add(rhs_scalar, mersenne61_mul(r_left[row], cr));
        row += 1;
    }

    Ok((mersenne61_reduce_u64(lhs_scalar), mersenne61_reduce_u64(rhs_scalar)))
}

#[must_use]
pub fn verify_batched_bilinear_freivalds(
    layers: &[FreivaldsLayerTriple<'_>],
    challenges: &[FreivaldsChallengeTuple; FREIVALDS_INDEPENDENT_ROUNDS],
) -> Result<FreivaldsResult, FreivaldsError> {
    if layers.is_empty() {
        return Err(FreivaldsError::EmptyBatch);
    }
    if layers.len() > FREIVALDS_MAX_BATCH_LAYERS {
        return Err(FreivaldsError::BatchExceeds1024Layers(layers.len()));
    }

    let mut round_lhs = [0u64; FREIVALDS_INDEPENDENT_ROUNDS];
    let mut round_rhs = [0u64; FREIVALDS_INDEPENDENT_ROUNDS];

    let mut round = 0;
    while round < FREIVALDS_INDEPENDENT_ROUNDS {
        let ch = challenges[round];
        let mut alpha_pow = 1u64;
        let mut acc_lhs = 0u64;
        let mut acc_rhs = 0u64;

        let mut r_left = [0u64; FREIVALDS_MAX_DIM];
        let mut r_right = [0u64; FREIVALDS_MAX_DIM];

        let mut l_idx = 0;
        while l_idx < layers.len() {
            let layer = &layers[l_idx];
            if layer.m > FREIVALDS_MAX_DIM || layer.n > FREIVALDS_MAX_DIM {
                return Err(FreivaldsError::DimensionExceedsWorkspace(
                    layer.m.max(layer.n),
                ));
            }
            fill_vandermonde_challenge_vec(ch.left_seed, layer.m, &mut r_left);
            fill_vandermonde_challenge_vec(ch.right_seed, layer.n, &mut r_right);

            let (l_val, r_val) = eval_layer_bilinear_pair(layer, &r_left[..layer.m], &r_right[..layer.n])?;
            acc_lhs = mersenne61_add(acc_lhs, mersenne61_mul(alpha_pow, l_val));
            acc_rhs = mersenne61_add(acc_rhs, mersenne61_mul(alpha_pow, r_val));
            alpha_pow = mersenne61_mul(alpha_pow, ch.alpha);
            l_idx += 1;
        }

        round_lhs[round] = acc_lhs;
        round_rhs[round] = acc_rhs;
        round += 1;
    }

    let passed = round_lhs[0] == round_rhs[0] && round_lhs[1] == round_rhs[1];
    Ok(FreivaldsResult {
        passed,
        round_lhs,
        round_rhs,
        layers_verified: layers.len(),
    })
}

#[must_use]
pub fn verify_single_bilinear_freivalds(
    layer: FreivaldsLayerTriple<'_>,
    transcript: &mut FiatShamirTranscript,
) -> Result<FreivaldsResult, FreivaldsError> {
    let challenges = derive_independent_challenges(transcript);
    verify_batched_bilinear_freivalds(&[layer], &challenges)
}

const _: () = {
    let p61_sq: u128 = (MERSENNE_P61 as u128) * (MERSENNE_P61 as u128);
    assert!(4u128 * (1u128 << 119) < p61_sq);
    assert!(4u128 * (1u128 << 120) < p61_sq + (1u128 << 63));
    let batch_num: u128 = 1_025u128 * 1_025u128;
    assert!(batch_num < (p61_sq >> 101));
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batched_bilinear_freivalds_accepts_exact_and_catches_1bit_forgery() {
        let a = [1u64, 2, 3, 4];
        let b = [5u64, 6, 7, 8];
        let c = [19u64, 22, 43, 50];
        let layer = FreivaldsLayerTriple {
            m: 2,
            k: 2,
            n: 2,
            a_m61: &a,
            b_m61: &b,
            c_m61: &c,
        };
        let mut tr = FiatShamirTranscript::new(b"PM-TEST-FREIVALDS");
        let Ok(ok_res) = verify_single_bilinear_freivalds(layer, &mut tr) else {
            assert_eq!(0, 1);
            return;
        };
        assert!(ok_res.passed);

        let c_forged = [19u64, 22, 43, 51];
        let bad_layer = FreivaldsLayerTriple {
            m: 2,
            k: 2,
            n: 2,
            a_m61: &a,
            b_m61: &b,
            c_m61: &c_forged,
        };
        let Ok(bad_res) = verify_single_bilinear_freivalds(bad_layer, &mut tr) else {
            assert_eq!(0, 1);
            return;
        };
        assert!(!bad_res.passed);
    }
}