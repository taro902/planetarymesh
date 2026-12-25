use crate::field_ext2::{Ext2, INV_4_M61, ntt_forward};
use crate::transcript_blake3::{FiatShamirTranscript, blake3_hash};
use alloc::vec;
use alloc::vec::Vec;

pub const FRI_BLOWUP_FACTOR: usize = 8;
pub const FRI_FOLD_FACTOR: usize = 4;
pub const FRI_POW_GRINDING_BITS: u32 = 16;
pub const FRI_JOHNSON_QUERIES: usize = 56;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CosetMerkleTree {
    pub num_leaves: usize,
    pub nodes: Vec<[u8; 32]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MerkleAuthPath {
    pub leaf_index: usize,
    pub coset_vals: [Ext2; 4],
    pub siblings: Vec<[u8; 32]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FriCommitment {
    pub degree_bound: usize,
    pub domain_size: usize,
    pub root: [u8; 32],
}

#[derive(Clone, Debug)]
pub struct FriProverState {
    pub commitment: FriCommitment,
    pub coeffs: Vec<Ext2>,
    pub evals_f: Vec<Ext2>,
    pub base_tree: CosetMerkleTree,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FriQueryOpening {
    pub base_path: MerkleAuthPath,
    pub layer_paths: Vec<MerkleAuthPath>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FriOpeningProof {
    pub z: Ext2,
    pub eval_v: Ext2,
    pub layer_roots: Vec<[u8; 32]>,
    pub final_const: Ext2,
    pub pow_nonce: u64,
    pub queries: Vec<FriQueryOpening>,
}

fn hash_coset_leaf(vals: &[Ext2; 4]) -> [u8; 32] {
    let mut buf = [0u8; 65];
    buf[0] = 0x00;
    for i in 0..4 {
        let b = vals[i].to_le_bytes();
        buf[1 + i * 16..1 + (i + 1) * 16].copy_from_slice(&b);
    }
    blake3_hash(&buf)
}

fn hash_internal(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut buf = [0u8; 65];
    buf[0] = 0x01;
    buf[1..33].copy_from_slice(left);
    buf[33..65].copy_from_slice(right);
    blake3_hash(&buf)
}

impl CosetMerkleTree {
    pub fn build(evals: &[Ext2]) -> Option<Self> {
        if evals.len() < 4 || !evals.len().is_power_of_two() {
            return None;
        }
        let num_leaves = evals.len() / 4;
        let mut nodes = vec![[0u8; 32]; 2 * num_leaves];
        for j in 0..num_leaves {
            let coset = [
                evals[j],
                evals[j + num_leaves],
                evals[j + 2 * num_leaves],
                evals[j + 3 * num_leaves],
            ];
            nodes[num_leaves + j] = hash_coset_leaf(&coset);
        }
        let mut idx = num_leaves;
        while idx > 1 {
            idx -= 1;
            nodes[idx] = hash_internal(&nodes[2 * idx], &nodes[2 * idx + 1]);
        }
        Some(Self { num_leaves, nodes })
    }

    pub fn root(&self) -> [u8; 32] {
        self.nodes[1]
    }

    pub fn open(&self, evals: &[Ext2], leaf_index: usize) -> Option<MerkleAuthPath> {
        if leaf_index >= self.num_leaves || evals.len() != self.num_leaves * 4 {
            return None;
        }
        let coset_vals = [
            evals[leaf_index],
            evals[leaf_index + self.num_leaves],
            evals[leaf_index + 2 * self.num_leaves],
            evals[leaf_index + 3 * self.num_leaves],
        ];
        let mut siblings = Vec::new();
        let mut pos = self.num_leaves + leaf_index;
        while pos > 1 {
            siblings.push(self.nodes[pos ^ 1]);
            pos >>= 1;
        }
        Some(MerkleAuthPath {
            leaf_index,
            coset_vals,
            siblings,
        })
    }

    pub fn verify_path(root: &[u8; 32], num_leaves: usize, path: &MerkleAuthPath) -> bool {
        if num_leaves == 0 || !num_leaves.is_power_of_two() || path.leaf_index >= num_leaves {
            return false;
        }
        if path.siblings.len() != num_leaves.trailing_zeros() as usize {
            return false;
        }
        let mut cur = hash_coset_leaf(&path.coset_vals);
        let mut idx = path.leaf_index;
        for sib in path.siblings.iter() {
            cur = if (idx & 1) == 0 {
                hash_internal(&cur, sib)
            } else {
                hash_internal(sib, &cur)
            };
            idx >>= 1;
        }
        cur == *root
    }
}

pub fn fri_fold4_coset(vals: [Ext2; 4], x: Ext2, alpha: Ext2) -> Option<Ext2> {
    let y0 = vals[0];
    let y1 = vals[1];
    let y2 = vals[2];
    let y3 = vals[3];
    let iy1 = y1.mul_i();
    let iy3 = y3.mul_i();

    let s0 = y0.add(y1).add(y2).add(y3).scale(INV_4_M61);
    let s1_raw = y0.sub(iy1).add(iy3.sub(y2)).scale(INV_4_M61);
    let s2_raw = y0.sub(y1).add(y2.sub(y3)).scale(INV_4_M61);
    let s3_raw = y0.add(iy1).sub(y2.add(iy3)).scale(INV_4_M61);

    let x_inv = x.inv()?;
    let x_inv2 = x_inv.sqr();
    let x_inv3 = x_inv2.mul(x_inv);
    let f0 = s0;
    let f1 = s1_raw.mul(x_inv);
    let f2 = s2_raw.mul(x_inv2);
    let f3 = s3_raw.mul(x_inv3);
    Some(f0.add(alpha.mul(f1.add(alpha.mul(f2.add(alpha.mul(f3)))))))
}

pub fn eval_univariate_horner(coeffs: &[Ext2], z: Ext2) -> Ext2 {
    let mut acc = Ext2::ZERO;
    for &c in coeffs.iter().rev() {
        acc = acc.mul(z).add(c);
    }
    acc
}

pub fn fri_commit(coeffs: &[Ext2]) -> Option<FriProverState> {
    let degree_bound = coeffs.len();
    if degree_bound < 4 || !degree_bound.is_power_of_two() {
        return None;
    }
    let domain_size = degree_bound.checked_mul(FRI_BLOWUP_FACTOR)?;
    let mut evals_f = vec![Ext2::ZERO; domain_size];
    evals_f[..degree_bound].copy_from_slice(coeffs);
    if !ntt_forward(&mut evals_f) {
        return None;
    }
    let base_tree = CosetMerkleTree::build(&evals_f)?;
    let commitment = FriCommitment {
        degree_bound,
        domain_size,
        root: base_tree.root(),
    };
    Some(FriProverState {
        commitment,
        coeffs: coeffs.to_vec(),
        evals_f,
        base_tree,
    })
}

pub fn fri_open_with_params(
    state: &FriProverState,
    z: Ext2,
    num_queries: usize,
    pow_bits: u32,
    transcript: &mut FiatShamirTranscript,
) -> Option<FriOpeningProof> {
    let n = state.commitment.domain_size;
    if z.pow_u64(n as u64) == Ext2::ONE {
        return None;
    }
    let eval_v = eval_univariate_horner(&state.coeffs, z);
    transcript.absorb_root(0x40, &state.commitment.root);
    transcript.absorb_u64(0x41, state.commitment.degree_bound as u64);
    transcript.absorb_ext2(0x42, z);
    transcript.absorb_ext2(0x43, eval_v);

    let log_n = n.trailing_zeros();
    let w_base = Ext2::primitive_root(log_n)?;
    let mut q_evals = Vec::with_capacity(n);
    let mut xj = Ext2::ONE;
    for j in 0..n {
        let denom_inv = xj.sub(z).inv()?;
        q_evals.push(state.evals_f[j].sub(eval_v).mul(denom_inv));
        xj = xj.mul(w_base);
    }

    let mut layer_evals: Vec<Vec<Ext2>> = Vec::new();
    let mut layer_trees: Vec<CosetMerkleTree> = Vec::new();
    let mut layer_roots: Vec<[u8; 32]> = Vec::new();
    let mut cur = q_evals;
    let mut cur_w = w_base;

    while cur.len() > FRI_BLOWUP_FACTOR {
        let alpha = transcript.challenge_ext2(0x44);
        let m = cur.len() / FRI_FOLD_FACTOR;
        let mut next = Vec::with_capacity(m);
        let mut x_cur = Ext2::ONE;
        for j in 0..m {
            let coset = [cur[j], cur[j + m], cur[j + 2 * m], cur[j + 3 * m]];
            next.push(fri_fold4_coset(coset, x_cur, alpha)?);
            x_cur = x_cur.mul(cur_w);
        }
        cur = next;
        cur_w = cur_w.pow2(2);
        if cur.len() > FRI_BLOWUP_FACTOR {
            let tree = CosetMerkleTree::build(&cur)?;
            let r = tree.root();
            transcript.absorb_root(0x45, &r);
            layer_roots.push(r);
            layer_trees.push(tree);
            layer_evals.push(cur.clone());
        }
    }

    let final_const = *cur.first()?;
    for &elem in cur.iter() {
        if elem != final_const {
            return None;
        }
    }
    transcript.absorb_ext2(0x46, final_const);
    let pow_nonce = transcript.grind_pow_bits(pow_bits);

    let mut queries = Vec::with_capacity(num_queries);
    let base_leaves = n / FRI_FOLD_FACTOR;
    for _ in 0..num_queries {
        let base_idx = transcript.challenge_usize(0x47, base_leaves);
        let base_path = state.base_tree.open(&state.evals_f, base_idx)?;
        let mut layer_paths = Vec::with_capacity(layer_trees.len());
        let mut cur_idx = base_idx;
        for (layer_idx, tree) in layer_trees.iter().enumerate() {
            let coset_idx = cur_idx % tree.num_leaves;
            let p = tree.open(&layer_evals[layer_idx], coset_idx)?;
            layer_paths.push(p);
            cur_idx = coset_idx;
        }
        queries.push(FriQueryOpening {
            base_path,
            layer_paths,
        });
    }

    Some(FriOpeningProof {
        z,
        eval_v,
        layer_roots,
        final_const,
        pow_nonce,
        queries,
    })
}

pub fn fri_verify_with_params(
    commitment: &FriCommitment,
    proof: &FriOpeningProof,
    expected_queries: usize,
    pow_bits: u32,
    transcript: &mut FiatShamirTranscript,
) -> bool {
    let n = commitment.domain_size;
    if commitment.degree_bound < 4
        || !commitment.degree_bound.is_power_of_two()
        || commitment.degree_bound.checked_mul(FRI_BLOWUP_FACTOR) != Some(n)
        || proof.queries.len() != expected_queries
    {
        return false;
    }
    if proof.z.pow_u64(n as u64) == Ext2::ONE {
        return false;
    }
    transcript.absorb_root(0x40, &commitment.root);
    transcript.absorb_u64(0x41, commitment.degree_bound as u64);
    transcript.absorb_ext2(0x42, proof.z);
    transcript.absorb_ext2(0x43, proof.eval_v);

    let mut alphas = Vec::new();
    let mut layer_sizes = Vec::new();
    let mut cur_n = n;
    let mut root_idx = 0usize;
    while cur_n > FRI_BLOWUP_FACTOR {
        alphas.push(transcript.challenge_ext2(0x44));
        cur_n /= FRI_FOLD_FACTOR;
        if cur_n > FRI_BLOWUP_FACTOR {
            if root_idx >= proof.layer_roots.len() {
                return false;
            }
            transcript.absorb_root(0x45, &proof.layer_roots[root_idx]);
            layer_sizes.push(cur_n);
            root_idx += 1;
        }
    }
    if root_idx != proof.layer_roots.len() {
        return false;
    }
    transcript.absorb_ext2(0x46, proof.final_const);
    if !transcript.verify_pow_bits(pow_bits, proof.pow_nonce) {
        return false;
    }

    let Some(w_base) = Ext2::primitive_root(n.trailing_zeros()) else {
        return false;
    };
    let base_leaves = n / FRI_FOLD_FACTOR;

    for q_open in proof.queries.iter() {
        let base_idx = transcript.challenge_usize(0x47, base_leaves);
        if q_open.base_path.leaf_index != base_idx
            || q_open.layer_paths.len() != proof.layer_roots.len()
        {
            return false;
        }
        if !CosetMerkleTree::verify_path(&commitment.root, base_leaves, &q_open.base_path) {
            return false;
        }
        let x0 = w_base.pow_u64(base_idx as u64);
        let x1 = x0.mul_i();
        let x2 = x0.neg();
        let x3 = x1.neg();
        let xs = [x0, x1, x2, x3];
        let mut q_coset = [Ext2::ZERO; 4];
        for k in 0..4 {
            let Some(denom_inv) = xs[k].sub(proof.z).inv() else {
                return false;
            };
            q_coset[k] = q_open.base_path.coset_vals[k].sub(proof.eval_v).mul(denom_inv);
        }
        let Some(mut folded) = fri_fold4_coset(q_coset, x0, alphas[0]) else {
            return false;
        };

        let mut cur_idx = base_idx;
        let mut cur_w = w_base.pow2(2);
        for (l_idx, l_path) in q_open.layer_paths.iter().enumerate() {
            let l_size = layer_sizes[l_idx];
            let l_leaves = l_size / FRI_FOLD_FACTOR;
            let coset_idx = cur_idx % l_leaves;
            let pos_in_coset = cur_idx / l_leaves;
            if l_path.leaf_index != coset_idx || pos_in_coset >= 4 {
                return false;
            }
            if !CosetMerkleTree::verify_path(&proof.layer_roots[l_idx], l_leaves, l_path) {
                return false;
            }
            if l_path.coset_vals[pos_in_coset] != folded {
                return false;
            }
            let xl = cur_w.pow_u64(coset_idx as u64);
            let Some(next_fold) = fri_fold4_coset(l_path.coset_vals, xl, alphas[l_idx + 1]) else {
                return false;
            };
            folded = next_fold;
            cur_idx = coset_idx;
            cur_w = cur_w.pow2(2);
        }
        if folded != proof.final_const {
            return false;
        }
    }
    true
}

pub fn fri_open(
    state: &FriProverState,
    z: Ext2,
    transcript: &mut FiatShamirTranscript,
) -> Option<FriOpeningProof> {
    fri_open_with_params(state, z, FRI_JOHNSON_QUERIES, FRI_POW_GRINDING_BITS, transcript)
}

pub fn fri_verify(
    commitment: &FriCommitment,
    proof: &FriOpeningProof,
    transcript: &mut FiatShamirTranscript,
) -> bool {
    fri_verify_with_params(
        commitment,
        proof,
        FRI_JOHNSON_QUERIES,
        FRI_POW_GRINDING_BITS,
        transcript,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fri_deep_ali_commit_open_verify_and_reject_forgery() {
        let mut coeffs = Vec::with_capacity(64);
        for j in 0u64..64 {
            coeffs.push(Ext2::new(j * 19 + 5, j * 37 + 13));
        }
        let Some(state) = fri_commit(&coeffs) else {
            assert!(core::hint::black_box(false));
            return;
        };
        let z = Ext2::new(987_654_321, 123_456_789);
        let mut tp = FiatShamirTranscript::new(b"fri-test");
        let Some(proof) = fri_open_with_params(&state, z, 56, 8, &mut tp) else {
            assert!(core::hint::black_box(false));
            return;
        };
        let mut tv = FiatShamirTranscript::new(b"fri-test");
        assert!(fri_verify_with_params(&state.commitment, &proof, 56, 8, &mut tv));

        let mut bad_proof = proof.clone();
        bad_proof.eval_v = bad_proof.eval_v.add(Ext2::ONE);
        let mut tv_bad = FiatShamirTranscript::new(b"fri-test");
        assert!(!fri_verify_with_params(&state.commitment, &bad_proof, 56, 8, &mut tv_bad));
    }

    #[test]
    fn adv_fri_rejects_subgroup_eval_point_and_bad_query_count() {
        assert!(fri_commit(&[Ext2::ONE; 3]).is_none());
        assert!(fri_commit(&[Ext2::ONE; 6]).is_none());
        let coeffs: Vec<Ext2> = (0u64..16).map(|i| Ext2::new(i + 1, i * 2 + 3)).collect();
        let Some(state) = fri_commit(&coeffs) else {
            assert!(core::hint::black_box(false));
            return;
        };
        let mut tp = FiatShamirTranscript::new(b"fri-adv");
        assert!(fri_open_with_params(&state, Ext2::ONE, 8, 4, &mut tp).is_none());

        let z = Ext2::new(17, 29);
        let Some(proof) = fri_open_with_params(&state, z, 8, 4, &mut tp) else {
            assert!(core::hint::black_box(false));
            return;
        };
        let mut tv_wrong_q = FiatShamirTranscript::new(b"fri-adv");
        assert!(!fri_verify_with_params(&state.commitment, &proof, 7, 4, &mut tv_wrong_q));

        let mut bad_root = state.commitment.clone();
        bad_root.root[0] ^= 0x01;
        let mut tv_bad_root = FiatShamirTranscript::new(b"fri-adv");
        assert!(!fri_verify_with_params(&bad_root, &proof, 8, 4, &mut tv_bad_root));

        let mut bad_const = proof.clone();
        bad_const.final_const = bad_const.final_const.add(Ext2::ONE);
        let mut tv_bad_c = FiatShamirTranscript::new(b"fri-adv");
        assert!(!fri_verify_with_params(&state.commitment, &bad_const, 8, 4, &mut tv_bad_c));
    }
}