use pm_mpc_fss::dcf_comparison_tree::{
    DCF_DOMAIN_SIZE, DcfKey, P61, blake3_xof64, dcf_eval, dcf_gen, fp61_add, fp61_mul, fp61_sub,
};
use pm_opfs_dag::blake3_arity64_dag::blake3_hash_256;

use crate::{LoraPirError, PIR_MAX_SHARDS, PIR_VECTOR_DIM};

pub const PIR_DIGEST_U32_WORDS: usize = 8;

const SHARD_DIGEST_TAG: &[u8] = b"PM-OPFS-PIR-SHRD";
const SEED_TAG_LT_NEXT: u32 = 0x5049_5201;
const SEED_TAG_LT_CURR: u32 = 0x5049_5202;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpfsRagShard {
    pub shard_id: u32,
    pub digest: [u8; 32],
    pub values: [u64; PIR_VECTOR_DIM],
}

#[inline]
pub fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    let mut i = 0usize;
    while i < 32 {
        diff |= a[i] ^ b[i];
        i += 1;
    }
    core::hint::black_box(diff) == 0
}

impl OpfsRagShard {
    pub fn compute_digest(shard_id: u32, values: &[u64; PIR_VECTOR_DIM]) -> [u8; 32] {
        let mut buf = [0u8; 16 + 4 + PIR_VECTOR_DIM * 8];
        buf[0..16].copy_from_slice(SHARD_DIGEST_TAG);
        buf[16..20].copy_from_slice(&shard_id.to_le_bytes());
        let mut i = 0usize;
        while i < PIR_VECTOR_DIM {
            let base = 20 + i * 8;
            buf[base..base + 8].copy_from_slice(&values[i].to_le_bytes());
            i += 1;
        }
        blake3_hash_256(&buf)
    }

    pub fn new(shard_id: u32, values: [u64; PIR_VECTOR_DIM]) -> Result<Self, LoraPirError> {
        for &v in &values {
            if v >= P61 {
                return Err(LoraPirError::NonCanonicalFieldElement);
            }
        }
        let digest = Self::compute_digest(shard_id, &values);
        Ok(Self {
            shard_id,
            digest,
            values,
        })
    }

