use crate::MAX_WIRE_PAYLOAD_BYTES;
use crate::field_ext2::{Ext2, INV_2_M61};
use crate::transcript_blake3::FiatShamirTranscript;
use alloc::vec;
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoundPolyHint {
    pub eval_0: Ext2,
    pub eval_2: Ext2,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProductSumcheckProof {
    pub rounds: Vec<RoundPolyHint>,
    pub final_a: Ext2,
    pub final_b: Ext2,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SumcheckVerifiedClaim {
    pub challenges: Vec<Ext2>,
    pub final_a: Ext2,
    pub final_b: Ext2,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GkrLayerReduction {
    pub sumcheck_proof: ProductSumcheckProof,
    pub r_b: Vec<Ext2>,
    pub r_c: Vec<Ext2>,
    pub val_b: Ext2,
    pub val_c: Ext2,
}

pub fn eq_basis_evals(point: &[Ext2]) -> Vec<Ext2> {
    let mut table = vec![Ext2::ONE];
    for &r in point.iter() {
        let one_m_r = Ext2::ONE.sub(r);
        let mut next = Vec::with_capacity(table.len() * 2);
        for &val in table.iter() {
            next.push(val.mul(one_m_r));
            next.push(val.mul(r));
        }
        table = next;
    }
    table
}

pub fn eval_mle(evals: &[Ext2], point: &[Ext2]) -> Option<Ext2> {
    let point_len_u32 = u32::try_from(point.len()).ok()?;
    let expected_len = 1usize.checked_shl(point_len_u32)?;
    if evals.len() != expected_len {
        return None;
    }
    let mut layer = evals.to_vec();
    for &r in point.iter() {
        let half = layer.len() >> 1;
        let one_m_r = Ext2::ONE.sub(r);
        let mut next = Vec::with_capacity(half);
        for i in 0..half {
            let v0 = layer[i];
            let v1 = layer[i + half];
            next.push(v0.mul(one_m_r).add(v1.mul(r)));
        }
        layer = next;
    }
    layer.first().copied()
}

pub fn eval_deg2_from_012(y0: Ext2, y1: Ext2, y2: Ext2, r: Ext2) -> Ext2 {
    let two = Ext2::from_base(2);
    let r_m1 = r.sub(Ext2::ONE);
    let r_m2 = r.sub(two);
    let two_m_r = two.sub(r);
    let l0 = r_m1.mul(r_m2).scale(INV_2_M61);
    let l1 = r.mul(two_m_r);
    let l2 = r.mul(r_m1).scale(INV_2_M61);
    l0.mul(y0).add(l1.mul(y1)).add(l2.mul(y2))
}

pub fn prove_product_sumcheck(
    poly_a: &[Ext2],
    poly_b: &[Ext2],
    transcript: &mut FiatShamirTranscript,
) -> Option<(Ext2, ProductSumcheckProof)> {
    let n = poly_a.len();
    if n == 0 || n != poly_b.len() || !n.is_power_of_two() {
        return None;
    }
    let num_vars_u32 = n.trailing_zeros();
    let num_vars = usize::try_from(num_vars_u32).ok()?;
    let mut cur_a = poly_a.to_vec();
    let mut cur_b = poly_b.to_vec();

    let mut total_sum = Ext2::ZERO;
    for i in 0..n {
        total_sum = total_sum.add(cur_a[i].mul(cur_b[i]));
    }
    transcript.absorb_u64(0x10, u64::from(num_vars_u32));
    transcript.absorb_ext2(0x11, total_sum);

    let mut rounds = Vec::with_capacity(num_vars);
    for _ in 0..num_vars {
        let half = cur_a.len() >> 1;
        let mut s0 = Ext2::ZERO;
        let mut s2 = Ext2::ZERO;
        for i in 0..half {
            let a0 = cur_a[i];
            let a1 = cur_a[i + half];
            let b0 = cur_b[i];
            let b1 = cur_b[i + half];
            s0 = s0.add(a0.mul(b0));
            let a2 = a1.add(a1).sub(a0);
            let b2 = b1.add(b1).sub(b0);
            s2 = s2.add(a2.mul(b2));
        }
        transcript.absorb_ext2(0x12, s0);
        transcript.absorb_ext2(0x13, s2);
        let r = transcript.challenge_ext2(0x14);
        rounds.push(RoundPolyHint {
            eval_0: s0,
            eval_2: s2,
        });

        let one_m_r = Ext2::ONE.sub(r);
        let mut next_a = Vec::with_capacity(half);
        let mut next_b = Vec::with_capacity(half);
        for i in 0..half {
            next_a.push(cur_a[i].mul(one_m_r).add(cur_a[i + half].mul(r)));
            next_b.push(cur_b[i].mul(one_m_r).add(cur_b[i + half].mul(r)));
        }
        cur_a = next_a;
        cur_b = next_b;
    }
    let final_a = *cur_a.first()?;
    let final_b = *cur_b.first()?;
    transcript.absorb_ext2(0x15, final_a);
    transcript.absorb_ext2(0x16, final_b);
    Some((
        total_sum,
        ProductSumcheckProof {
            rounds,
            final_a,
            final_b,
        },
    ))
}

pub fn verify_product_sumcheck(
    claimed_sum: Ext2,
    num_vars: usize,
    proof: &ProductSumcheckProof,
    transcript: &mut FiatShamirTranscript,
) -> Option<SumcheckVerifiedClaim> {
    if proof.rounds.len() != num_vars {
        return None;
    }
    let num_vars_u64 = u64::try_from(num_vars).ok()?;
    transcript.absorb_u64(0x10, num_vars_u64);
    transcript.absorb_ext2(0x11, claimed_sum);

    let mut cur_claim = claimed_sum;
    let mut challenges = Vec::with_capacity(num_vars);
    for hint in proof.rounds.iter() {
        let eval_1 = cur_claim.sub(hint.eval_0);
        transcript.absorb_ext2(0x12, hint.eval_0);
        transcript.absorb_ext2(0x13, hint.eval_2);
        let r = transcript.challenge_ext2(0x14);
        cur_claim = eval_deg2_from_012(hint.eval_0, eval_1, hint.eval_2, r);
        challenges.push(r);
    }
    transcript.absorb_ext2(0x15, proof.final_a);
    transcript.absorb_ext2(0x16, proof.final_b);
    if cur_claim != proof.final_a.mul(proof.final_b) {
        return None;
    }
    Some(SumcheckVerifiedClaim {
        challenges,
        final_a: proof.final_a,
        final_b: proof.final_b,
    })
}

pub fn prove_matmul_sumcheck(
    mat_a: &[Ext2],
    mat_b: &[Ext2],
    mat_c: &[Ext2],
    m_log2: usize,
    k_log2: usize,
    n_log2: usize,
    transcript: &mut FiatShamirTranscript,
) -> Option<(Vec<Ext2>, Vec<Ext2>, Ext2, ProductSumcheckProof)> {
    let m_shift = u32::try_from(m_log2).ok()?;
    let k_shift = u32::try_from(k_log2).ok()?;
    let n_shift = u32::try_from(n_log2).ok()?;
    if m_shift >= usize::BITS || k_shift >= usize::BITS || n_shift >= usize::BITS {
        return None;
    }
    let m = 1usize.checked_shl(m_shift)?;
    let k = 1usize.checked_shl(k_shift)?;
    let n = 1usize.checked_shl(n_shift)?;
    if mat_a.len() != m.checked_mul(k)?
        || mat_b.len() != k.checked_mul(n)?
        || mat_c.len() != m.checked_mul(n)?
    {
        return None;
    }
    let mut r_x = Vec::with_capacity(m_log2);
    for _ in 0..m_log2 {
        r_x.push(transcript.challenge_ext2(0x20));
    }
    let mut r_y = Vec::with_capacity(n_log2);
    for _ in 0..n_log2 {
        r_y.push(transcript.challenge_ext2(0x21));
    }
    let eq_x = eq_basis_evals(&r_x);
    let eq_y = eq_basis_evals(&r_y);

    let mut a_proj = vec![Ext2::ZERO; k];
    for row in 0..m {
        let wx = eq_x[row];
        let base = row * k;
        for col in 0..k {
            a_proj[col] = a_proj[col].add(wx.mul(mat_a[base + col]));
        }
    }
    let mut b_proj = vec![Ext2::ZERO; k];
    for row in 0..k {
        let base = row * n;
        let mut acc = Ext2::ZERO;
        for col in 0..n {
            acc = acc.add(mat_b[base + col].mul(eq_y[col]));
        }
        b_proj[row] = acc;
    }
    let mut c_claim = Ext2::ZERO;
    for row in 0..m {
        let wx = eq_x[row];
        let base = row * n;
        let mut row_acc = Ext2::ZERO;
        for col in 0..n {
            row_acc = row_acc.add(mat_c[base + col].mul(eq_y[col]));
        }
        c_claim = c_claim.add(wx.mul(row_acc));
    }

    let (sum_val, proof) = prove_product_sumcheck(&a_proj, &b_proj, transcript)?;
    if sum_val != c_claim {
        return None;
    }
    Some((r_x, r_y, c_claim, proof))
}

pub fn verify_matmul_sumcheck(
    mat_a: &[Ext2],
    mat_b: &[Ext2],
    mat_c: &[Ext2],
    m_log2: usize,
    k_log2: usize,
    n_log2: usize,
    proof: &ProductSumcheckProof,
    transcript: &mut FiatShamirTranscript,
) -> bool {
    let (Ok(m_shift), Ok(k_shift), Ok(n_shift)) = (
        u32::try_from(m_log2),
        u32::try_from(k_log2),
        u32::try_from(n_log2),
    ) else {
        return false;
    };
    if m_shift >= usize::BITS || k_shift >= usize::BITS || n_shift >= usize::BITS {
        return false;
    }
    let Some(m) = 1usize.checked_shl(m_shift) else {
        return false;
    };
    let Some(k) = 1usize.checked_shl(k_shift) else {
        return false;
    };
    let Some(n) = 1usize.checked_shl(n_shift) else {
        return false;
    };
    let (Some(mk), Some(kn), Some(mn)) = (m.checked_mul(k), k.checked_mul(n), m.checked_mul(n))
    else {
        return false;
    };
    if mat_a.len() != mk || mat_b.len() != kn || mat_c.len() != mn {
        return false;
    }
    let mut r_x = Vec::with_capacity(m_log2);
    for _ in 0..m_log2 {
        r_x.push(transcript.challenge_ext2(0x20));
    }
    let mut r_y = Vec::with_capacity(n_log2);
    for _ in 0..n_log2 {
        r_y.push(transcript.challenge_ext2(0x21));
    }
    let eq_x = eq_basis_evals(&r_x);
    let eq_y = eq_basis_evals(&r_y);

    let mut c_claim = Ext2::ZERO;
    for row in 0..m {
        let wx = eq_x[row];
        let base = row * n;
        let mut row_acc = Ext2::ZERO;
        for col in 0..n {
            row_acc = row_acc.add(mat_c[base + col].mul(eq_y[col]));
        }
        c_claim = c_claim.add(wx.mul(row_acc));
    }

    let Some(verified) = verify_product_sumcheck(c_claim, k_log2, proof, transcript) else {
        return false;
    };
    let eq_k = eq_basis_evals(&verified.challenges);

    let mut exp_a = Ext2::ZERO;
    for row in 0..m {
        let wx = eq_x[row];
        let base = row * k;
        let mut row_acc = Ext2::ZERO;
        for col in 0..k {
            row_acc = row_acc.add(mat_a[base + col].mul(eq_k[col]));
        }
        exp_a = exp_a.add(wx.mul(row_acc));
    }
    let mut exp_b = Ext2::ZERO;
    for row in 0..k {
        let wk = eq_k[row];
        let base = row * n;
        let mut row_acc = Ext2::ZERO;
        for col in 0..n {
            row_acc = row_acc.add(mat_b[base + col].mul(eq_y[col]));
        }
        exp_b = exp_b.add(wk.mul(row_acc));
    }
    verified.final_a == exp_a && verified.final_b == exp_b
}

pub fn prove_gkr_hadamard_layer(
    left_inputs: &[Ext2],
    right_inputs: &[Ext2],
    r_out: &[Ext2],
    transcript: &mut FiatShamirTranscript,
) -> Option<(Ext2, GkrLayerReduction)> {
    let n = left_inputs.len();
    if n == 0 || n != right_inputs.len() || !n.is_power_of_two() {
        return None;
    }
    let r_shift = u32::try_from(r_out.len()).ok()?;
    if r_shift >= usize::BITS || 1usize.checked_shl(r_shift) != Some(n) {
        return None;
    }
    let eq_w = eq_basis_evals(r_out);
    let mut weighted_left = Vec::with_capacity(n);
    for i in 0..n {
        weighted_left.push(eq_w[i].mul(left_inputs[i]));
    }
    let (claimed_out, proof) = prove_product_sumcheck(&weighted_left, right_inputs, transcript)?;
    let mut r_b = Vec::with_capacity(r_out.len());
    r_b.extend_from_slice(r_out);
    let r_c = r_out.to_vec();
    let val_b = eval_mle(left_inputs, &r_b)?;
    let val_c = eval_mle(right_inputs, &r_c)?;
    Some((
        claimed_out,
        GkrLayerReduction {
            sumcheck_proof: proof,
            r_b,
            r_c,
            val_b,
            val_c,
        },
    ))
}

impl ProductSumcheckProof {
    pub fn wire_byte_len(&self) -> usize {
        self.rounds.len() * 32 + 32
    }

    pub fn encode_wire(&self) -> Option<Vec<u8>> {
        let total = self.wire_byte_len();
        if total > MAX_WIRE_PAYLOAD_BYTES {
            return None;
        }
        let mut out = Vec::with_capacity(total);
        for h in self.rounds.iter() {
            out.extend_from_slice(&h.eval_0.to_le_bytes());
            out.extend_from_slice(&h.eval_2.to_le_bytes());
        }
        out.extend_from_slice(&self.final_a.to_le_bytes());
        out.extend_from_slice(&self.final_b.to_le_bytes());
        Some(out)
    }

    pub fn decode_wire(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 32 || bytes.len() > MAX_WIRE_PAYLOAD_BYTES || !bytes.len().is_multiple_of(32) {
            return None;
        }
        let num_rounds = (bytes.len() - 32) / 32;
        let mut rounds = Vec::with_capacity(num_rounds);
        let mut off = 0usize;
        for _ in 0..num_rounds {
            let mut b0 = [0u8; 16];
            let mut b2 = [0u8; 16];
            b0.copy_from_slice(&bytes[off..off + 16]);
            b2.copy_from_slice(&bytes[off + 16..off + 32]);
            rounds.push(RoundPolyHint {
                eval_0: Ext2::from_le_bytes(b0)?,
                eval_2: Ext2::from_le_bytes(b2)?,
            });
            off += 32;
        }
        let mut ba = [0u8; 16];
        let mut bb = [0u8; 16];
        ba.copy_from_slice(&bytes[off..off + 16]);
        bb.copy_from_slice(&bytes[off + 16..off + 32]);
        Some(Self {
            rounds,
            final_a: Ext2::from_le_bytes(ba)?,
            final_b: Ext2::from_le_bytes(bb)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matmul_sumcheck_honest_and_1bit_tamper_rejected() {
        let m_log2 = 3;
        let k_log2 = 4;
        let n_log2 = 3;
        let m = 1usize << m_log2;
        let k = 1usize << k_log2;
        let n = 1usize << n_log2;
        let mut a = Vec::with_capacity(m * k);
        let mut b = Vec::with_capacity(k * n);
        for i in 0..(m * k) {
            a.push(Ext2::from_base((i as u64) * 7 + 3));
        }
        for i in 0..(k * n) {
            b.push(Ext2::from_base((i as u64) * 11 + 5));
        }
        let mut c = vec![Ext2::ZERO; m * n];
        for row in 0..m {
            for col in 0..n {
                let mut acc = Ext2::ZERO;
                for kk in 0..k {
                    acc = acc.add(a[row * k + kk].mul(b[kk * n + col]));
                }
                c[row * n + col] = acc;
            }
        }

        let mut tp = FiatShamirTranscript::new(b"matmul-test");
        let Some((_rx, _ry, _claim, proof)) =
            prove_matmul_sumcheck(&a, &b, &c, m_log2, k_log2, n_log2, &mut tp)
        else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert_eq!(proof.wire_byte_len(), k_log2 * 32 + 32);
        let Some(encoded) = proof.encode_wire() else {
            assert!(core::hint::black_box(false));
            return;
        };
        let Some(decoded) = ProductSumcheckProof::decode_wire(&encoded) else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert_eq!(decoded, proof);

        let mut tv = FiatShamirTranscript::new(b"matmul-test");
        assert!(verify_matmul_sumcheck(&a, &b, &c, m_log2, k_log2, n_log2, &decoded, &mut tv));

        let mut c_bad = c.clone();
        c_bad[17] = c_bad[17].add(Ext2::ONE);
        let mut tv_bad = FiatShamirTranscript::new(b"matmul-test");
        assert!(!verify_matmul_sumcheck(
            &a, &b, &c_bad, m_log2, k_log2, n_log2, &decoded, &mut tv_bad
        ));
    }

    #[test]
    fn sumcheck_wire_sizes_4096_and_65536_fit_single_packet() {
        let p12 = ProductSumcheckProof {
            rounds: vec![
                RoundPolyHint {
                    eval_0: Ext2::ONE,
                    eval_2: Ext2::ONE
                };
                12
            ],
            final_a: Ext2::ONE,
            final_b: Ext2::ONE,
        };
        assert_eq!(p12.wire_byte_len(), 416);
        assert!(p12.wire_byte_len() <= MAX_WIRE_PAYLOAD_BYTES);

        let p16 = ProductSumcheckProof {
            rounds: vec![
                RoundPolyHint {
                    eval_0: Ext2::ONE,
                    eval_2: Ext2::ONE
                };
                16
            ],
            final_a: Ext2::ONE,
            final_b: Ext2::ONE,
        };
        assert_eq!(p16.wire_byte_len(), 544);
        assert!(p16.wire_byte_len() <= MAX_WIRE_PAYLOAD_BYTES);
    }

    #[test]
    fn prop_sumcheck_random_multivariate_and_wire_tamper() {
        let mut rng = 0x504C_4555_1234_ABCDu64;
        let mut next_u64 = || {
            rng = rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = rng;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        for num_vars in 0..=6usize {
            let n = 1usize << num_vars;
            let a: Vec<Ext2> = (0..n).map(|_| Ext2::new(next_u64(), next_u64())).collect();
            let b: Vec<Ext2> = (0..n).map(|_| Ext2::new(next_u64(), next_u64())).collect();
            let mut tp = FiatShamirTranscript::new(b"sc-rand");
            let Some((sum, proof)) = prove_product_sumcheck(&a, &b, &mut tp) else {
                assert!(core::hint::black_box(false));
                return;
            };
            let mut tv = FiatShamirTranscript::new(b"sc-rand");
            let Some(claim) = verify_product_sumcheck(sum, num_vars, &proof, &mut tv) else {
                assert!(core::hint::black_box(false));
                return;
            };
            assert_eq!(eval_mle(&a, &claim.challenges), Some(claim.final_a));
            assert_eq!(eval_mle(&b, &claim.challenges), Some(claim.final_b));
            let eq = eq_basis_evals(&claim.challenges);
            let mut dot_a = Ext2::ZERO;
            for i in 0..n {
                dot_a = dot_a.add(a[i].mul(eq[i]));
            }
            assert_eq!(dot_a, claim.final_a);

            let Some(mut wire) = proof.encode_wire() else {
                assert!(core::hint::black_box(false));
                return;
            };
            assert_eq!(ProductSumcheckProof::decode_wire(&wire), Some(proof.clone()));
            wire[0] ^= 1;
            if let Some(tampered) = ProductSumcheckProof::decode_wire(&wire) {
                let mut tv_bad = FiatShamirTranscript::new(b"sc-rand");
                assert!(verify_product_sumcheck(sum, num_vars, &tampered, &mut tv_bad).is_none());
            }
        }
        assert!(prove_product_sumcheck(&[], &[], &mut FiatShamirTranscript::new(b"e")).is_none());
        assert!(prove_product_sumcheck(&[Ext2::ONE; 3], &[Ext2::ONE; 3], &mut FiatShamirTranscript::new(b"e")).is_none());
        assert!(ProductSumcheckProof::decode_wire(&[0u8; 31]).is_none());
    }
}