use alloc::vec::Vec;

pub const Q824_ONE: u32 = 1 << 24;
pub const MAX_SPEC_DRAFT_K: usize = 8;

const PHILOX_MUL_A: u32 = 0xD251_1F53;
const PHILOX_MUL_B: u32 = 0xCD9E_8D57;
const PHILOX_WEYL_0: u32 = 0x9E37_79B9;
const PHILOX_WEYL_1: u32 = 0xBB67_AE85;

pub const fn philox_uniform_q824(seed: u64, step: u64) -> u32 {
    let mut c = [step as u32, (step >> 32) as u32, 0x5350_4543, 0];
    let mut k = [seed as u32, (seed >> 32) as u32];
    let mut r = 0usize;
    while r < 10 {
        let p0 = (PHILOX_MUL_A as u64) * (c[0] as u64);
        let p1 = (PHILOX_MUL_B as u64) * (c[2] as u64);
        c = [
            ((p1 >> 32) as u32) ^ c[1] ^ k[0],
            p1 as u32,
            ((p0 >> 32) as u32) ^ c[3] ^ k[1],
            p0 as u32,
        ];
        k[0] = k[0].wrapping_add(PHILOX_WEYL_0);
        k[1] = k[1].wrapping_add(PHILOX_WEYL_1);
        r += 1;
    }
    c[0] & (Q824_ONE - 1)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecDecodeOutcome {
    pub committed_tokens: Vec<u32>,
    pub accepted_draft_count: usize,
    pub used_fallback_target: bool,
}

fn sample_from_unnormalized_q824(weights: &[u32], u_q824: u32) -> u32 {
    let mut total = 0u64;
    for &w in weights.iter() {
        total += w as u64;
    }
    if total == 0 {
        return 0;
    }
    let threshold = (total * (u_q824 as u64)) >> 24;
    let mut acc = 0u64;
    for (idx, &w) in weights.iter().enumerate() {
        acc += w as u64;
        if acc > threshold {
            return idx as u32;
        }
    }
    (weights.len() - 1) as u32
}

pub fn verify_speculative_draft_batch(
    draft_tokens: &[u32],
    draft_probs_q824: &[Vec<u32>],
    target_probs_q824: &[Vec<u32>],
    seed: u64,
    step_base: u64,
) -> Option<SpecDecodeOutcome> {
    let k = draft_tokens.len();
    if k == 0 || k > MAX_SPEC_DRAFT_K || draft_probs_q824.len() != k || target_probs_q824.len() != k + 1 {
        return None;
    }
    let mut committed = Vec::with_capacity(k + 1);
    let mut accepted = 0usize;

    for pos in 0..k {
        let tok = draft_tokens[pos] as usize;
        let q_dist = &draft_probs_q824[pos];
        let p_dist = &target_probs_q824[pos];
        if q_dist.len() != p_dist.len() || tok >= p_dist.len() {
            return None;
        }
        let q_val = q_dist[tok] as u64;
        let p_val = p_dist[tok] as u64;
        let u = philox_uniform_q824(seed, step_base + (pos as u64)) as u64;
        let accept = if p_val >= q_val {
            true
        } else if q_val == 0 {
            false
        } else {
            u * q_val < p_val * (Q824_ONE as u64)
        };
        if accept {
            committed.push(draft_tokens[pos]);
            accepted += 1;
        } else {
            let mut residual = Vec::with_capacity(p_dist.len());
            for i in 0..p_dist.len() {
                residual.push(p_dist[i].saturating_sub(q_dist[i]));
            }
            let u_res = philox_uniform_q824(seed ^ 0xA5A5_5A5A, step_base + (pos as u64));
            let corr_tok = sample_from_unnormalized_q824(&residual, u_res);
            committed.push(corr_tok);
            return Some(SpecDecodeOutcome {
                committed_tokens: committed,
                accepted_draft_count: accepted,
                used_fallback_target: false,
            });
        }
    }

    let u_bonus = philox_uniform_q824(seed ^ 0x5A5A_A5A5, step_base + (k as u64));
    let bonus_tok = sample_from_unnormalized_q824(&target_probs_q824[k], u_bonus);
    committed.push(bonus_tok);
    Some(SpecDecodeOutcome {
        committed_tokens: committed,
        accepted_draft_count: accepted,
        used_fallback_target: false,
    })
}

pub fn churn_fallback_single_target_step(
    target_dist_q824: &[u32],
    seed: u64,
    step: u64,
) -> Option<SpecDecodeOutcome> {
    if target_dist_q824.is_empty() {
        return None;
    }
    let u = philox_uniform_q824(seed, step);
    let tok = sample_from_unnormalized_q824(target_dist_q824, u);
    Some(SpecDecodeOutcome {
        committed_tokens: alloc::vec![tok],
        accepted_draft_count: 0,
        used_fallback_target: true,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KvPrefixRouteEntry {
    pub prefix_tokens: Vec<u32>,
    pub peer_id: [u8; 32],
    pub kv_block_hash: [u8; 32],
    pub slab_handle: u32,
}

#[derive(Clone, Debug, Default)]
pub struct RadixKvRouter {
    pub entries: Vec<KvPrefixRouteEntry>,
}

impl RadixKvRouter {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn insert_prefix(&mut self, entry: KvPrefixRouteEntry) {
        for existing in self.entries.iter_mut() {
            if existing.prefix_tokens == entry.prefix_tokens {
                *existing = entry;
                return;
            }
        }
        self.entries.push(entry);
    }

    pub fn longest_prefix_match(&self, prompt_tokens: &[u32]) -> Option<(usize, &KvPrefixRouteEntry)> {
        let mut best_len = 0usize;
        let mut best_entry: Option<&KvPrefixRouteEntry> = None;
        for entry in self.entries.iter() {
            let plen = entry.prefix_tokens.len();
            if plen > best_len && plen <= prompt_tokens.len() && prompt_tokens[..plen] == entry.prefix_tokens[..] {
                best_len = plen;
                best_entry = Some(entry);
            }
        }
        best_entry.map(|e| (best_len, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn speculative_verify_accepts_identical_target_and_radix_matches_longest_prefix() {
        let dist = vec![Q824_ONE / 2, Q824_ONE / 4, Q824_ONE / 8, Q824_ONE / 8];
        let draft = [0u32, 1, 0, 2];
        let draft_probs = vec![dist.clone(), dist.clone(), dist.clone(), dist.clone()];
        let target_probs = vec![dist.clone(), dist.clone(), dist.clone(), dist.clone(), dist];

        let Some(out) = verify_speculative_draft_batch(&draft, &draft_probs, &target_probs, 42, 0) else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert_eq!(out.accepted_draft_count, 4);
        assert_eq!(out.committed_tokens.len(), 5);
        assert_eq!(&out.committed_tokens[..4], &draft);

        let mut router = RadixKvRouter::new();
        router.insert_prefix(KvPrefixRouteEntry {
            prefix_tokens: vec![1, 2, 3],
            peer_id: [1u8; 32],
            kv_block_hash: [0x11; 32],
            slab_handle: 1,
        });
        router.insert_prefix(KvPrefixRouteEntry {
            prefix_tokens: vec![1, 2, 3, 4, 5],
            peer_id: [2u8; 32],
            kv_block_hash: [0x22; 32],
            slab_handle: 2,
        });
        let Some((matched_len, route)) = router.longest_prefix_match(&[1, 2, 3, 4, 5, 9, 10]) else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert_eq!(matched_len, 5);
        assert_eq!(route.slab_handle, 2);
    }
}