    pub fn verify_digest(&self) -> Result<(), LoraPirError> {
        for &v in &self.values {
            if v >= P61 {
                return Err(LoraPirError::NonCanonicalFieldElement);
            }
        }
        if !ct_eq_32(&Self::compute_digest(self.shard_id, &self.values), &self.digest) {
            return Err(LoraPirError::VerificationFailed);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DpfPointKey {
    pub party: u8,
    pub num_shards: u16,
    pub dcf_lt_next: DcfKey,
    pub dcf_lt_curr: DcfKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PirQueryPair {
    pub key0: DpfPointKey,
    pub key1: DpfPointKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PirResponseShare {
    pub party: u8,
    pub num_shards_scanned: u32,
    pub vector_acc: [u64; PIR_VECTOR_DIM],
    pub digest_acc: [u64; PIR_DIGEST_U32_WORDS],
    pub shard_id_acc: u64,
}

fn derive_dcf_seed(seed: [u32; 4], tag: u32) -> [u32; 4] {
    let mut block = [0u32; 16];
    block[0] = seed[0];
    block[1] = seed[1];
    block[2] = seed[2];
    block[3] = seed[3];
    block[4] = tag;
    let w = blake3_xof64(block, tag, 20);
    [w[0], w[1], w[2], w[3]]
}

pub fn generate_dpf_pir_query(
    target_idx: u16,
    num_shards: u16,
    seed0: [u32; 4],
    seed1: [u32; 4],
) -> Result<PirQueryPair, LoraPirError> {
    if num_shards == 0 || usize::from(num_shards) > PIR_MAX_SHARDS {
        return Err(LoraPirError::InvalidShardCount);
    }
    if target_idx >= num_shards {
        return Err(LoraPirError::ShardIndexOutOfBounds);
    }
    let next_alpha = target_idx
        .checked_add(1)
        .ok_or(LoraPirError::DomainOutOfRange)?;
    if next_alpha >= DCF_DOMAIN_SIZE {
        return Err(LoraPirError::DomainOutOfRange);
    }

    let (next0, next1) = dcf_gen(
        next_alpha,
        1,
        derive_dcf_seed(seed0, SEED_TAG_LT_NEXT),
        derive_dcf_seed(seed1, SEED_TAG_LT_NEXT),
    )
    .map_err(|_| LoraPirError::MpcFssFailure)?;
    let (curr0, curr1) = dcf_gen(
        target_idx,
        1,
        derive_dcf_seed(seed0, SEED_TAG_LT_CURR),
        derive_dcf_seed(seed1, SEED_TAG_LT_CURR),
    )
    .map_err(|_| LoraPirError::MpcFssFailure)?;

    Ok(PirQueryPair {
        key0: DpfPointKey {
            party: 0,
            num_shards,
            dcf_lt_next: next0,
            dcf_lt_curr: curr0,
        },
        key1: DpfPointKey {
            party: 1,
            num_shards,
            dcf_lt_next: next1,
            dcf_lt_curr: curr1,
        },
    })
}

pub fn eval_dpf_point_share(key: &DpfPointKey, x: u16) -> Result<u64, LoraPirError> {
    if key.party > 1 {
        return Err(LoraPirError::InvalidPartyId);
    }
    if key.num_shards == 0 || usize::from(key.num_shards) > PIR_MAX_SHARDS {
        return Err(LoraPirError::InvalidShardCount);
    }
    if x >= key.num_shards {
        return Err(LoraPirError::ShardIndexOutOfBounds);
    }
    let lt_next = dcf_eval(&key.dcf_lt_next, x).map_err(|_| LoraPirError::MpcFssFailure)?;
    let lt_curr = dcf_eval(&key.dcf_lt_curr, x).map_err(|_| LoraPirError::MpcFssFailure)?;
    Ok(fp61_sub(lt_next, lt_curr))
}

pub fn eval_opfs_pir_shard_bank(
    key: &DpfPointKey,
    shards: &[OpfsRagShard],
) -> Result<PirResponseShare, LoraPirError> {
    if key.party > 1 {
        return Err(LoraPirError::InvalidPartyId);
    }
    if shards.is_empty()
        || shards.len() > PIR_MAX_SHARDS
        || shards.len() != usize::from(key.num_shards)
    {
        return Err(LoraPirError::InvalidShardCount);
    }

    let mut vector_acc = [0u64; PIR_VECTOR_DIM];
    let mut digest_acc = [0u64; PIR_DIGEST_U32_WORDS];
    let mut shard_id_acc = 0u64;

    let mut idx = 0usize;
    while idx < shards.len() {
        let shard = &shards[idx];
        let w = eval_dpf_point_share(key, idx as u16)?;
        let mut d = 0usize;
        while d < PIR_VECTOR_DIM {
            let val = shard.values[d];
            if val >= P61 {
                return Err(LoraPirError::NonCanonicalFieldElement);
            }
            vector_acc[d] = fp61_add(vector_acc[d], fp61_mul(w, val));
            d += 1;
        }
        let mut j = 0usize;
        while j < PIR_DIGEST_U32_WORDS {
            let base = j * 4;
            let word = u64::from(u32::from_le_bytes([
                shard.digest[base],
                shard.digest[base + 1],
                shard.digest[base + 2],
                shard.digest[base + 3],
            ]));
            digest_acc[j] = fp61_add(digest_acc[j], fp61_mul(w, word));
            j += 1;
        }
        shard_id_acc = fp61_add(shard_id_acc, fp61_mul(w, u64::from(shard.shard_id)));
        idx += 1;
    }

    Ok(PirResponseShare {
        party: key.party,
        num_shards_scanned: shards.len() as u32,
        vector_acc,
        digest_acc,
        shard_id_acc,
    })
}

pub fn combine_pir_responses(
    r0: &PirResponseShare,
    r1: &PirResponseShare,
) -> Result<OpfsRagShard, LoraPirError> {
    if r0.party > 1 || r1.party > 1 || r0.party == r1.party {
        return Err(LoraPirError::InvalidPartyId);
    }
    if r0.num_shards_scanned == 0 || r0.num_shards_scanned != r1.num_shards_scanned {
        return Err(LoraPirError::InvalidShardCount);
    }

    let mut values = [0u64; PIR_VECTOR_DIM];
    let mut d = 0usize;
    while d < PIR_VECTOR_DIM {
        if r0.vector_acc[d] >= P61 || r1.vector_acc[d] >= P61 {
            return Err(LoraPirError::NonCanonicalFieldElement);
        }
        values[d] = fp61_add(r0.vector_acc[d], r1.vector_acc[d]);
        d += 1;
    }

    let mut digest = [0u8; 32];
    let mut j = 0usize;
    while j < PIR_DIGEST_U32_WORDS {
        if r0.digest_acc[j] >= P61 || r1.digest_acc[j] >= P61 {
            return Err(LoraPirError::NonCanonicalFieldElement);
        }
        let word_u64 = fp61_add(r0.digest_acc[j], r1.digest_acc[j]);
        if word_u64 > u64::from(u32::MAX) {
            return Err(LoraPirError::VerificationFailed);
        }
        let base = j * 4;
        digest[base..base + 4].copy_from_slice(&(word_u64 as u32).to_le_bytes());
        j += 1;
    }

    if r0.shard_id_acc >= P61 || r1.shard_id_acc >= P61 {
        return Err(LoraPirError::NonCanonicalFieldElement);
    }
    let shard_id_u64 = fp61_add(r0.shard_id_acc, r1.shard_id_acc);
    if shard_id_u64 > u64::from(u32::MAX) {
        return Err(LoraPirError::VerificationFailed);
    }

    let shard = OpfsRagShard {
        shard_id: shard_id_u64 as u32,
        digest,
        values,
    };
    shard.verify_digest()?;
    Ok(shard)
}

pub fn confidential_rag_dot_score(
    query_vec: &[u64; PIR_VECTOR_DIM],
    shard_vec: &[u64; PIR_VECTOR_DIM],
) -> Result<u64, LoraPirError> {
    let mut acc = 0u64;
    let mut d = 0usize;
    while d < PIR_VECTOR_DIM {
        if query_vec[d] >= P61 || shard_vec[d] >= P61 {
            return Err(LoraPirError::NonCanonicalFieldElement);
        }
        acc = fp61_add(acc, fp61_mul(query_vec[d], shard_vec[d]));
        d += 1;
    }
    Ok(acc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    fn build_shard_bank(count: usize) -> Result<Vec<OpfsRagShard>, LoraPirError> {
        let mut bank = Vec::with_capacity(count);
        let mut i = 0usize;
        while i < count {
            let mut vals = [0u64; PIR_VECTOR_DIM];
            let mut d = 0usize;
            while d < PIR_VECTOR_DIM {
                vals[d] = ((i as u64) * 1_009 + (d as u64) * 31 + 7) % P61;
                d += 1;
            }
            bank.push(OpfsRagShard::new(10_000 + i as u32, vals)?);
            i += 1;
        }
        Ok(bank)
    }

    #[test]
    fn exact_2server_dpf_pir_recovery_and_hiding() -> Result<(), LoraPirError> {
        let num_shards = PIR_MAX_SHARDS as u16;
        let bank = build_shard_bank(PIR_MAX_SHARDS)?;
        let seed0 = [0x0102_0304, 0x0506_0708, 0x090A_0B0C, 0x0D0E_0F10];
        let seed1 = [0xF1E2_D3C4, 0xB5A6_9788, 0x796A_5B4C, 0x3D2E_1F00];

        let mut query_vec = [0u64; PIR_VECTOR_DIM];
        for (d, slot) in query_vec.iter_mut().enumerate() {
            *slot = (d as u64) * 13 + 3;
        }

        for &target in &[0u16, 1, 17, 32, 62, 63] {
            let pair = generate_dpf_pir_query(target, num_shards, seed0, seed1)?;
            for x in 0..num_shards {
                let s0 = eval_dpf_point_share(&pair.key0, x)?;
                let s1 = eval_dpf_point_share(&pair.key1, x)?;
                let recon = fp61_add(s0, s1);
                let expected = if x == target { 1 } else { 0 };
                assert_eq!(recon, expected);
                if x == target {
                    assert_ne!(s0, 0);
                    assert_ne!(s0, 1);
                    assert_ne!(s1, 0);
                    assert_ne!(s1, 1);
                }
            }

            let resp0 = eval_opfs_pir_shard_bank(&pair.key0, &bank)?;
            let resp1 = eval_opfs_pir_shard_bank(&pair.key1, &bank)?;
            assert_eq!(resp0.num_shards_scanned, num_shards as u32);
            assert_eq!(resp1.num_shards_scanned, num_shards as u32);

            let recovered = combine_pir_responses(&resp0, &resp1)?;
            assert_eq!(recovered, bank[usize::from(target)]);

            let dot_direct = confidential_rag_dot_score(&query_vec, &recovered.values)?;
            let dot0 = confidential_rag_dot_score(&query_vec, &resp0.vector_acc)?;
            let dot1 = confidential_rag_dot_score(&query_vec, &resp1.vector_acc)?;
            assert_eq!(fp61_add(dot0, dot1), dot_direct);
        }

        let pair = generate_dpf_pir_query(5, num_shards, seed0, seed1)?;
        let resp0 = eval_opfs_pir_shard_bank(&pair.key0, &bank)?;
        let mut resp1 = eval_opfs_pir_shard_bank(&pair.key1, &bank)?;
        resp1.vector_acc[0] = fp61_add(resp1.vector_acc[0], 1);
        assert_eq!(
            combine_pir_responses(&resp0, &resp1),
            Err(LoraPirError::VerificationFailed)
        );
        Ok(())
    }

    #[test]
    fn dpf_pir_rejects_oob_and_invalid_shard_counts() -> Result<(), LoraPirError> {
        let s0 = [1u32; 4];
        let s1 = [2u32; 4];
        assert_eq!(
            generate_dpf_pir_query(0, 0, s0, s1),
            Err(LoraPirError::InvalidShardCount)
        );
        assert_eq!(
            generate_dpf_pir_query(0, (PIR_MAX_SHARDS + 1) as u16, s0, s1),
            Err(LoraPirError::InvalidShardCount)
        );
        assert_eq!(
            generate_dpf_pir_query(8, 8, s0, s1),
            Err(LoraPirError::ShardIndexOutOfBounds)
        );

        let pair = generate_dpf_pir_query(2, 8, s0, s1)?;
        assert_eq!(
            eval_dpf_point_share(&pair.key0, 8),
            Err(LoraPirError::ShardIndexOutOfBounds)
        );
        let bank_wrong = build_shard_bank(4)?;
        assert_eq!(
            eval_opfs_pir_shard_bank(&pair.key0, &bank_wrong),
            Err(LoraPirError::InvalidShardCount)
        );
        assert_eq!(
            OpfsRagShard::new(1, [P61; PIR_VECTOR_DIM]),
            Err(LoraPirError::NonCanonicalFieldElement)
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
    fn prop_dpf_full_domain_boundaries_0_n_minus_1_and_random_targets() -> Result<(), LoraPirError> {
        let num_shards = PIR_MAX_SHARDS as u16;
        let bank = build_shard_bank(PIR_MAX_SHARDS)?;
        let mut rng = 0xD9F0_0064_1234_5678u64;
        let mut targets = alloc::vec![0u16, 1, num_shards - 2, num_shards - 1];
        for _ in 0..8 {
            targets.push((splitmix64(&mut rng) % u64::from(num_shards)) as u16);
        }
        for target in targets {
            let s0 = [splitmix64(&mut rng) as u32, splitmix64(&mut rng) as u32, splitmix64(&mut rng) as u32, splitmix64(&mut rng) as u32];
            let s1 = [splitmix64(&mut rng) as u32, splitmix64(&mut rng) as u32, splitmix64(&mut rng) as u32, splitmix64(&mut rng) as u32];
            let pair = generate_dpf_pir_query(target, num_shards, s0, s1)?;
            for x in 0..num_shards {
                let w0 = eval_dpf_point_share(&pair.key0, x)?;
                let w1 = eval_dpf_point_share(&pair.key1, x)?;
                assert!(w0 < P61 && w1 < P61);
                let recon = fp61_add(w0, w1);
                assert_eq!(recon, if x == target { 1 } else { 0 });
            }
            let r0 = eval_opfs_pir_shard_bank(&pair.key0, &bank)?;
            let r1 = eval_opfs_pir_shard_bank(&pair.key1, &bank)?;
            assert_eq!(combine_pir_responses(&r0, &r1)?, bank[usize::from(target)]);
        }
        Ok(())
    }

    #[test]
    fn prop_dpf_single_shard_and_corrupt_response_rejection() -> Result<(), LoraPirError> {
        let bank = build_shard_bank(1)?;
        let pair = generate_dpf_pir_query(0, 1, [11; 4], [22; 4])?;
        let r0 = eval_opfs_pir_shard_bank(&pair.key0, &bank)?;
        let r1 = eval_opfs_pir_shard_bank(&pair.key1, &bank)?;
        assert_eq!(combine_pir_responses(&r0, &r1)?, bank[0]);

        let mut bad_party = r1;
        bad_party.party = 0;
        assert_eq!(combine_pir_responses(&r0, &bad_party), Err(LoraPirError::InvalidPartyId));

        let mut bad_noncan = r1;
        bad_noncan.vector_acc[0] = P61;
        assert_eq!(
            combine_pir_responses(&r0, &bad_noncan),
            Err(LoraPirError::NonCanonicalFieldElement)
        );

        let mut bad_id = r1;
        bad_id.shard_id_acc = fp61_add(bad_id.shard_id_acc, 1);
        assert_eq!(combine_pir_responses(&r0, &bad_id), Err(LoraPirError::VerificationFailed));

        let mut bad_dig = r1;
        bad_dig.digest_acc[0] = fp61_add(bad_dig.digest_acc[0], 1);
        assert_eq!(combine_pir_responses(&r0, &bad_dig), Err(LoraPirError::VerificationFailed));
        Ok(())
    }
}
