use alloc::vec;
use alloc::vec::Vec;

use crate::fp61_u32_limbs::{Fp61Ext2Limb32, Fp61Limb32};
use crate::{
    GPU_MAX_DISPATCH_X, GPU_MAX_STAGING_BYTES, GPU_WORKGROUP_SIZE_NTT,
    GPU_WORKGROUP_SIZE_SUMCHECK, WebGpuProverError,
};

pub const NTT_MAX_LOG_N: u32 = 14;
pub const NTT_MAX_N: u32 = 1u32 << NTT_MAX_LOG_N;
pub const EXT2_BYTES: u64 = 16;

pub const INV_24_FP61: Fp61Limb32 = Fp61Limb32::from_u64_mod(0x16AA_AAAA_AAAA_AAAA);
pub const INV_NEG6_FP61: Fp61Limb32 = Fp61Limb32::from_u64_mod(0x0555_5555_5555_5555);
pub const INV_4_FP61: Fp61Limb32 = Fp61Limb32::from_u64_mod(0x0800_0000_0000_0000);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NttDispatchPlan {
    pub n: u32,
    pub log_n: u32,
    pub butterfly_pairs: u32,
    pub workgroups_x: u32,
    pub data_staging_bytes: u64,
    pub twiddle_staging_bytes: u64,
}

