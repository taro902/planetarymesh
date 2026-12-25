use alloc::vec;
use alloc::vec::Vec;

use pm_mpc_fss::dcf_comparison_tree::blake3_xof64;
use pm_opfs_dag::blake3_arity64_dag::blake3_hash_256;
use pm_ternary_kv::ternary_5trit_codec::Trit;
use pm_ternary_kv::tmac_lut4_gemv::{TmacLut4, encode_4trit_lut_index};

use crate::{LORA_RANK, LoraPirError, Q824_FRAC_BITS};

const LUT4_GROUP: usize = 4;
const Q824_LO_MASK: i64 = (1i64 << Q824_FRAC_BITS) - 1;
const Q824_MAX_HI_ABS: i64 = 1i64 << 28;
const SHARE_DOMAIN_TAG: u32 = 0x4C4F_5241;
const BASE_DIGEST_TAG: &[u8] = b"PM-LORA-FROZEN-BASE-V1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoraMpcConfig {
    pub in_dim: usize,
    pub out_dim: usize,
    pub rank: usize,
    pub scale_q824: i64,
    pub learning_rate_q824: i64,
    pub max_l2_norm_sq_q824: u128,
}

impl LoraMpcConfig {
    pub fn validate(&self) -> Result<(), LoraPirError> {
        if self.in_dim == 0 || !self.in_dim.is_multiple_of(LUT4_GROUP) || self.out_dim == 0 {
            return Err(LoraPirError::InvalidDimension);
        }
        if self.rank != LORA_RANK {
            return Err(LoraPirError::InvalidRank);
        }
        if self.learning_rate_q824 < 0 {
            return Err(LoraPirError::InvalidDimension);
        }
        if self.max_l2_norm_sq_q824 == 0 {
            return Err(LoraPirError::ZeroMaxNorm);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretSharedGradQ824 {
    pub party_id: u8,
    pub epoch: u64,
    pub values: Vec<i64>,
}

impl SecretSharedGradQ824 {
    pub fn split_secret_q824(
        secret: &[i64],
        epoch: u64,
        mask_seed: [u32; 4],
    ) -> (Self, Self) {
        let mut s0 = Vec::with_capacity(secret.len());
        let mut s1 = Vec::with_capacity(secret.len());
        let mut counter: u32 = 0;
        let mut offset = 0usize;
        while offset < secret.len() {
            let mut block = [0u32; 16];
            block[0] = mask_seed[0];
            block[1] = mask_seed[1];
            block[2] = mask_seed[2];
            block[3] = mask_seed[3];
            block[4] = epoch as u32;
            block[5] = (epoch >> 32) as u32;
            block[6] = SHARE_DOMAIN_TAG;
            block[7] = counter;
            let words = blake3_xof64(block, counter, 32);
            let mut lane = 0usize;
            while lane < 8 && offset < secret.len() {
                let lo = u64::from(words[lane * 2]);
                let hi = u64::from(words[lane * 2 + 1]) << 32;
                let mask = (lo | hi) as i64;
                s0.push(mask);
                s1.push(secret[offset].wrapping_sub(mask));
                offset += 1;
                lane += 1;
            }
            counter = counter.wrapping_add(1);
        }
        (
            Self {
                party_id: 0,
                epoch,
                values: s0,
            },
            Self {
                party_id: 1,
                epoch,
                values: s1,
            },
        )
    }

    pub fn reconstruct_q824(&self, other: &Self) -> Result<Vec<i64>, LoraPirError> {
        if self.party_id > 1 || other.party_id > 1 || self.party_id == other.party_id {
            return Err(LoraPirError::InvalidPartyId);
        }
        if self.epoch != other.epoch {
            return Err(LoraPirError::EpochMismatch);
        }
        if self.values.len() != other.values.len() {
            return Err(LoraPirError::ShareLengthMismatch);
        }
        let mut out = Vec::with_capacity(self.values.len());
        let mut i = 0usize;
        while i < self.values.len() {
            out.push(self.values[i].wrapping_add(other.values[i]));
            i += 1;
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoraAdapterState {
    pub config: LoraMpcConfig,
    pub frozen_base_lut: Vec<u8>,
    pub frozen_base_digest: [u8; 32],
    pub a_weights_q824: Vec<i64>,
    pub b_weights_q824: Vec<i64>,
    pub epoch: u64,
}

fn compute_frozen_base_digest(
    out_dim: usize,
    in_dim: usize,
    base_lut: &[u8],
) -> [u8; 32] {
    let mut buf = Vec::with_capacity(BASE_DIGEST_TAG.len() + 16 + base_lut.len());
    buf.extend_from_slice(BASE_DIGEST_TAG);
    buf.extend_from_slice(&(out_dim as u64).to_le_bytes());
    buf.extend_from_slice(&(in_dim as u64).to_le_bytes());
    buf.extend_from_slice(base_lut);
    blake3_hash_256(&buf)
}

impl LoraAdapterState {
    pub fn new(
        config: LoraMpcConfig,
        base_trits: &[Trit],
        init_a_q824: Vec<i64>,
        init_b_q824: Vec<i64>,
    ) -> Result<Self, LoraPirError> {
        config.validate()?;
        let base_len = config
            .out_dim
            .checked_mul(config.in_dim)
            .ok_or(LoraPirError::ArithmeticOverflow)?;
        let a_len = config
            .rank
            .checked_mul(config.in_dim)
            .ok_or(LoraPirError::ArithmeticOverflow)?;
        let b_len = config
            .out_dim
            .checked_mul(config.rank)
            .ok_or(LoraPirError::ArithmeticOverflow)?;
        if base_trits.len() != base_len || init_a_q824.len() != a_len || init_b_q824.len() != b_len
        {
            return Err(LoraPirError::InvalidDimension);
        }
        let groups_per_row = config.in_dim / LUT4_GROUP;
        let mut frozen_base_lut = Vec::with_capacity(config.out_dim * groups_per_row);
        let mut r = 0usize;
        while r < config.out_dim {
            let row_base = r * config.in_dim;
            let mut g = 0usize;
            while g < groups_per_row {
                let c = row_base + g * LUT4_GROUP;
                let idx = encode_4trit_lut_index([
                    base_trits[c],
                    base_trits[c + 1],
                    base_trits[c + 2],
                    base_trits[c + 3],
                ]);
                frozen_base_lut.push(idx);
                g += 1;
            }
            r += 1;
        }
        let frozen_base_digest =
            compute_frozen_base_digest(config.out_dim, config.in_dim, &frozen_base_lut);
        Ok(Self {
            config,
            frozen_base_lut,
            frozen_base_digest,
            a_weights_q824: init_a_q824,
            b_weights_q824: init_b_q824,
            epoch: 0,
        })
    }

    pub fn verify_base_integrity(&self) -> Result<(), LoraPirError> {
        let expected = compute_frozen_base_digest(
            self.config.out_dim,
            self.config.in_dim,
            &self.frozen_base_lut,
        );
        if !crate::opfs_dpf_pir_rag::ct_eq_32(&expected, &self.frozen_base_digest) {
            return Err(LoraPirError::BaseWeightDigestMismatch);
        }
        Ok(())
    }

    pub fn total_lora_params(&self) -> usize {
        self.a_weights_q824.len() + self.b_weights_q824.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EpochAggReport {
    pub epoch: u64,
    pub peers_aggregated: u32,
    pub peers_clipped: u32,
    pub frozen_base_digest_preserved: bool,
    pub post_update_l2_norm_sq_q824: u128,
}

fn split_q824_limbs(v: i64) -> Result<(i32, i32), LoraPirError> {
    let hi = v >> Q824_FRAC_BITS;
    if !(-Q824_MAX_HI_ABS..Q824_MAX_HI_ABS).contains(&hi) {
        return Err(LoraPirError::ArithmeticOverflow);
    }
    let lo = (v & Q824_LO_MASK) as i32;
    Ok((hi as i32, lo))
}

pub fn forward_frozen_ternary_plus_lora(
    state: &LoraAdapterState,
    input_q824: &[i64],
) -> Result<Vec<i64>, LoraPirError> {
    state.config.validate()?;
    state.verify_base_integrity()?;
    if input_q824.len() != state.config.in_dim {
        return Err(LoraPirError::InvalidDimension);
    }
    let groups = state.config.in_dim / LUT4_GROUP;
    let expected_lut_len = state
        .config
        .out_dim
        .checked_mul(groups)
        .ok_or(LoraPirError::ArithmeticOverflow)?;
    let expected_a_len = state
        .config
        .rank
        .checked_mul(state.config.in_dim)
        .ok_or(LoraPirError::ArithmeticOverflow)?;
    let expected_b_len = state
        .config
        .out_dim
        .checked_mul(state.config.rank)
        .ok_or(LoraPirError::ArithmeticOverflow)?;
    if state.frozen_base_lut.len() != expected_lut_len
        || state.a_weights_q824.len() != expected_a_len
        || state.b_weights_q824.len() != expected_b_len
    {
        return Err(LoraPirError::InvalidDimension);
    }
    let mut luts_hi = Vec::with_capacity(groups);
    let mut luts_lo = Vec::with_capacity(groups);
    let mut g = 0usize;
    while g < groups {
        let base = g * LUT4_GROUP;
        let (h0, l0) = split_q824_limbs(input_q824[base])?;
        let (h1, l1) = split_q824_limbs(input_q824[base + 1])?;
        let (h2, l2) = split_q824_limbs(input_q824[base + 2])?;
        let (h3, l3) = split_q824_limbs(input_q824[base + 3])?;
        luts_hi.push(TmacLut4::build_add_sub_only([h0, h1, h2, h3]));
        luts_lo.push(TmacLut4::build_add_sub_only([l0, l1, l2, l3]));
        g += 1;
    }

    let mut latent = vec![0i64; state.config.rank];
    let mut r = 0usize;
    while r < state.config.rank {
        let a_row = r * state.config.in_dim;
        let mut acc: i128 = 0;
        let mut c = 0usize;
        while c < state.config.in_dim {
            let prod = i128::from(state.a_weights_q824[a_row + c]) * i128::from(input_q824[c]);
            acc = acc
                .checked_add(prod)
                .ok_or(LoraPirError::ArithmeticOverflow)?;
            c += 1;
        }
        latent[r] = i64::try_from(acc >> Q824_FRAC_BITS)
            .map_err(|_| LoraPirError::ArithmeticOverflow)?;
        r += 1;
    }

    let mut out = Vec::with_capacity(state.config.out_dim);
    let mut o = 0usize;
    while o < state.config.out_dim {
        let lut_row = o * groups;
        let mut base_acc: i128 = 0;
        let mut k = 0usize;
        while k < groups {
            let idx = state.frozen_base_lut[lut_row + k];
            let hi_val = luts_hi[k]
                .lookup(idx)
                .map_err(|_| LoraPirError::InvalidLutIndex)?;
            let lo_val = luts_lo[k]
                .lookup(idx)
                .map_err(|_| LoraPirError::InvalidLutIndex)?;
            let term = (i128::from(hi_val) << Q824_FRAC_BITS) + i128::from(lo_val);
            base_acc = base_acc
                .checked_add(term)
                .ok_or(LoraPirError::ArithmeticOverflow)?;
            k += 1;
        }

        let b_row = o * state.config.rank;
        let mut lora_acc: i128 = 0;
        let mut rr = 0usize;
        while rr < state.config.rank {
            let prod = i128::from(state.b_weights_q824[b_row + rr]) * i128::from(latent[rr]);
            lora_acc = lora_acc
                .checked_add(prod)
                .ok_or(LoraPirError::ArithmeticOverflow)?;
            rr += 1;
        }
        let delta = lora_acc >> Q824_FRAC_BITS;
        let scaled = delta
            .checked_mul(i128::from(state.config.scale_q824))
            .ok_or(LoraPirError::ArithmeticOverflow)?
            >> Q824_FRAC_BITS;
        let total = base_acc
            .checked_add(scaled)
            .ok_or(LoraPirError::ArithmeticOverflow)?;
        out.push(i64::try_from(total).map_err(|_| LoraPirError::ArithmeticOverflow)?);
        o += 1;
    }
    Ok(out)
}

pub fn compute_l2_norm_sq_q824(vec_q824: &[i64]) -> Result<u128, LoraPirError> {
    let mut sum: u128 = 0;
    for &v in vec_q824 {
        let mag = i128::from(v).unsigned_abs();
        let sq = mag
            .checked_mul(mag)
            .ok_or(LoraPirError::ArithmeticOverflow)?;
        sum = sum
            .checked_add(sq)
            .ok_or(LoraPirError::ArithmeticOverflow)?;
    }
    Ok(sum)
}

fn isqrt_u128(n: u128) -> u128 {
    if n <= 1 {
        return n;
    }
    let mut bit = 1u128 << ((127 - n.leading_zeros()) & !1);
    let mut rem = n;
    let mut res = 0u128;
    while bit != 0 {
        let trial = res + bit;
        let take = 0u128.wrapping_sub(u128::from(rem >= trial));
        rem = rem.wrapping_sub(trial & take);
        res = (res >> 1) | (bit & take);
        bit >>= 2;
    }
    res
}

pub fn byzantine_clip_l2_q824(
    grads: &mut [i64],
    max_l2_norm_sq: u128,
) -> Result<bool, LoraPirError> {
    if max_l2_norm_sq == 0 {
        return Err(LoraPirError::ZeroMaxNorm);
    }
    let norm_sq = compute_l2_norm_sq_q824(grads)?;
    if norm_sq <= max_l2_norm_sq {
        return Ok(false);
    }
    let norm_floor = isqrt_u128(norm_sq);
    let norm_ceil = if norm_floor.saturating_mul(norm_floor) == norm_sq {
        norm_floor
    } else {
        norm_floor
            .checked_add(1)
            .ok_or(LoraPirError::ArithmeticOverflow)?
    };
    let max_norm = isqrt_u128(max_l2_norm_sq);
    for slot in grads.iter_mut() {
        let mag = i128::from(*slot).unsigned_abs();
        let scaled = mag
            .checked_mul(max_norm)
            .ok_or(LoraPirError::ArithmeticOverflow)?
            / norm_ceil;
        let mag_i64 = i64::try_from(scaled).map_err(|_| LoraPirError::ArithmeticOverflow)?;
        let neg_mask = 0i64.wrapping_sub((*slot >> 63) & 1);
        *slot = (mag_i64 ^ neg_mask).wrapping_sub(neg_mask);
    }
    Ok(true)
}

pub fn aggregate_and_apply_mpc_epoch(
    state: &mut LoraAdapterState,
    peer_share_pairs: &[(SecretSharedGradQ824, SecretSharedGradQ824)],
) -> Result<EpochAggReport, LoraPirError> {
    state.config.validate()?;
    state.verify_base_integrity()?;
    if peer_share_pairs.is_empty() {
        return Err(LoraPirError::InvalidDimension);
    }
    let digest_before = state.frozen_base_digest;
    let a_len = state.a_weights_q824.len();
    let param_len = state.total_lora_params();
    let mut acc = vec![0i128; param_len];
    let mut peers_clipped: u32 = 0;

    for (s0, s1) in peer_share_pairs {
        if s0.epoch != state.epoch || s1.epoch != state.epoch {
            return Err(LoraPirError::EpochMismatch);
        }
        let mut grad = s0.reconstruct_q824(s1)?;
        if grad.len() != param_len {
            return Err(LoraPirError::ShareLengthMismatch);
        }
        if byzantine_clip_l2_q824(&mut grad, state.config.max_l2_norm_sq_q824)? {
            peers_clipped = peers_clipped.saturating_add(1);
        }
        let mut i = 0usize;
        while i < param_len {
            acc[i] = acc[i]
                .checked_add(i128::from(grad[i]))
                .ok_or(LoraPirError::ArithmeticOverflow)?;
            i += 1;
        }
    }

    let peer_count = peer_share_pairs.len() as i128;
    let mut mean_grad = Vec::with_capacity(param_len);
    let mut i = 0usize;
    while i < param_len {
        let m = i64::try_from(acc[i] / peer_count).map_err(|_| LoraPirError::ArithmeticOverflow)?;
        mean_grad.push(m);
        i += 1;
    }
    let post_update_l2_norm_sq_q824 = compute_l2_norm_sq_q824(&mean_grad)?;

    let lr = i128::from(state.config.learning_rate_q824);
    let mut ai = 0usize;
    while ai < a_len {
        let step = i64::try_from((i128::from(mean_grad[ai]) * lr) >> Q824_FRAC_BITS)
            .map_err(|_| LoraPirError::ArithmeticOverflow)?;
        state.a_weights_q824[ai] = state.a_weights_q824[ai]
            .checked_sub(step)
            .ok_or(LoraPirError::ArithmeticOverflow)?;
        ai += 1;
    }
    let mut bi = 0usize;
    while bi < state.b_weights_q824.len() {
        let step = i64::try_from((i128::from(mean_grad[a_len + bi]) * lr) >> Q824_FRAC_BITS)
            .map_err(|_| LoraPirError::ArithmeticOverflow)?;
        state.b_weights_q824[bi] = state.b_weights_q824[bi]
            .checked_sub(step)
            .ok_or(LoraPirError::ArithmeticOverflow)?;
        bi += 1;
    }

    let completed_epoch = state.epoch;
    state.epoch = state
        .epoch
        .checked_add(1)
        .ok_or(LoraPirError::ArithmeticOverflow)?;
    state.verify_base_integrity()?;
    let preserved =
        crate::opfs_dpf_pir_rag::ct_eq_32(&state.frozen_base_digest, &digest_before);
    if !preserved {
        return Err(LoraPirError::BaseWeightDigestMismatch);
    }

    Ok(EpochAggReport {
        epoch: completed_epoch,
        peers_aggregated: peer_share_pairs.len() as u32,
        peers_clipped,
        frozen_base_digest_preserved: preserved,
        post_update_l2_norm_sq_q824,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Q824_ONE;

    fn build_sample_state() -> Result<(LoraAdapterState, Vec<Trit>), LoraPirError> {
        let in_dim = 16usize;
        let out_dim = 8usize;
        let cap = (2 * (Q824_ONE as u128)).pow(2);
        let config = LoraMpcConfig {
            in_dim,
            out_dim,
            rank: LORA_RANK,
            scale_q824: Q824_ONE / 2,
            learning_rate_q824: Q824_ONE / 4,
            max_l2_norm_sq_q824: cap,
        };
        let mut base_trits = Vec::with_capacity(out_dim * in_dim);
        let mut i = 0usize;
        while i < out_dim * in_dim {
            let t = Trit::from_digit((i % 3) as u8).map_err(|_| LoraPirError::TernaryKvFailure)?;
            base_trits.push(t);
            i += 1;
        }
        let mut init_a = Vec::with_capacity(LORA_RANK * in_dim);
        let mut ai = 0usize;
        while ai < LORA_RANK * in_dim {
            let v = ((ai % 7) as i64 - 3) * (Q824_ONE / 16);
            init_a.push(v);
            ai += 1;
        }
        let mut init_b = Vec::with_capacity(out_dim * LORA_RANK);
        let mut bi = 0usize;
        while bi < out_dim * LORA_RANK {
            let v = ((bi % 5) as i64 - 2) * (Q824_ONE / 8);
            init_b.push(v);
            bi += 1;
        }
        let state = LoraAdapterState::new(config, &base_trits, init_a, init_b)?;
        Ok((state, base_trits))
    }

    #[test]
    fn forward_matches_reference_ternary_plus_rank16_lora() -> Result<(), LoraPirError> {
        let (state, base_trits) = build_sample_state()?;
        let mut x = Vec::with_capacity(state.config.in_dim);
        let mut i = 0usize;
        while i < state.config.in_dim {
            let val = ((i as i64) - 8) * (Q824_ONE / 4) + 13_579;
            x.push(val);
            i += 1;
        }
        let got = forward_frozen_ternary_plus_lora(&state, &x)?;

        let mut latent = [0i64; LORA_RANK];
        for r in 0..LORA_RANK {
            let mut acc: i128 = 0;
            for c in 0..state.config.in_dim {
                acc += i128::from(state.a_weights_q824[r * state.config.in_dim + c])
                    * i128::from(x[c]);
            }
            latent[r] = (acc >> Q824_FRAC_BITS) as i64;
        }

        let mut expected = Vec::with_capacity(state.config.out_dim);
        for o in 0..state.config.out_dim {
            let mut base_acc: i128 = 0;
            for c in 0..state.config.in_dim {
                let w = i128::from(base_trits[o * state.config.in_dim + c].to_i8());
                base_acc += w * i128::from(x[c]);
            }
            let mut lora_acc: i128 = 0;
            for r in 0..LORA_RANK {
                lora_acc += i128::from(state.b_weights_q824[o * LORA_RANK + r])
                    * i128::from(latent[r]);
            }
            let delta = lora_acc >> Q824_FRAC_BITS;
            let scaled = (delta * i128::from(state.config.scale_q824)) >> Q824_FRAC_BITS;
            expected.push((base_acc + scaled) as i64);
        }
        assert_eq!(got, expected);

        let mut neg_x = vec![-(Q824_ONE + 7); state.config.in_dim];
        neg_x[0] = -1;
        let got_neg = forward_frozen_ternary_plus_lora(&state, &neg_x)?;
        let mut expected_neg_0: i128 = 0;
        for c in 0..state.config.in_dim {
            expected_neg_0 += i128::from(base_trits[c].to_i8()) * i128::from(neg_x[c]);
        }
        let mut l0_lat = [0i64; LORA_RANK];
        for r in 0..LORA_RANK {
            let mut acc: i128 = 0;
            for c in 0..state.config.in_dim {
                acc += i128::from(state.a_weights_q824[r * state.config.in_dim + c])
                    * i128::from(neg_x[c]);
            }
            l0_lat[r] = (acc >> Q824_FRAC_BITS) as i64;
        }
        let mut l0_acc: i128 = 0;
        for r in 0..LORA_RANK {
            l0_acc += i128::from(state.b_weights_q824[r]) * i128::from(l0_lat[r]);
        }
        let scaled0 =
            ((l0_acc >> Q824_FRAC_BITS) * i128::from(state.config.scale_q824)) >> Q824_FRAC_BITS;
        assert_eq!(got_neg[0], (expected_neg_0 + scaled0) as i64);
        Ok(())
    }

    #[test]
    fn secret_share_roundtrip_and_hiding() -> Result<(), LoraPirError> {
        let secret = [Q824_ONE, -Q824_ONE * 3, 0, i64::MAX, i64::MIN, 42, -99, 777];
        let (s0, s1) = SecretSharedGradQ824::split_secret_q824(
            &secret,
            5,
            [0x1234_5678, 0x9ABC_DEF0, 0x0F1E_2D3C, 0x4B5A_6978],
        );
        assert_ne!(s0.values, secret);
        assert_ne!(s1.values, secret);
        assert_eq!(s0.reconstruct_q824(&s1)?, secret);
        assert_eq!(s1.reconstruct_q824(&s0)?, secret);
        assert_eq!(s0.reconstruct_q824(&s0), Err(LoraPirError::InvalidPartyId));

        let mut wrong_epoch = s1.clone();
        wrong_epoch.epoch = 6;
        assert_eq!(
            s0.reconstruct_q824(&wrong_epoch),
            Err(LoraPirError::EpochMismatch)
        );
        Ok(())
    }

    #[test]
    fn byzantine_clip_enforces_exact_l2_bound() -> Result<(), LoraPirError> {
        let max_sq = (Q824_ONE as u128).pow(2);
        let mut benign = [Q824_ONE / 4, -Q824_ONE / 4, Q824_ONE / 4, 0];
        assert!(!byzantine_clip_l2_q824(&mut benign, max_sq)?);

        let mut outlier = [Q824_ONE * 20, -Q824_ONE * 15, Q824_ONE * 10, Q824_ONE * 5];
        assert!(byzantine_clip_l2_q824(&mut outlier, max_sq)?);
        let clipped_norm = compute_l2_norm_sq_q824(&outlier)?;
        assert!(clipped_norm <= max_sq);
        assert!(clipped_norm > 0);
        assert!(outlier[0] > 0 && outlier[1] < 0);

        let mut extreme = [i64::MIN, Q824_ONE];
        assert!(byzantine_clip_l2_q824(&mut extreme, max_sq)?);
        assert!(compute_l2_norm_sq_q824(&extreme)? <= max_sq);
        assert_eq!(
            byzantine_clip_l2_q824(&mut benign, 0),
            Err(LoraPirError::ZeroMaxNorm)
        );
        Ok(())
    }

    #[test]
    fn aggregate_epoch_preserves_frozen_base_and_clips_byzantine() -> Result<(), LoraPirError> {
        let (mut state, _) = build_sample_state()?;
        let digest_before = state.frozen_base_digest;
        let base_lut_before = state.frozen_base_lut.clone();
        let a_before = state.a_weights_q824.clone();
        let param_len = state.total_lora_params();

        let p0 = vec![Q824_ONE / 16; param_len];
        let mut p1 = vec![0i64; param_len];
        p1[0] = Q824_ONE / 8;
        let mut byz = vec![0i64; param_len];
        byz[0] = Q824_ONE * 500;
        byz[1] = -Q824_ONE * 400;

        let pair0 = SecretSharedGradQ824::split_secret_q824(&p0, 0, [1, 2, 3, 4]);
        let pair1 = SecretSharedGradQ824::split_secret_q824(&p1, 0, [5, 6, 7, 8]);
        let pair_byz = SecretSharedGradQ824::split_secret_q824(&byz, 0, [9, 10, 11, 12]);

        let report = aggregate_and_apply_mpc_epoch(&mut state, &[pair0, pair1, pair_byz])?;
        assert_eq!(report.epoch, 0);
        assert_eq!(report.peers_aggregated, 3);
        assert_eq!(report.peers_clipped, 1);
        assert!(report.frozen_base_digest_preserved);
        assert!(report.post_update_l2_norm_sq_q824 <= state.config.max_l2_norm_sq_q824);
        assert_eq!(state.epoch, 1);
        assert_eq!(state.frozen_base_digest, digest_before);
        assert_eq!(state.frozen_base_lut, base_lut_before);
        assert_ne!(state.a_weights_q824, a_before);

        state.frozen_base_lut[0] ^= 1;
        assert_eq!(
            state.verify_base_integrity(),
            Err(LoraPirError::BaseWeightDigestMismatch)
        );

        let (mut short_a, _) = build_sample_state()?;
        short_a.a_weights_q824.pop();
        let x = vec![Q824_ONE / 8; short_a.config.in_dim];
        assert_eq!(
            forward_frozen_ternary_plus_lora(&short_a, &x),
            Err(LoraPirError::InvalidDimension)
        );
        Ok(())
    }

    fn splitmix64(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[test]
    fn prop_byzantine_l2_clip_monotonicity_and_i64_extremes() -> Result<(), LoraPirError> {
        let mut rng = 0xB72A_1234_5678_90EFu64;
        for _ in 0..500 {
            let len = ((splitmix64(&mut rng) as usize) % 16) + 1;
            let mut grads = Vec::with_capacity(len);
            for _ in 0..len {
                let raw = (splitmix64(&mut rng) as i64) % (Q824_ONE * 64);
                grads.push(raw);
            }
            let cap_root = (splitmix64(&mut rng) % (Q824_ONE as u64 * 16)) + 1;
            let max_sq = u128::from(cap_root) * u128::from(cap_root);
            let before_sq = compute_l2_norm_sq_q824(&grads)?;
            let orig = grads.clone();
            let clipped = byzantine_clip_l2_q824(&mut grads, max_sq)?;
            let after_sq = compute_l2_norm_sq_q824(&grads)?;
            assert!(after_sq <= max_sq);
            assert!(after_sq <= before_sq);
            if !clipped {
                assert_eq!(grads, orig);
            } else {
                assert!(before_sq > max_sq);
                for (&o, &c) in orig.iter().zip(grads.iter()) {
                    if o >= 0 {
                        assert!(c >= 0 && c <= o);
                    } else {
                        assert!(c <= 0 && c >= o);
                    }
                }
            }
        }
        let mut zeros = [0i64; 8];
        assert!(!byzantine_clip_l2_q824(&mut zeros, 1)?);
        let mut ovf = [i64::MIN; 5];
        assert_eq!(byzantine_clip_l2_q824(&mut ovf, 100), Err(LoraPirError::ArithmeticOverflow));
        Ok(())
    }

    #[test]
    fn prop_byzantine_l2_clip_i32_max_min_saturation_and_direction() -> Result<(), LoraPirError> {
        let caps = [1u128, (Q824_ONE as u128).pow(2), (i32::MAX as u128).pow(2)];
        for &len in &[1usize, 4, 16, 64] {
            for &cap in &caps {
                let mut grads = Vec::with_capacity(len);
                for i in 0..len {
                    grads.push(if (i & 1) == 0 {
                        i64::from(i32::MAX)
                    } else {
                        i64::from(i32::MIN)
                    });
                }
                let before = compute_l2_norm_sq_q824(&grads)?;
                let clipped = byzantine_clip_l2_q824(&mut grads, cap)?;
                let after = compute_l2_norm_sq_q824(&grads)?;
                assert!(after <= cap && after <= before);
                assert_eq!(clipped, before > cap);
                for (i, &v) in grads.iter().enumerate() {
                    if (i & 1) == 0 {
                        assert!(v >= 0);
                    } else {
                        assert!(v <= 0);
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn prop_secret_share_mpc_epoch_multi_round_adversarial() -> Result<(), LoraPirError> {
        let (mut state, _) = build_sample_state()?;
        let digest_init = state.frozen_base_digest;
        let param_len = state.total_lora_params();
        for epoch in 0..10u64 {
            let honest = vec![Q824_ONE / 32; param_len];
            let mut byz_hi = vec![i64::from(i32::MAX); param_len];
            byz_hi[0] = i64::from(i32::MIN);
            let p0 = SecretSharedGradQ824::split_secret_q824(&honest, epoch, [epoch as u32, 1, 2, 3]);
            let p1 = SecretSharedGradQ824::split_secret_q824(&byz_hi, epoch, [epoch as u32, 4, 5, 6]);
            let rep = aggregate_and_apply_mpc_epoch(&mut state, &[p0, p1])?;
            assert_eq!(rep.epoch, epoch);
            assert!(rep.frozen_base_digest_preserved);
            assert!(rep.peers_clipped >= 1);
            assert!(rep.post_update_l2_norm_sq_q824 <= state.config.max_l2_norm_sq_q824);
            assert_eq!(state.frozen_base_digest, digest_init);
        }
        assert_eq!(state.epoch, 10);
        Ok(())
    }
}
