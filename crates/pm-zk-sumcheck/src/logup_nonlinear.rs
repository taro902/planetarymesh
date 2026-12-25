use crate::field_ext2::{Ext2, batch_invert};
use crate::transcript_blake3::FiatShamirTranscript;
use alloc::vec;
use alloc::vec::Vec;

pub const EXP2_REMEZ_DEG5_Q824: [i64; 6] = [
    16_777_214,
    11_629_207,
    4_028_876,
    937_280,
    150_036,
    31_817,
];

pub const LOG2_S_REMEZ_DEG5_Q824: [i64; 6] = [
    -8,
    48_410_333,
    -49_276,
    16_707_284,
    -2_826_984,
    15_072_321,
];

pub const GELU_CUBIC_C_Q824: i64 = 750_193;
pub const Q824_SCALE: i64 = 1 << 24;
pub const LOGUP_MAX_QUERIES_PER_EPOCH: usize = 1 << 21;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LookupPair {
    pub input_q824: i64,
    pub output_q824: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogUpProof {
    pub beta: Ext2,
    pub gamma: Ext2,
    pub multiplicities: Vec<u32>,
    pub query_sum: Ext2,
    pub table_sum: Ext2,
}

pub fn eval_exp2_q824_horner(frac_q824: i64) -> i64 {
    let mut acc = EXP2_REMEZ_DEG5_Q824[5];
    let mut idx = 5usize;
    while idx > 0 {
        idx -= 1;
        let prod = ((acc as i128) * (frac_q824 as i128)) >> 24;
        acc = EXP2_REMEZ_DEG5_Q824[idx] + (prod as i64);
    }
    acc
}

pub fn build_exp2_q824_table(steps: usize) -> Vec<LookupPair> {
    let mut table = Vec::with_capacity(steps);
    if steps == 0 {
        return table;
    }
    let stride = Q824_SCALE / (steps as i64);
    for idx in 0..steps {
        let x = (idx as i64) * stride;
        let y = eval_exp2_q824_horner(x);
        table.push(LookupPair {
            input_q824: x,
            output_q824: y,
        });
    }
    table
}

#[inline]
fn is_canonical_pair(pair: LookupPair) -> bool {
    let half_p = crate::field_ext2::P61 / 2;
    pair.input_q824.unsigned_abs() <= half_p && pair.output_q824.unsigned_abs() <= half_p
}

#[inline]
fn compress_pair(pair: LookupPair, beta: Ext2) -> Ext2 {
    Ext2::from_i64(pair.input_q824).add(beta.mul(Ext2::from_i64(pair.output_q824)))
}

pub fn prove_logup(
    queries: &[LookupPair],
    table: &[LookupPair],
    transcript: &mut FiatShamirTranscript,
) -> Option<LogUpProof> {
    if queries.is_empty() || table.is_empty() || queries.len() > LOGUP_MAX_QUERIES_PER_EPOCH {
        return None;
    }
    for &t in table.iter() {
        if !is_canonical_pair(t) {
            return None;
        }
    }
    let mut multiplicities = vec![0u32; table.len()];
    for &q in queries.iter() {
        if !is_canonical_pair(q) {
            return None;
        }
        let mut found = false;
        for (j, &t) in table.iter().enumerate() {
            if t == q {
                multiplicities[j] = multiplicities[j].checked_add(1)?;
                found = true;
                break;
            }
        }
        if !found {
            return None;
        }
    }

    transcript.absorb_u64(0x30, queries.len() as u64);
    transcript.absorb_u64(0x31, table.len() as u64);
    for &q in queries.iter() {
        transcript.absorb_u64(0x36, q.input_q824 as u64);
        transcript.absorb_u64(0x37, q.output_q824 as u64);
    }
    for &t in table.iter() {
        transcript.absorb_u64(0x38, t.input_q824 as u64);
        transcript.absorb_u64(0x39, t.output_q824 as u64);
    }
    for &m in multiplicities.iter() {
        transcript.absorb_u64(0x32, m as u64);
    }
    let beta = transcript.challenge_ext2(0x33);
    let gamma = transcript.challenge_ext2(0x34);

    let mut q_denoms = Vec::with_capacity(queries.len());
    for &q in queries.iter() {
        let d = gamma.sub(compress_pair(q, beta));
        if d.is_zero() {
            return None;
        }
        q_denoms.push(d);
    }
    if !batch_invert(&mut q_denoms) {
        return None;
    }
    let mut query_sum = Ext2::ZERO;
    for &inv_d in q_denoms.iter() {
        query_sum = query_sum.add(inv_d);
    }

    let mut t_denoms = Vec::with_capacity(table.len());
    for &t in table.iter() {
        let d = gamma.sub(compress_pair(t, beta));
        if d.is_zero() {
            return None;
        }
        t_denoms.push(d);
    }
    if !batch_invert(&mut t_denoms) {
        return None;
    }
    let mut table_sum = Ext2::ZERO;
    for (j, &inv_d) in t_denoms.iter().enumerate() {
        let mult = multiplicities[j] as u64;
        if mult > 0 {
            table_sum = table_sum.add(inv_d.scale(mult));
        }
    }

    if query_sum != table_sum {
        return None;
    }
    transcript.absorb_ext2(0x35, query_sum);
    Some(LogUpProof {
        beta,
        gamma,
        multiplicities,
        query_sum,
        table_sum,
    })
}

pub fn verify_logup(
    queries: &[LookupPair],
    table: &[LookupPair],
    proof: &LogUpProof,
    transcript: &mut FiatShamirTranscript,
) -> bool {
    if queries.is_empty()
        || table.is_empty()
        || queries.len() > LOGUP_MAX_QUERIES_PER_EPOCH
        || proof.multiplicities.len() != table.len()
    {
        return false;
    }
    for &q in queries.iter() {
        if !is_canonical_pair(q) {
            return false;
        }
    }
    for &t in table.iter() {
        if !is_canonical_pair(t) {
            return false;
        }
    }
    let mut mult_total = 0usize;
    for &m in proof.multiplicities.iter() {
        let Some(next) = mult_total.checked_add(m as usize) else {
            return false;
        };
        mult_total = next;
    }
    if mult_total != queries.len() {
        return false;
    }

    transcript.absorb_u64(0x30, queries.len() as u64);
    transcript.absorb_u64(0x31, table.len() as u64);
    for &q in queries.iter() {
        transcript.absorb_u64(0x36, q.input_q824 as u64);
        transcript.absorb_u64(0x37, q.output_q824 as u64);
    }
    for &t in table.iter() {
        transcript.absorb_u64(0x38, t.input_q824 as u64);
        transcript.absorb_u64(0x39, t.output_q824 as u64);
    }
    for &m in proof.multiplicities.iter() {
        transcript.absorb_u64(0x32, m as u64);
    }
    let beta = transcript.challenge_ext2(0x33);
    let gamma = transcript.challenge_ext2(0x34);
    if beta != proof.beta || gamma != proof.gamma {
        return false;
    }

    let mut q_denoms = Vec::with_capacity(queries.len());
    for &q in queries.iter() {
        let d = gamma.sub(compress_pair(q, beta));
        if d.is_zero() {
            return false;
        }
        q_denoms.push(d);
    }
    if !batch_invert(&mut q_denoms) {
        return false;
    }
    let mut query_sum = Ext2::ZERO;
    for &inv_d in q_denoms.iter() {
        query_sum = query_sum.add(inv_d);
    }

    let mut t_denoms = Vec::with_capacity(table.len());
    for &t in table.iter() {
        let d = gamma.sub(compress_pair(t, beta));
        if d.is_zero() {
            return false;
        }
        t_denoms.push(d);
    }
    if !batch_invert(&mut t_denoms) {
        return false;
    }
    let mut table_sum = Ext2::ZERO;
    for (j, &inv_d) in t_denoms.iter().enumerate() {
        let mult = proof.multiplicities[j] as u64;
        if mult > 0 {
            table_sum = table_sum.add(inv_d.scale(mult));
        }
    }

    transcript.absorb_ext2(0x35, proof.query_sum);
    query_sum == proof.query_sum && table_sum == proof.table_sum && query_sum == table_sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logup_exp2_q824_detects_single_bit_nonlinear_backdoor() {
        let table = build_exp2_q824_table(256);
        let mut queries = Vec::with_capacity(512);
        for i in 0..512 {
            queries.push(table[(i * 17 + 3) % table.len()]);
        }

        let mut tp = FiatShamirTranscript::new(b"logup-exp2");
        let Some(proof) = prove_logup(&queries, &table, &mut tp) else {
            assert!(core::hint::black_box(false));
            return;
        };

        let mut tv = FiatShamirTranscript::new(b"logup-exp2");
        assert!(verify_logup(&queries, &table, &proof, &mut tv));

        let mut backdoored = queries.clone();
        backdoored[333].output_q824 ^= 1;
        let mut tv_bad = FiatShamirTranscript::new(b"logup-exp2");
        assert!(!verify_logup(&backdoored, &table, &proof, &mut tv_bad));
    }

    #[test]
    fn prop_logup_rejects_noncanonical_and_multiplicity_tamper() {
        let table = build_exp2_q824_table(16);
        let mut tp = FiatShamirTranscript::new(b"logup-edge");
        assert!(prove_logup(&[], &table, &mut tp).is_none());
        assert!(prove_logup(&table, &[], &mut tp).is_none());
        let bad_pair = LookupPair {
            input_q824: ((crate::field_ext2::P61 / 2) + 1) as i64,
            output_q824: 0,
        };
        assert!(prove_logup(&[bad_pair], &table, &mut tp).is_none());
        let missing = LookupPair {
            input_q824: 123,
            output_q824: 456,
        };
        assert!(prove_logup(&[missing], &table, &mut tp).is_none());

        let queries = alloc::vec![table[0], table[3], table[3], table[7]];
        let mut tp2 = FiatShamirTranscript::new(b"logup-edge2");
        let Some(proof) = prove_logup(&queries, &table, &mut tp2) else {
            assert!(core::hint::black_box(false));
            return;
        };
        let mut bad_mult = proof.clone();
        bad_mult.multiplicities[0] = bad_mult.multiplicities[0].saturating_add(1);
        let mut tv_bad = FiatShamirTranscript::new(b"logup-edge2");
        assert!(!verify_logup(&queries, &table, &bad_mult, &mut tv_bad));
    }
}