impl NttDispatchPlan {
    pub fn build(n: u32) -> Result<Self, WebGpuProverError> {
        if n < 2 || !n.is_power_of_two() {
            return Err(WebGpuProverError::InvalidPowerOfTwo);
        }
        let log_n = n.trailing_zeros();
        if log_n > NTT_MAX_LOG_N {
            return Err(WebGpuProverError::UnsupportedNttSize);
        }
        let butterfly_pairs = n >> 1;
        let workgroups_x = butterfly_pairs.div_ceil(GPU_WORKGROUP_SIZE_NTT);
        if workgroups_x > GPU_MAX_DISPATCH_X {
            return Err(WebGpuProverError::DispatchLimitExceeded);
        }
        let data_staging_bytes = u64::from(n) * EXT2_BYTES;
        let twiddle_staging_bytes = u64::from(n) * EXT2_BYTES;
        if data_staging_bytes + twiddle_staging_bytes > GPU_MAX_STAGING_BYTES {
            return Err(WebGpuProverError::StagingBudgetExceeded);
        }
        Ok(Self {
            n,
            log_n,
            butterfly_pairs,
            workgroups_x,
            data_staging_bytes,
            twiddle_staging_bytes,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SumCheckDeg4Plan {
    pub table_len: u32,
    pub half_len: u32,
    pub rounds: u32,
    pub eval_workgroups_x: u32,
    pub fold_workgroups_x: u32,
    pub total_staging_bytes: u64,
}

impl SumCheckDeg4Plan {
    pub fn build(table_len: u32) -> Result<Self, WebGpuProverError> {
        if table_len < 2 || !table_len.is_power_of_two() {
            return Err(WebGpuProverError::InvalidPowerOfTwo);
        }
        let half_len = table_len >> 1;
        let rounds = table_len.trailing_zeros();
        let eval_workgroups_x = half_len.div_ceil(GPU_WORKGROUP_SIZE_SUMCHECK);
        let fold_workgroups_x = half_len.div_ceil(GPU_WORKGROUP_SIZE_SUMCHECK);
        if eval_workgroups_x > GPU_MAX_DISPATCH_X {
            return Err(WebGpuProverError::DispatchLimitExceeded);
        }
        let tables_bytes = 4u64 * u64::from(table_len) * EXT2_BYTES;
        let eval_bytes = u64::from(eval_workgroups_x) * 5u64 * EXT2_BYTES;
        let total_staging_bytes = tables_bytes + eval_bytes;
        if total_staging_bytes > GPU_MAX_STAGING_BYTES {
            return Err(WebGpuProverError::StagingBudgetExceeded);
        }
        Ok(Self {
            table_len,
            half_len,
            rounds,
            eval_workgroups_x,
            fold_workgroups_x,
            total_staging_bytes,
        })
    }
}

pub fn precompute_stage_twiddles(
    log_n: u32,
    inverse: bool,
) -> Result<Vec<Fp61Ext2Limb32>, WebGpuProverError> {
    if log_n == 0 || log_n > NTT_MAX_LOG_N {
        return Err(WebGpuProverError::UnsupportedNttSize);
    }
    let n = 1usize << log_n;
    let base_root = if inverse {
        Fp61Ext2Limb32::omega_14_inv()
    } else {
        Fp61Ext2Limb32::omega_14()
    };
    let root_n = base_root.pow_u32(1u32 << (NTT_MAX_LOG_N - log_n));
    let mut twiddles = Vec::with_capacity(n);
    for s in 0..log_n {
        let m = 1usize << (s + 1);
        let half = m >> 1;
        let step_root = root_n.pow_u32((n / m) as u32);
        let mut w = Fp61Ext2Limb32::one();
        for _ in 0..half {
            twiddles.push(w);
            w = w.mul(step_root);
        }
    }
    Ok(twiddles)
}

fn bit_reverse_usize(mut x: usize, bits: u32) -> usize {
    let mut rev: usize = 0;
    for _ in 0..bits {
        rev = (rev << 1) | (x & 1);
        x >>= 1;
    }
    rev
}

pub fn ntt_fp61_ext2_inplace(
    buf: &mut [Fp61Ext2Limb32],
    inverse: bool,
) -> Result<(), WebGpuProverError> {
    let n = buf.len();
    if n < 2 || !n.is_power_of_two() {
        return Err(WebGpuProverError::InvalidPowerOfTwo);
    }
    let log_n = n.trailing_zeros();
    if log_n > NTT_MAX_LOG_N {
        return Err(WebGpuProverError::UnsupportedNttSize);
    }

    for i in 0..n {
        let rev = bit_reverse_usize(i, log_n);
        if i < rev {
            buf.swap(i, rev);
        }
    }

    let twiddles = precompute_stage_twiddles(log_n, inverse)?;
    let mut tw_offset: usize = 0;
    for s in 0..log_n {
        let m = 1usize << (s + 1);
        let half = m >> 1;
        let mut k = 0usize;
        while k < n {
            for j in 0..half {
                let w = twiddles[tw_offset + j];
                let u = buf[k + j];
                let t = w.mul(buf[k + j + half]);
                buf[k + j] = u.add(t);
                buf[k + j + half] = u.sub(t);
            }
            k += m;
        }
        tw_offset += half;
    }

    if inverse {
        let inv_n = Fp61Ext2Limb32::from_fp61(Fp61Limb32::from_u64_mod(1u64 << (61 - log_n)));
        for elem in buf.iter_mut() {
            *elem = elem.mul(inv_n);
        }
    }
    Ok(())
}

pub fn sumcheck_deg4_round_eval(
    a: &[Fp61Ext2Limb32],
    b: &[Fp61Ext2Limb32],
    c: &[Fp61Ext2Limb32],
    d: &[Fp61Ext2Limb32],
) -> Result<[Fp61Ext2Limb32; 5], WebGpuProverError> {
    let len = a.len();
    if len < 2 || !len.is_multiple_of(2) || b.len() != len || c.len() != len || d.len() != len {
        return Err(WebGpuProverError::InvalidTableLength);
    }
    let half = len / 2;
    let mut evals = [Fp61Ext2Limb32::zero(); 5];
    for j in 0..half {
        let idx = j * 2;
        let mut ta = a[idx];
        let mut tb = b[idx];
        let mut tc = c[idx];
        let mut td = d[idx];
        let da = a[idx + 1].sub(ta);
        let db = b[idx + 1].sub(tb);
        let dc = c[idx + 1].sub(tc);
        let dd = d[idx + 1].sub(td);
        for slot in &mut evals {
            let prod = ta.mul(tb).mul(tc.mul(td));
            *slot = slot.add(prod);
            ta = ta.add(da);
            tb = tb.add(db);
            tc = tc.add(dc);
            td = td.add(dd);
        }
    }
    Ok(evals)
}

pub fn sumcheck_deg4_lagrange_eval(
    evals: &[Fp61Ext2Limb32; 5],
    r: Fp61Ext2Limb32,
) -> Fp61Ext2Limb32 {
    let inv_denoms = [
        INV_24_FP61,
        INV_NEG6_FP61,
        INV_4_FP61,
        INV_NEG6_FP61,
        INV_24_FP61,
    ];
    let mut acc = Fp61Ext2Limb32::zero();
    for (k, (&ev, &inv_d)) in evals.iter().zip(inv_denoms.iter()).enumerate() {
        let mut num = Fp61Ext2Limb32::one();
        for m in 0..5usize {
            if m != k {
                let node = Fp61Ext2Limb32::from_fp61(Fp61Limb32::from_u32_small(m as u32));
                num = num.mul(r.sub(node));
            }
        }
        let coeff = num.mul(Fp61Ext2Limb32::from_fp61(inv_d));
        acc = acc.add(ev.mul(coeff));
    }
    acc
}

pub fn sumcheck_deg4_fold_table(
    table: &[Fp61Ext2Limb32],
    r: Fp61Ext2Limb32,
) -> Result<Vec<Fp61Ext2Limb32>, WebGpuProverError> {
    if table.len() < 2 || !table.len().is_multiple_of(2) {
        return Err(WebGpuProverError::InvalidTableLength);
    }
    let half = table.len() / 2;
    let mut folded = vec![Fp61Ext2Limb32::zero(); half];
    for (j, slot) in folded.iter_mut().enumerate() {
        let lo = table[j * 2];
        let hi = table[j * 2 + 1];
        *slot = lo.add(r.mul(hi.sub(lo)));
    }
    Ok(folded)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth_elem(seed: u64) -> Fp61Ext2Limb32 {
        let x0 = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x1234_5678_9ABC_DEF0;
        let x1 = seed.wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ 0x0FED_CBA9_8765_4321;
        Fp61Ext2Limb32 {
            c0: Fp61Limb32::from_u64_mod(x0),
            c1: Fp61Limb32::from_u64_mod(x1),
        }
    }

    #[test]
    fn verify_ntt_intt_64_roundtrip_and_plan() -> Result<(), WebGpuProverError> {
        let plan = NttDispatchPlan::build(16_384)?;
        assert_eq!(plan.log_n, 14);
        assert_eq!(plan.workgroups_x, 128);
        assert!(plan.data_staging_bytes + plan.twiddle_staging_bytes <= GPU_MAX_STAGING_BYTES);

        let orig: Vec<Fp61Ext2Limb32> = (0u64..64u64).map(synth_elem).collect();
        let mut buf = orig.clone();
        ntt_fp61_ext2_inplace(&mut buf, false)?;
        assert_ne!(buf, orig);
        ntt_fp61_ext2_inplace(&mut buf, true)?;
        assert_eq!(buf, orig);
        Ok(())
    }

    #[test]
    fn verify_deg4_sumcheck_round_soundness() -> Result<(), WebGpuProverError> {
        let plan = SumCheckDeg4Plan::build(16_384)?;
        assert_eq!(plan.rounds, 14);
        assert_eq!(plan.eval_workgroups_x, 128);

        let n = 16usize;
        let a: Vec<Fp61Ext2Limb32> = (1..=n).map(|i| synth_elem(i as u64)).collect();
        let b: Vec<Fp61Ext2Limb32> = (1..=n).map(|i| synth_elem((i + 100) as u64)).collect();
        let c: Vec<Fp61Ext2Limb32> = (1..=n).map(|i| synth_elem((i + 200) as u64)).collect();
        let d: Vec<Fp61Ext2Limb32> = (1..=n).map(|i| synth_elem((i + 300) as u64)).collect();

        let mut claim = Fp61Ext2Limb32::zero();
        for i in 0..n {
            claim = claim.add(a[i].mul(b[i]).mul(c[i].mul(d[i])));
        }

        let evals = sumcheck_deg4_round_eval(&a, &b, &c, &d)?;
        assert_eq!(evals[0].add(evals[1]), claim);

        let challenge = synth_elem(999);
        let expected_next = sumcheck_deg4_lagrange_eval(&evals, challenge);
        let af = sumcheck_deg4_fold_table(&a, challenge)?;
        let bf = sumcheck_deg4_fold_table(&b, challenge)?;
        let cf = sumcheck_deg4_fold_table(&c, challenge)?;
        let df = sumcheck_deg4_fold_table(&d, challenge)?;

        let mut folded_sum = Fp61Ext2Limb32::zero();
        for j in 0..(n / 2) {
            folded_sum = folded_sum.add(af[j].mul(bf[j]).mul(cf[j].mul(df[j])));
        }
        assert_eq!(expected_next, folded_sum);
        Ok(())
    }
}