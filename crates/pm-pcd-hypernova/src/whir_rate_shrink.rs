use alloc::vec;
use alloc::vec::Vec;

use crate::dedup_merkle::{
    CompressedCoset3, DedupMerkleMultiProof, DedupMerkleTree, verify_multi_dedup,
    whir_next_coset_target,
};
use crate::{
    Fp61, Fp61Ext2, INV4_FP61, MAX_PROOF_BYTES_N256, MAX_PROOF_BYTES_N1024, N_COMPAT, N_PCD,
    NU_COMPAT, NU_PCD, POW_GRINDING_BITS_PROD, PcdError, WHIR_FINAL_POLY_COEFFS, WHIR_R0_COSETS,
    WHIR_R0_DOMAIN, WHIR_R0_HEIGHT, WHIR_R0_QUERIES, WHIR_R1_COSETS, WHIR_R1_DOMAIN,
    WHIR_R1_HEIGHT, WHIR_R1_QUERIES, WHIR_R2_COSETS, WHIR_R2_DOMAIN, WHIR_R2_HEIGHT,
    WHIR_R2_QUERIES, blake3_hash_32, blake3_hash_coset4, digest_to_ext2, grind_pow_nonce,
    verify_pow_nonce,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct WhirRoundSpec {
    pub domain_size: usize,
    pub num_cosets: usize,
    pub tree_height: u8,
    pub num_queries: usize,
    pub inv_rate: usize,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct WhirConfig {
    pub nu: usize,
    pub pow_bits: u8,
    pub num_rounds: usize,
    pub rounds: [WhirRoundSpec; 3],
}

impl WhirConfig {
    pub const PRODUCTION_N1024: Self = Self {
        nu: NU_PCD,
        pow_bits: POW_GRINDING_BITS_PROD,
        num_rounds: 3,
        rounds: [
            WhirRoundSpec {
                domain_size: WHIR_R0_DOMAIN,
                num_cosets: WHIR_R0_COSETS,
                tree_height: WHIR_R0_HEIGHT,
                num_queries: WHIR_R0_QUERIES,
                inv_rate: 16,
            },
            WhirRoundSpec {
                domain_size: WHIR_R1_DOMAIN,
                num_cosets: WHIR_R1_COSETS,
                tree_height: WHIR_R1_HEIGHT,
                num_queries: WHIR_R1_QUERIES,
                inv_rate: 32,
            },
            WhirRoundSpec {
                domain_size: WHIR_R2_DOMAIN,
                num_cosets: WHIR_R2_COSETS,
                tree_height: WHIR_R2_HEIGHT,
                num_queries: WHIR_R2_QUERIES,
                inv_rate: 64,
            },
        ],
    };

    pub const COMPAT_N256: Self = Self {
        nu: NU_COMPAT,
        pow_bits: POW_GRINDING_BITS_PROD,
        num_rounds: 2,
        rounds: [
            WhirRoundSpec {
                domain_size: 4_096,
                num_cosets: 1_024,
                tree_height: 10,
                num_queries: WHIR_R0_QUERIES,
                inv_rate: 16,
            },
            WhirRoundSpec {
                domain_size: 2_048,
                num_cosets: 512,
                tree_height: 9,
                num_queries: WHIR_R1_QUERIES,
                inv_rate: 32,
            },
            WhirRoundSpec {
                domain_size: 0,
                num_cosets: 0,
                tree_height: 0,
                num_queries: 0,
                inv_rate: 0,
            },
        ],
    };

    pub const fn for_testing(nu: usize, pow_bits: u8) -> Result<Self, PcdError> {
        if nu == NU_PCD {
            let mut cfg = Self::PRODUCTION_N1024;
            cfg.pow_bits = pow_bits;
            Ok(cfg)
        } else if nu == NU_COMPAT {
            let mut cfg = Self::COMPAT_N256;
            cfg.pow_bits = pow_bits;
            Ok(cfg)
        } else {
            Err(PcdError::InvalidNuParameter)
        }
    }

    pub const fn max_proof_bytes(&self) -> usize {
        if self.nu == NU_PCD {
            MAX_PROOF_BYTES_N1024
        } else {
            MAX_PROOF_BYTES_N256
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WhirRateShrinkProof {
    pub nu: usize,
    pub pow_bits: u8,
    pub roots: Vec<[u8; 32]>,
    pub pow_nonces: Vec<u64>,
    pub round0_cosets: Vec<[Fp61Ext2; 4]>,
    pub compressed_rounds: Vec<Vec<CompressedCoset3>>,
    pub merkle_proofs: Vec<DedupMerkleMultiProof>,
    pub final_poly: [Fp61Ext2; WHIR_FINAL_POLY_COEFFS],
}

impl WhirRateShrinkProof {
    pub fn total_merkle_hashes(&self) -> usize {
        let mut total = 0usize;
        let mut i = 0usize;
        while i < self.merkle_proofs.len() {
            total += self.merkle_proofs[i].sibling_hashes.len();
            i += 1;
        }
        total
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, PcdError> {
        let num_rounds = self.roots.len();
        if !(2..=3).contains(&num_rounds)
            || self.pow_nonces.len() != num_rounds
            || self.compressed_rounds.len() + 1 != num_rounds
            || self.merkle_proofs.len() != num_rounds
            || self.round0_cosets.len() > u8::MAX as usize
            || self
                .compressed_rounds
                .iter()
                .any(|cr| cr.len() > u8::MAX as usize)
        {
            return Err(PcdError::InvalidProofEncoding);
        }
        let mut out = Vec::with_capacity(24_000);
        out.push(self.nu as u8);
        out.push(self.pow_bits);
        out.push(num_rounds as u8);
        out.push(self.round0_cosets.len() as u8);

        let mut r = 0usize;
        while r < num_rounds {
            out.extend_from_slice(&self.roots[r]);
            out.extend_from_slice(&self.pow_nonces[r].to_be_bytes());
            r += 1;
        }

        let mut i = 0usize;
        while i < self.round0_cosets.len() {
            let mut s = 0usize;
            while s < 4 {
                out.extend_from_slice(&self.round0_cosets[i][s].to_le_bytes());
                s += 1;
            }
            i += 1;
        }

        let mut cr = 0usize;
        while cr < self.compressed_rounds.len() {
            out.push(self.compressed_rounds[cr].len() as u8);
            let mut j = 0usize;
            while j < self.compressed_rounds[cr].len() {
                out.extend_from_slice(&self.compressed_rounds[cr][j].to_bytes());
                j += 1;
            }
            cr += 1;
        }

        let mut mp = 0usize;
        while mp < self.merkle_proofs.len() {
            self.merkle_proofs[mp].encode_into(&mut out)?;
            mp += 1;
        }

        let mut f = 0usize;
        while f < WHIR_FINAL_POLY_COEFFS {
            out.extend_from_slice(&self.final_poly[f].to_le_bytes());
            f += 1;
        }
        Ok(out)
    }

    pub fn from_bytes(inp: &[u8]) -> Result<Self, PcdError> {
        if inp.len() < 4 {
            return Err(PcdError::InvalidProofEncoding);
        }
        let nu = inp[0] as usize;
        let pow_bits = inp[1];
        let num_rounds = inp[2] as usize;
        let q0 = inp[3] as usize;
        if (nu != NU_PCD && nu != NU_COMPAT) || !(2..=3).contains(&num_rounds) {
            return Err(PcdError::InvalidProofEncoding);
        }
        let mut cursor = 4usize;

        let mut roots = Vec::with_capacity(num_rounds);
        let mut pow_nonces = Vec::with_capacity(num_rounds);
        let mut r = 0usize;
        while r < num_rounds {
            if cursor + 40 > inp.len() {
                return Err(PcdError::InvalidProofEncoding);
            }
            let mut root = [0u8; 32];
            let mut j = 0usize;
            while j < 32 {
                root[j] = inp[cursor + j];
                j += 1;
            }
            cursor += 32;
            let nonce = u64::from_be_bytes([
                inp[cursor],
                inp[cursor + 1],
                inp[cursor + 2],
                inp[cursor + 3],
                inp[cursor + 4],
                inp[cursor + 5],
                inp[cursor + 6],
                inp[cursor + 7],
            ]);
            cursor += 8;
            roots.push(root);
            pow_nonces.push(nonce);
            r += 1;
        }

        let mut round0_cosets = Vec::with_capacity(q0);
        let mut i = 0usize;
        while i < q0 {
            if cursor + 64 > inp.len() {
                return Err(PcdError::InvalidProofEncoding);
            }
            let mut c4 = [Fp61Ext2::ZERO; 4];
            let mut s = 0usize;
            while s < 4 {
                let mut b = [0u8; 16];
                let mut k = 0usize;
                while k < 16 {
                    b[k] = inp[cursor + k];
                    k += 1;
                }
                cursor += 16;
                c4[s] = Fp61Ext2::from_le_bytes(&b)?;
                s += 1;
            }
            round0_cosets.push(c4);
            i += 1;
        }

        let mut compressed_rounds = Vec::with_capacity(num_rounds - 1);
        let mut cr = 0usize;
        while cr + 1 < num_rounds {
            if cursor >= inp.len() {
                return Err(PcdError::InvalidProofEncoding);
            }
            let cnt = inp[cursor] as usize;
            cursor += 1;
            let mut list = Vec::with_capacity(cnt);
            let mut j = 0usize;
            while j < cnt {
                if cursor + CompressedCoset3::WIRE_LEN > inp.len() {
                    return Err(PcdError::InvalidProofEncoding);
                }
                let c3 = CompressedCoset3::from_bytes(
                    &inp[cursor..cursor + CompressedCoset3::WIRE_LEN],
                )?;
                cursor += CompressedCoset3::WIRE_LEN;
                list.push(c3);
                j += 1;
            }
            compressed_rounds.push(list);
            cr += 1;
        }

        let mut merkle_proofs = Vec::with_capacity(num_rounds);
        let mut mp = 0usize;
        while mp < num_rounds {
            merkle_proofs.push(DedupMerkleMultiProof::decode_from(inp, &mut cursor)?);
            mp += 1;
        }

        if cursor + WHIR_FINAL_POLY_COEFFS * 16 != inp.len() {
            return Err(PcdError::InvalidProofEncoding);
        }
        let mut final_poly = [Fp61Ext2::ZERO; WHIR_FINAL_POLY_COEFFS];
        let mut f = 0usize;
        while f < WHIR_FINAL_POLY_COEFFS {
            let mut b = [0u8; 16];
            let mut k = 0usize;
            while k < 16 {
                b[k] = inp[cursor + k];
                k += 1;
            }
            cursor += 16;
            final_poly[f] = Fp61Ext2::from_le_bytes(&b)?;
            f += 1;
        }

        Ok(Self {
            nu,
            pow_bits,
            roots,
            pow_nonces,
            round0_cosets,
            compressed_rounds,
            merkle_proofs,
            final_poly,
        })
    }
}

pub fn domain_generator(domain_size: usize) -> Result<Fp61Ext2, PcdError> {
    if domain_size == 16_384 {
        Ok(Fp61Ext2::OMEGA_14)
    } else if domain_size == 8_192 {
        Ok(Fp61Ext2::OMEGA_14.pow(2))
    } else if domain_size == 4_096 {
        Ok(Fp61Ext2::OMEGA_14.pow(4))
    } else if domain_size == 2_048 {
        Ok(Fp61Ext2::OMEGA_14.pow(8))
    } else {
        Err(PcdError::InvalidDimension)
    }
}

pub fn ntt_eval_on_subgroup(
    coeffs: &[Fp61Ext2],
    domain_size: usize,
) -> Result<Vec<Fp61Ext2>, PcdError> {
    if !domain_size.is_power_of_two() || coeffs.len() > domain_size {
        return Err(PcdError::InvalidDimension);
    }
    let omega = domain_generator(domain_size)?;
    let log_n = domain_size.trailing_zeros();
    let mut a = vec![Fp61Ext2::ZERO; domain_size];
    let mut i = 0usize;
    while i < coeffs.len() {
        a[i] = coeffs[i];
        i += 1;
    }

    let mut idx = 0usize;
    while idx < domain_size {
        let rev = (idx.reverse_bits()) >> (usize::BITS - log_n);
        if idx < rev {
            a.swap(idx, rev);
        }
        idx += 1;
    }

    let mut len = 2usize;
    while len <= domain_size {
        let half = len / 2;
        let w_len = omega.pow((domain_size / len) as u64);
        let mut start = 0usize;
        while start < domain_size {
            let mut w = Fp61Ext2::ONE;
            let mut j = 0usize;
            while j < half {
                let u = a[start + j];
                let v = a[start + j + half].mul(w);
                a[start + j] = u.add(v);
                a[start + j + half] = u.sub(v);
                w = w.mul(w_len);
                j += 1;
            }
            start += len;
        }
        len <<= 1;
    }
    Ok(a)
}

pub fn fold_poly_4to1(coeffs: &[Fp61Ext2], alpha: Fp61Ext2) -> Result<Vec<Fp61Ext2>, PcdError> {
    if coeffs.len() < 4 || (coeffs.len() & 3) != 0 {
        return Err(PcdError::InvalidDimension);
    }
    let a2 = alpha.mul(alpha);
    let a3 = a2.mul(alpha);
    let out_len = coeffs.len() / 4;
    let mut out = Vec::with_capacity(out_len);
    let mut i = 0usize;
    while i < out_len {
        let v = coeffs[4 * i]
            .add(alpha.mul(coeffs[4 * i + 1]))
            .add(a2.mul(coeffs[4 * i + 2]))
            .add(a3.mul(coeffs[4 * i + 3]));
        out.push(v);
        i += 1;
    }
    Ok(out)
}

pub fn fold_coset_4to1(
    vals: &[Fp61Ext2; 4],
    y: Fp61Ext2,
    alpha: Fp61Ext2,
) -> Result<Fp61Ext2, PcdError> {
    let v0 = vals[0];
    let v1 = vals[1];
    let v2 = vals[2];
    let v3 = vals[3];
    let inv4 = Fp61::from_u64_reduced(INV4_FP61);

    let s0 = v0.add(v1).add(v2.add(v3));
    let s1 = v0.add(v1.mul_neg_i()).add(v3.mul_i().sub(v2));
    let s2 = v0.sub(v1).add(v2.sub(v3));
    let s3 = v0.add(v1.mul_i()).add(v3.mul_neg_i().sub(v2));

    let y_inv = y.inv()?;
    let y_inv2 = y_inv.mul(y_inv);
    let y_inv3 = y_inv2.mul(y_inv);

    let g0 = s0.mul_base(inv4);
    let g1 = s1.mul_base(inv4).mul(y_inv);
    let g2 = s2.mul_base(inv4).mul(y_inv2);
    let g3 = s3.mul_base(inv4).mul(y_inv3);

    let a2 = alpha.mul(alpha);
    let a3 = a2.mul(alpha);
    Ok(g0.add(alpha.mul(g1)).add(a2.mul(g2)).add(a3.mul(g3)))
}

pub fn eval_poly_horner(coeffs: &[Fp61Ext2], x: Fp61Ext2) -> Fp61Ext2 {
    let mut acc = Fp61Ext2::ZERO;
    let mut i = coeffs.len();
    while i > 0 {
        i -= 1;
        acc = acc.mul(x).add(coeffs[i]);
    }
    acc
}

fn absorb_root_and_tag(state: &[u8; 32], root: &[u8; 32], tag: u8) -> [u8; 32] {
    let mut msg = [0u8; 65];
    let mut i = 0usize;
    while i < 32 {
        msg[i] = state[i];
        msg[32 + i] = root[i];
        i += 1;
    }
    msg[64] = tag;
    blake3_hash_32(&msg)
}

fn absorb_nonce(state: &[u8; 32], nonce: u64) -> [u8; 32] {
    let mut msg = [0u8; 40];
    let mut i = 0usize;
    while i < 32 {
        msg[i] = state[i];
        i += 1;
    }
    let nb = nonce.to_be_bytes();
    let mut j = 0usize;
    while j < 8 {
        msg[32 + j] = nb[j];
        j += 1;
    }
    blake3_hash_32(&msg)
}

fn sample_chained_round0_queries(seed: &[u8; 32], cfg: &WhirConfig) -> Vec<usize> {
    let m0 = cfg.rounds[0].num_cosets;
    let q0 = cfg.rounds[0].num_queries;
    let q1 = cfg.rounds[1].num_queries;
    let q2 = if cfg.num_rounds == 3 {
        cfg.rounds[2].num_queries
    } else {
        0
    };
    let mut queries = Vec::with_capacity(q0);
    let mut ctr = 0u32;
    while queries.len() < q0 {
        let mut msg = [0u8; 36];
        let mut i = 0usize;
        while i < 32 {
            msg[i] = seed[i];
            i += 1;
        }
        let cb = ctr.to_be_bytes();
        msg[32] = cb[0];
        msg[33] = cb[1];
        msg[34] = cb[2];
        msg[35] = cb[3];
        ctr = ctr.wrapping_add(1);
        let d = blake3_hash_32(&msg);
        let cand = (u32::from_le_bytes([d[0], d[1], d[2], d[3]]) as usize) % m0;

        let mut collision = false;
        let idx_pos = queries.len();
        let mut prev = 0usize;
        while prev < queries.len() {
            let existing = queries[prev];
            if existing == cand {
                collision = true;
                break;
            }
            if idx_pos < q1
                && prev < q1
                && ((existing * 2) % cfg.rounds[1].num_cosets)
                    == ((cand * 2) % cfg.rounds[1].num_cosets)
            {
                collision = true;
                break;
            }
            if idx_pos < q2
                && prev < q2
                && ((existing * 4) % cfg.rounds[2].num_cosets)
                    == ((cand * 4) % cfg.rounds[2].num_cosets)
            {
                collision = true;
                break;
            }
            prev += 1;
        }
        if !collision {
            queries.push(cand);
        }
    }
    queries
}

fn build_cosets_and_tree(
    evals: &[Fp61Ext2],
    num_cosets: usize,
) -> Result<(Vec<[Fp61Ext2; 4]>, DedupMerkleTree), PcdError> {
    if evals.len() != num_cosets * 4 {
        return Err(PcdError::InvalidDimension);
    }
    let mut cosets = Vec::with_capacity(num_cosets);
    let mut leaf_hashes = Vec::with_capacity(num_cosets);
    let mut c = 0usize;
    while c < num_cosets {
        let c4 = [
            evals[c],
            evals[c + num_cosets],
            evals[c + 2 * num_cosets],
            evals[c + 3 * num_cosets],
        ];
        leaf_hashes.push(blake3_hash_coset4(&c4));
        cosets.push(c4);
        c += 1;
    }
    let tree = DedupMerkleTree::build(&leaf_hashes)?;
    Ok((cosets, tree))
}

pub fn prove_whir_rate_shrink(
    folded_witness: &[Fp61Ext2],
    transcript_binding: &[u8; 32],
    cfg: &WhirConfig,
) -> Result<WhirRateShrinkProof, PcdError> {
    let expected_n = if cfg.nu == NU_PCD {
        N_PCD
    } else if cfg.nu == NU_COMPAT {
        N_COMPAT
    } else {
        return Err(PcdError::InvalidNuParameter);
    };
    if folded_witness.len() != expected_n {
        return Err(PcdError::InvalidDimension);
    }

    let mut state = *transcript_binding;
    let mut cur_poly = folded_witness.to_vec();
    let mut roots = Vec::with_capacity(cfg.num_rounds);
    let mut pow_nonces = Vec::with_capacity(cfg.num_rounds);
    let mut all_cosets: Vec<Vec<[Fp61Ext2; 4]>> = Vec::with_capacity(cfg.num_rounds);
    let mut all_trees: Vec<DedupMerkleTree> = Vec::with_capacity(cfg.num_rounds);

    let mut r = 0usize;
    while r < cfg.num_rounds {
        let rspec = cfg.rounds[r];
        let evals = ntt_eval_on_subgroup(&cur_poly, rspec.domain_size)?;
        let (cosets, tree) = build_cosets_and_tree(&evals, rspec.num_cosets)?;
        let root = tree.root();
        state = absorb_root_and_tag(&state, &root, r as u8);
        let nonce = grind_pow_nonce(&state, cfg.pow_bits)?;
        state = absorb_nonce(&state, nonce);
        let alpha = digest_to_ext2(&state);
        cur_poly = fold_poly_4to1(&cur_poly, alpha)?;
        roots.push(root);
        pow_nonces.push(nonce);
        all_cosets.push(cosets);
        all_trees.push(tree);
        r += 1;
    }

    if cur_poly.len() != WHIR_FINAL_POLY_COEFFS {
        return Err(PcdError::InvalidDimension);
    }
    let mut final_poly = [Fp61Ext2::ZERO; WHIR_FINAL_POLY_COEFFS];
    let mut f = 0usize;
    while f < WHIR_FINAL_POLY_COEFFS {
        final_poly[f] = cur_poly[f];
        f += 1;
    }

    let mut fin_msg = Vec::with_capacity(32 + WHIR_FINAL_POLY_COEFFS * 16);
    fin_msg.extend_from_slice(&state);
    let mut k = 0usize;
    while k < WHIR_FINAL_POLY_COEFFS {
        fin_msg.extend_from_slice(&final_poly[k].to_le_bytes());
        k += 1;
    }
    let query_seed = blake3_hash_32(&fin_msg);
    let q0_indices = sample_chained_round0_queries(&query_seed, cfg);

    let mut round0_cosets = Vec::with_capacity(q0_indices.len());
    let mut i = 0usize;
    while i < q0_indices.len() {
        round0_cosets.push(all_cosets[0][q0_indices[i]]);
        i += 1;
    }
    let mut merkle_proofs = Vec::with_capacity(cfg.num_rounds);
    merkle_proofs.push(all_trees[0].open_multi_dedup(&q0_indices)?);

    let mut compressed_rounds: Vec<Vec<CompressedCoset3>> = Vec::with_capacity(cfg.num_rounds - 1);
    let mut prev_indices = q0_indices;
    let mut layer = 1usize;
    while layer < cfg.num_rounds {
        let q_len = cfg.rounds[layer].num_queries;
        let curr_cosets = cfg.rounds[layer - 1].num_cosets;
        let next_cosets = cfg.rounds[layer].num_cosets;
        let mut next_indices = Vec::with_capacity(q_len);
        let mut comp_list = Vec::with_capacity(q_len);
        let mut q = 0usize;
        while q < q_len {
            let (c_next, slot) = whir_next_coset_target(prev_indices[q], curr_cosets, next_cosets)?;
            let c3 = CompressedCoset3::from_coset4(&all_cosets[layer][c_next], slot)?;
            next_indices.push(c_next);
            comp_list.push(c3);
            q += 1;
        }
        merkle_proofs.push(all_trees[layer].open_multi_dedup(&next_indices)?);
        compressed_rounds.push(comp_list);
        prev_indices = next_indices;
        layer += 1;
    }

    let proof = WhirRateShrinkProof {
        nu: cfg.nu,
        pow_bits: cfg.pow_bits,
        roots,
        pow_nonces,
        round0_cosets,
        compressed_rounds,
        merkle_proofs,
        final_poly,
    };
    let encoded = proof.to_bytes()?;
    if encoded.len() > cfg.max_proof_bytes() {
        return Err(PcdError::ProofSizeBudgetExceeded);
    }
    Ok(proof)
}

pub fn verify_whir_rate_shrink(
    proof: &WhirRateShrinkProof,
    transcript_binding: &[u8; 32],
    cfg: &WhirConfig,
    enforce_production_pow: bool,
) -> Result<(), PcdError> {
    if proof.nu != cfg.nu
        || proof.roots.len() != cfg.num_rounds
        || proof.pow_nonces.len() != cfg.num_rounds
        || proof.merkle_proofs.len() != cfg.num_rounds
        || proof.compressed_rounds.len() + 1 != cfg.num_rounds
        || proof.round0_cosets.len() != cfg.rounds[0].num_queries
    {
        return Err(PcdError::InvalidProofEncoding);
    }
    let required_pow = if enforce_production_pow {
        POW_GRINDING_BITS_PROD
    } else {
        cfg.pow_bits
    };
    if proof.pow_bits < required_pow {
        return Err(PcdError::PowVerificationFailed);
    }

    let mut state = *transcript_binding;
    let mut alphas = Vec::with_capacity(cfg.num_rounds);
    let mut r = 0usize;
    while r < cfg.num_rounds {
        state = absorb_root_and_tag(&state, &proof.roots[r], r as u8);
        if !verify_pow_nonce(&state, proof.pow_nonces[r], required_pow) {
            return Err(PcdError::PowVerificationFailed);
        }
        state = absorb_nonce(&state, proof.pow_nonces[r]);
        alphas.push(digest_to_ext2(&state));
        r += 1;
    }

    let mut fin_msg = Vec::with_capacity(32 + WHIR_FINAL_POLY_COEFFS * 16);
    fin_msg.extend_from_slice(&state);
    let mut k = 0usize;
    while k < WHIR_FINAL_POLY_COEFFS {
        fin_msg.extend_from_slice(&proof.final_poly[k].to_le_bytes());
        k += 1;
    }
    let query_seed = blake3_hash_32(&fin_msg);
    let q0_indices = sample_chained_round0_queries(&query_seed, cfg);

    let mut r0_leaf_hashes = Vec::with_capacity(q0_indices.len());
    let omega0 = domain_generator(cfg.rounds[0].domain_size)?;
    let mut prev_folded = Vec::with_capacity(q0_indices.len());
    let mut i = 0usize;
    while i < q0_indices.len() {
        let c4 = &proof.round0_cosets[i];
        r0_leaf_hashes.push(blake3_hash_coset4(c4));
        let y0 = omega0.pow(q0_indices[i] as u64);
        prev_folded.push(fold_coset_4to1(c4, y0, alphas[0])?);
        i += 1;
    }
    verify_multi_dedup(
        &proof.roots[0],
        cfg.rounds[0].tree_height,
        &q0_indices,
        &r0_leaf_hashes,
        &proof.merkle_proofs[0],
    )?;

    let mut prev_indices = q0_indices;
    let mut layer = 1usize;
    while layer < cfg.num_rounds {
        let q_len = cfg.rounds[layer].num_queries;
        if proof.compressed_rounds[layer - 1].len() != q_len {
            return Err(PcdError::InvalidProofEncoding);
        }
        let omega_l = domain_generator(cfg.rounds[layer].domain_size)?;
        let curr_cosets = cfg.rounds[layer - 1].num_cosets;
        let next_cosets = cfg.rounds[layer].num_cosets;
        let mut next_indices = Vec::with_capacity(q_len);
        let mut leaf_hashes = Vec::with_capacity(q_len);
        let mut next_folded = Vec::with_capacity(q_len);
        let mut q = 0usize;
        while q < q_len {
            let (c_next, slot) = whir_next_coset_target(prev_indices[q], curr_cosets, next_cosets)?;
            let c4 = proof.compressed_rounds[layer - 1][q]
                .reconstruct_coset4(slot, prev_folded[q])?;
            leaf_hashes.push(blake3_hash_coset4(&c4));
            let y_l = omega_l.pow(c_next as u64);
            next_folded.push(fold_coset_4to1(&c4, y_l, alphas[layer])?);
            next_indices.push(c_next);
            q += 1;
        }
        verify_multi_dedup(
            &proof.roots[layer],
            cfg.rounds[layer].tree_height,
            &next_indices,
            &leaf_hashes,
            &proof.merkle_proofs[layer],
        )?;
        prev_indices = next_indices;
        prev_folded = next_folded;
        layer += 1;
    }

    let last_omega = domain_generator(cfg.rounds[cfg.num_rounds - 1].domain_size)?;
    let mut idx = 0usize;
    while idx < prev_indices.len() {
        let z = last_omega.pow((4 * prev_indices[idx]) as u64);
        let expected = eval_poly_horner(&proof.final_poly, z);
        if prev_folded[idx] != expected {
            return Err(PcdError::FinalPolyMismatch);
        }
        idx += 1;
    }
    Ok(())
}

pub fn verify_whir_production(
    proof: &WhirRateShrinkProof,
    transcript_binding: &[u8; 32],
) -> Result<(), PcdError> {
    let cfg = if proof.nu == NU_PCD {
        WhirConfig::PRODUCTION_N1024
    } else if proof.nu == NU_COMPAT {
        WhirConfig::COMPAT_N256
    } else {
        return Err(PcdError::InvalidNuParameter);
    };
    verify_whir_rate_shrink(proof, transcript_binding, &cfg, true)
}
