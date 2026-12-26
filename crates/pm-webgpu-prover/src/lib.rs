#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod fp61_u32_limbs;
pub mod gpu_merkle_batch;
pub mod gpu_ntt_sumcheck_plan;

use alloc::vec::Vec;
use pm_zk_sumcheck::field_ext2::{Ext2, P61, m61_reduce_u64};

#[allow(unexpected_cfgs)]
#[cfg(kani)]
#[path = "../proofs/kani_gpu_prover_dispatch.rs"]
mod kani_proofs;

pub const SAB_TOTAL_BYTES: usize = 5_115_904;
pub const SAB_CACHE_LINE_BYTES: usize = 128;
pub const SAB_CL18_BYTE_OFFSET: usize = 2_304;
pub const SAB_CL18_I32_BASE: usize = 576;
pub const SAB_CL18_I32_WORDS: usize = 32;
pub const SAB_CL18_MAGIC: u32 = 0x504D_4750;
pub const SAB_CL18_VERSION: u32 = 1;

pub const GPU_WORKGROUP_SIZE_NTT: u32 = 64;
pub const GPU_WORKGROUP_SIZE_SUMCHECK: u32 = 64;
pub const GPU_WORKGROUP_SIZE_MERKLE: u32 = 64;
pub const GPU_MAX_DISPATCH_X: u32 = 65_535;
pub const GPU_MAX_STAGING_BYTES: u64 = 134_217_728;

pub const ZK_SUMCHECK_FP61E2_SHADER_PATH: &str =
    "compiler/uber-kernels/zk_sumcheck_fp61e2_fold.wgsl";
pub const ZK_SUMCHECK_FP61E2_WORKGROUP_SIZE: u32 = 64;
pub const ZK_SUMCHECK_FP61E2_LO_BITS: u32 = 32;
pub const ZK_SUMCHECK_FP61E2_HI_BITS: u32 = 29;
pub const ZK_SUMCHECK_FP61E2_EVAL_POINTS: u32 = 4;
pub const ZK_SUMCHECK_FP61E2_GROUP0_BUFFERS: u32 = 4;
pub const ZK_SUMCHECK_FP61E2_GROUP1_BUFFERS: u32 = 1;
pub const ZK_SUMCHECK_FP61E2_SHMEM_BYTES: u32 = 4_096;

pub const MASK32_LIMB: u32 = 0xFFFF_FFFF;
pub const MASK29_LIMB: u32 = 0x1FFF_FFFF;
pub const MASK16_LIMB: u32 = 0xFFFF;
pub const MASK13_LIMB: u32 = 0x1FFF;

const _: () = {
    assert!(ZK_SUMCHECK_FP61E2_LO_BITS + ZK_SUMCHECK_FP61E2_HI_BITS == 61);
    assert!(ZK_SUMCHECK_FP61E2_WORKGROUP_SIZE == GPU_WORKGROUP_SIZE_SUMCHECK);
    assert!(ZK_SUMCHECK_FP61E2_SHMEM_BYTES == 4 * ZK_SUMCHECK_FP61E2_WORKGROUP_SIZE * 16);
    assert!(ZK_SUMCHECK_FP61E2_SHMEM_BYTES <= 16_384);
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebGpuProverError {
    NonCanonicalLimb,
    InvalidPowerOfTwo,
    UnsupportedNttSize,
    InvalidTableLength,
    DispatchLimitExceeded,
    StagingBudgetExceeded,
    BlockTooLarge,
    InvalidMerkleLeafCount,
    InvalidTelemetrySlice,
    TelemetryMagicMismatch,
    TelemetryChecksumMismatch,
    Overflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZkSumcheckFp61E2DispatchMeta {
    pub shader_path: &'static str,
    pub workgroup_size: u32,
    pub limb_lo_bits: u32,
    pub limb_hi_bits: u32,
    pub group0_buffer_count: u32,
    pub group1_buffer_count: u32,
    pub workgroup_shmem_bytes: u32,
    pub eval_points: u32,
    pub half_len: u32,
    pub workgroups_x: u32,
}

impl ZkSumcheckFp61E2DispatchMeta {
    pub const fn registry_entry() -> Self {
        Self {
            shader_path: ZK_SUMCHECK_FP61E2_SHADER_PATH,
            workgroup_size: ZK_SUMCHECK_FP61E2_WORKGROUP_SIZE,
            limb_lo_bits: ZK_SUMCHECK_FP61E2_LO_BITS,
            limb_hi_bits: ZK_SUMCHECK_FP61E2_HI_BITS,
            group0_buffer_count: ZK_SUMCHECK_FP61E2_GROUP0_BUFFERS,
            group1_buffer_count: ZK_SUMCHECK_FP61E2_GROUP1_BUFFERS,
            workgroup_shmem_bytes: ZK_SUMCHECK_FP61E2_SHMEM_BYTES,
            eval_points: ZK_SUMCHECK_FP61E2_EVAL_POINTS,
            half_len: 0,
            workgroups_x: 0,
        }
    }

    pub fn plan(table_len: u32) -> Result<Self, WebGpuProverError> {
        if table_len < 2 || !table_len.is_power_of_two() {
            return Err(WebGpuProverError::InvalidPowerOfTwo);
        }
        let half_len = table_len >> 1;
        let workgroups_x = half_len.div_ceil(ZK_SUMCHECK_FP61E2_WORKGROUP_SIZE);
        if workgroups_x > GPU_MAX_DISPATCH_X {
            return Err(WebGpuProverError::DispatchLimitExceeded);
        }
        let tables_bytes = 2u64
            .checked_mul(u64::from(table_len))
            .and_then(|v| v.checked_mul(16))
            .ok_or(WebGpuProverError::Overflow)?;
        let out_bytes = u64::from(workgroups_x)
            .checked_mul(u64::from(ZK_SUMCHECK_FP61E2_EVAL_POINTS))
            .and_then(|v| v.checked_mul(16))
            .ok_or(WebGpuProverError::Overflow)?;
        let total = tables_bytes
            .checked_add(out_bytes)
            .and_then(|v| v.checked_add(32))
            .ok_or(WebGpuProverError::Overflow)?;
        if total > GPU_MAX_STAGING_BYTES {
            return Err(WebGpuProverError::StagingBudgetExceeded);
        }
        Ok(Self {
            half_len,
            workgroups_x,
            ..Self::registry_entry()
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Fp61Limb32x29 {
    pub lo: u32,
    pub hi: u32,
}

impl Fp61Limb32x29 {
    pub const ZERO: Self = Self { lo: 0, hi: 0 };
    pub const ONE: Self = Self { lo: 1, hi: 0 };

    #[inline]
    pub const fn norm(lo: u32, hi: u32) -> Self {
        let is_p = (lo == MASK32_LIMB) && (hi == MASK29_LIMB);
        Self {
            lo: if is_p { 0 } else { lo },
            hi: if is_p { 0 } else { hi },
        }
    }

    #[inline]
    pub const fn is_canonical(self) -> bool {
        self.hi <= MASK29_LIMB && !(self.lo == MASK32_LIMB && self.hi == MASK29_LIMB)
    }

    #[inline]
    pub const fn from_u64_checked(v: u64) -> Result<Self, WebGpuProverError> {
        if v >= P61 {
            return Err(WebGpuProverError::NonCanonicalLimb);
        }
        Ok(Self {
            lo: v as u32,
            hi: (v >> 32) as u32,
        })
    }

    #[inline]
    pub const fn from_u64_mod(v: u64) -> Self {
        let r = m61_reduce_u64(v);
        Self {
            lo: r as u32,
            hi: (r >> 32) as u32,
        }
    }

    #[inline]
    pub const fn to_u64(self) -> u64 {
        (self.lo as u64) | ((self.hi as u64) << 32)
    }

    #[inline]
    pub const fn add(self, rhs: Self) -> Self {
        let s_lo = self.lo.wrapping_add(rhs.lo);
        let c0 = if s_lo < self.lo { 1u32 } else { 0u32 };
        let s_hi = self.hi + rhs.hi + c0;
        let fold = s_hi >> 29;
        let r_hi = s_hi & MASK29_LIMB;
        let f_lo = s_lo.wrapping_add(fold);
        let c1 = if f_lo < s_lo { 1u32 } else { 0u32 };
        let f_hi = r_hi + c1;
        Self::norm(f_lo, f_hi)
    }

    #[inline]
    pub const fn neg(self) -> Self {
        let is_z = (self.lo == 0) && (self.hi == 0);
        Self {
            lo: if is_z { 0 } else { MASK32_LIMB - self.lo },
            hi: if is_z { 0 } else { MASK29_LIMB - self.hi },
        }
    }

    #[inline]
    pub const fn sub(self, rhs: Self) -> Self {
        self.add(rhs.neg())
    }

    #[inline]
    pub const fn mul(self, rhs: Self) -> Self {
        let a0 = self.lo & MASK16_LIMB;
        let a1 = self.lo >> 16;
        let a2 = self.hi & MASK16_LIMB;
        let a3 = self.hi >> 16;

        let b0 = rhs.lo & MASK16_LIMB;
        let b1 = rhs.lo >> 16;
        let b2 = rhs.hi & MASK16_LIMB;
        let b3 = rhs.hi >> 16;

        let p00 = a0 * b0;
        let p01 = a0 * b1;
        let p02 = a0 * b2;
        let p03 = a0 * b3;
        let p10 = a1 * b0;
        let p11 = a1 * b1;
        let p12 = a1 * b2;
        let p13 = a1 * b3;
        let p20 = a2 * b0;
        let p21 = a2 * b1;
        let p22 = a2 * b2;
        let p23 = a2 * b3;
        let p30 = a3 * b0;
        let p31 = a3 * b1;
        let p32 = a3 * b2;
        let p33 = a3 * b3;

        let c0 = p00 & MASK16_LIMB;
        let c1 = (p00 >> 16) + (p01 & MASK16_LIMB) + (p10 & MASK16_LIMB);
        let c2 = (p01 >> 16)
            + (p10 >> 16)
            + (p02 & MASK16_LIMB)
            + (p11 & MASK16_LIMB)
            + (p20 & MASK16_LIMB);
        let c3 = (p02 >> 16)
            + (p11 >> 16)
            + (p20 >> 16)
            + (p03 & MASK16_LIMB)
            + (p12 & MASK16_LIMB)
            + (p21 & MASK16_LIMB)
            + (p30 & MASK16_LIMB);
        let c4 = (p03 >> 16)
            + (p12 >> 16)
            + (p21 >> 16)
            + (p30 >> 16)
            + (p13 & MASK16_LIMB)
            + (p22 & MASK16_LIMB)
            + (p31 & MASK16_LIMB);
        let c5 = (p13 >> 16)
            + (p22 >> 16)
            + (p31 >> 16)
            + (p23 & MASK16_LIMB)
            + (p32 & MASK16_LIMB);
        let c6 = (p23 >> 16) + (p32 >> 16) + (p33 & MASK16_LIMB);
        let c7 = p33 >> 16;

        let s0 = c0 + (c4 << 3);
        let s1 = c1 + (c5 << 3);
        let s2 = c2 + (c6 << 3);
        let s3 = c3 + (c7 << 3);

        let t0 = s0 & MASK16_LIMB;
        let s1b = s1 + (s0 >> 16);
        let t1 = s1b & MASK16_LIMB;
        let s2b = s2 + (s1b >> 16);
        let t2 = s2b & MASK16_LIMB;
        let s3b = s3 + (s2b >> 16);
        let t3 = s3b & MASK13_LIMB;
        let top = s3b >> 13;

        let u0 = t0 + top;
        let r0 = u0 & MASK16_LIMB;
        let u1 = t1 + (u0 >> 16);
        let r1 = u1 & MASK16_LIMB;
        let u2 = t2 + (u1 >> 16);
        let r2 = u2 & MASK16_LIMB;
        let u3 = t3 + (u2 >> 16);
        let r3 = u3 & MASK13_LIMB;
        let top2 = u3 >> 13;

        let lo0 = r0 | (r1 << 16);
        let hi0 = r2 | (r3 << 16);
        let lo1 = lo0.wrapping_add(top2);
        let c_fin = if lo1 < lo0 { 1u32 } else { 0u32 };
        let hi1 = hi0 + c_fin;
        Self::norm(lo1, hi1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Fp61Ext2Vec4Mirror {
    pub c0: Fp61Limb32x29,
    pub c1: Fp61Limb32x29,
}

impl Fp61Ext2Vec4Mirror {
    pub const ZERO: Self = Self {
        c0: Fp61Limb32x29::ZERO,
        c1: Fp61Limb32x29::ZERO,
    };

    #[inline]
    pub const fn is_canonical(self) -> bool {
        self.c0.is_canonical() && self.c1.is_canonical()
    }

    #[inline]
    pub const fn from_ext2(e: Ext2) -> Result<Self, WebGpuProverError> {
        let c0 = match Fp61Limb32x29::from_u64_checked(e.c0) {
            Ok(v) => v,
            Err(err) => return Err(err),
        };
        let c1 = match Fp61Limb32x29::from_u64_checked(e.c1) {
            Ok(v) => v,
            Err(err) => return Err(err),
        };
        Ok(Self { c0, c1 })
    }

    #[inline]
    pub const fn to_ext2(self) -> Ext2 {
        Ext2 {
            c0: self.c0.to_u64(),
            c1: self.c1.to_u64(),
        }
    }

    #[inline]
    pub const fn to_vec4(self) -> [u32; 4] {
        [self.c0.lo, self.c0.hi, self.c1.lo, self.c1.hi]
    }

    #[inline]
    pub const fn from_vec4(v: [u32; 4]) -> Result<Self, WebGpuProverError> {
        let cand = Self {
            c0: Fp61Limb32x29 { lo: v[0], hi: v[1] },
            c1: Fp61Limb32x29 { lo: v[2], hi: v[3] },
        };
        if !cand.is_canonical() {
            return Err(WebGpuProverError::NonCanonicalLimb);
        }
        Ok(cand)
    }

    #[inline]
    pub const fn add(self, rhs: Self) -> Self {
        Self {
            c0: self.c0.add(rhs.c0),
            c1: self.c1.add(rhs.c1),
        }
    }

    #[inline]
    pub const fn sub(self, rhs: Self) -> Self {
        Self {
            c0: self.c0.sub(rhs.c0),
            c1: self.c1.sub(rhs.c1),
        }
    }

    #[inline]
    pub const fn mul(self, rhs: Self) -> Self {
        let ac = self.c0.mul(rhs.c0);
        let bd = self.c1.mul(rhs.c1);
        let ad = self.c0.mul(rhs.c1);
        let bc = self.c1.mul(rhs.c0);
        Self {
            c0: ac.sub(bd),
            c1: ad.add(bc),
        }
    }
}

pub fn zk_sumcheck_wgsl_round_eval_mirror(
    poly_a: &[Fp61Ext2Vec4Mirror],
    poly_b: &[Fp61Ext2Vec4Mirror],
    mask_evals: Option<&[Fp61Ext2Vec4Mirror; 4]>,
    rho: Fp61Ext2Vec4Mirror,
) -> Result<[Fp61Ext2Vec4Mirror; 4], WebGpuProverError> {
    let table_len = poly_a.len();
    if table_len != poly_b.len() {
        return Err(WebGpuProverError::InvalidTableLength);
    }
    let table_len_u32 = u32::try_from(table_len).map_err(|_| WebGpuProverError::InvalidTableLength)?;
    let meta = ZkSumcheckFp61E2DispatchMeta::plan(table_len_u32)?;
    if !rho.is_canonical() {
        return Err(WebGpuProverError::NonCanonicalLimb);
    }
    for (&va, &vb) in poly_a.iter().zip(poly_b.iter()) {
        if !va.is_canonical() || !vb.is_canonical() {
            return Err(WebGpuProverError::NonCanonicalLimb);
        }
    }
    if let Some(me) = mask_evals {
        for &m in me {
            if !m.is_canonical() {
                return Err(WebGpuProverError::NonCanonicalLimb);
            }
        }
    }

    let half_len = meta.half_len as usize;
    let wg_size = meta.workgroup_size as usize;
    let mut wg_partials: Vec<[Fp61Ext2Vec4Mirror; 4]> = Vec::with_capacity(meta.workgroups_x as usize);

    for wg_idx in 0..(meta.workgroups_x as usize) {
        let mut wg_ev0 = [Fp61Ext2Vec4Mirror::ZERO; 64];
        let mut wg_ev1 = [Fp61Ext2Vec4Mirror::ZERO; 64];
        let mut wg_ev2 = [Fp61Ext2Vec4Mirror::ZERO; 64];
        let mut wg_ev3 = [Fp61Ext2Vec4Mirror::ZERO; 64];

        for lid in 0..wg_size {
            let gid = wg_idx * wg_size + lid;
            if gid < half_len {
                let a0 = poly_a[gid];
                let a1 = poly_a[gid + half_len];
                let b0 = poly_b[gid];
                let b1 = poly_b[gid + half_len];
                let da = a1.sub(a0);
                let db = b1.sub(b0);
                wg_ev0[lid] = a0.mul(b0);
                wg_ev1[lid] = a1.mul(b1);
                let a2 = a1.add(da);
                let b2 = b1.add(db);
                wg_ev2[lid] = a2.mul(b2);
                let a3 = a2.add(da);
                let b3 = b2.add(db);
                wg_ev3[lid] = a3.mul(b3);
            }
        }

        let mut stride = 32usize;
        while stride > 0 {
            for lid in 0..stride {
                let src = lid + stride;
                wg_ev0[lid] = wg_ev0[lid].add(wg_ev0[src]);
                wg_ev1[lid] = wg_ev1[lid].add(wg_ev1[src]);
                wg_ev2[lid] = wg_ev2[lid].add(wg_ev2[src]);
                wg_ev3[lid] = wg_ev3[lid].add(wg_ev3[src]);
            }
            stride >>= 1;
        }

        let mut out = [wg_ev0[0], wg_ev1[0], wg_ev2[0], wg_ev3[0]];
        if wg_idx == 0
            && let Some(me) = mask_evals
        {
            for k in 0..4usize {
                out[k] = out[k].add(rho.mul(me[k]));
            }
        }
        wg_partials.push(out);
    }

    let mut total = [Fp61Ext2Vec4Mirror::ZERO; 4];
    for partial in wg_partials {
        for k in 0..4usize {
            total[k] = total[k].add(partial[k]);
        }
    }
    Ok(total)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SabCl18Telemetry {
    pub ntt_size: u32,
    pub ntt_stages: u32,
    pub ntt_workgroups: u32,
    pub sumcheck_rounds: u32,
    pub sumcheck_workgroups: u32,
    pub merkle_leaves: u32,
    pub merkle_levels: u32,
    pub merkle_workgroups: u32,
    pub staging_kib: u32,
    pub limbs_per_fp61: u32,
    pub gpu_prover_pass_count: u32,
    pub zero_diff_verified: u32,
    pub last_ntt_us: u32,
    pub last_sumcheck_us: u32,
    pub last_merkle_us: u32,
    pub root_word0: u32,
    pub root_word1: u32,
    pub root_word2: u32,
    pub root_word3: u32,
    pub epoch_id: u32,
}

impl SabCl18Telemetry {
    pub fn fnv1a_words(words: &[i32]) -> u32 {
        let mut hash: u32 = 0x811C_9DC5;
        for &w in words {
            for b in w.to_le_bytes() {
                hash ^= u32::from(b);
                hash = hash.wrapping_mul(0x0100_0193);
            }
        }
        hash
    }

    pub fn encode_to_cl18(&self, cl18: &mut [i32]) -> Result<(), WebGpuProverError> {
        if cl18.len() < SAB_CL18_I32_WORDS {
            return Err(WebGpuProverError::InvalidTelemetrySlice);
        }
        cl18[0] = SAB_CL18_MAGIC as i32;
        cl18[1] = SAB_CL18_VERSION as i32;
        cl18[2] = self.ntt_size as i32;
        cl18[3] = self.ntt_stages as i32;
        cl18[4] = self.ntt_workgroups as i32;
        cl18[5] = self.sumcheck_rounds as i32;
        cl18[6] = self.sumcheck_workgroups as i32;
        cl18[7] = self.merkle_leaves as i32;
        cl18[8] = self.merkle_levels as i32;
        cl18[9] = self.merkle_workgroups as i32;
        cl18[10] = self.staging_kib as i32;
        cl18[11] = self.limbs_per_fp61 as i32;
        cl18[12] = self.gpu_prover_pass_count as i32;
        cl18[13] = self.zero_diff_verified as i32;
        cl18[14] = self.last_ntt_us as i32;
        cl18[15] = self.last_sumcheck_us as i32;
        cl18[16] = self.last_merkle_us as i32;
        cl18[17] = self.root_word0 as i32;
        cl18[18] = self.root_word1 as i32;
        cl18[19] = self.root_word2 as i32;
        cl18[20] = self.root_word3 as i32;
        cl18[21] = self.epoch_id as i32;
        let checksum = Self::fnv1a_words(&cl18[0..22]);
        cl18[22] = checksum as i32;
        for slot in &mut cl18[23..SAB_CL18_I32_WORDS] {
            *slot = 0;
        }
        Ok(())
    }

    pub fn decode_from_cl18(cl18: &[i32]) -> Result<Self, WebGpuProverError> {
        if cl18.len() < SAB_CL18_I32_WORDS {
            return Err(WebGpuProverError::InvalidTelemetrySlice);
        }
        if (cl18[0] as u32) != SAB_CL18_MAGIC || (cl18[1] as u32) != SAB_CL18_VERSION {
            return Err(WebGpuProverError::TelemetryMagicMismatch);
        }
        if (cl18[22] as u32) != Self::fnv1a_words(&cl18[0..22]) {
            return Err(WebGpuProverError::TelemetryChecksumMismatch);
        }
        Ok(Self {
            ntt_size: cl18[2] as u32,
            ntt_stages: cl18[3] as u32,
            ntt_workgroups: cl18[4] as u32,
            sumcheck_rounds: cl18[5] as u32,
            sumcheck_workgroups: cl18[6] as u32,
            merkle_leaves: cl18[7] as u32,
            merkle_levels: cl18[8] as u32,
            merkle_workgroups: cl18[9] as u32,
            staging_kib: cl18[10] as u32,
            limbs_per_fp61: cl18[11] as u32,
            gpu_prover_pass_count: cl18[12] as u32,
            zero_diff_verified: cl18[13] as u32,
            last_ntt_us: cl18[14] as u32,
            last_sumcheck_us: cl18[15] as u32,
            last_merkle_us: cl18[16] as u32,
            root_word0: cl18[17] as u32,
            root_word1: cl18[18] as u32,
            root_word2: cl18[19] as u32,
            root_word3: cl18[20] as u32,
            epoch_id: cl18[21] as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pm_zk_sumcheck::field_ext2::{m61_add, m61_mul, m61_sub};

    fn splitmix64(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[test]
    fn sab_cl18_alignment_and_roundtrip() -> Result<(), WebGpuProverError> {
        assert!(SAB_CL18_BYTE_OFFSET.is_multiple_of(SAB_CACHE_LINE_BYTES));
        assert_eq!(SAB_CL18_I32_BASE * 4, SAB_CL18_BYTE_OFFSET);
        assert_eq!(SAB_CL18_MAGIC, 0x504D_4750);

        let sample = SabCl18Telemetry {
            ntt_size: 16_384,
            ntt_stages: 14,
            ntt_workgroups: 128,
            sumcheck_rounds: 14,
            sumcheck_workgroups: 128,
            merkle_leaves: 16_384,
            merkle_levels: 14,
            merkle_workgroups: 128,
            staging_kib: 1_024,
            limbs_per_fp61: 2,
            gpu_prover_pass_count: 1,
            zero_diff_verified: 1,
            last_ntt_us: 145,
            last_sumcheck_us: 82,
            last_merkle_us: 41,
            root_word0: 0x97B3_00CA,
            root_word1: 0xABAC_17C9,
            root_word2: 0x1122_3344,
            root_word3: 0x5566_7788,
            epoch_id: 40,
        };
        let mut words = [0i32; SAB_CL18_I32_WORDS];
        sample.encode_to_cl18(&mut words)?;
        let decoded = SabCl18Telemetry::decode_from_cl18(&words)?;
        assert_eq!(sample, decoded);

        words[22] ^= 1;
        assert_eq!(
            SabCl18Telemetry::decode_from_cl18(&words),
            Err(WebGpuProverError::TelemetryChecksumMismatch)
        );
        Ok(())
    }

    #[test]
    fn zk_sumcheck_dispatch_meta_and_validation() -> Result<(), WebGpuProverError> {
        let base = ZkSumcheckFp61E2DispatchMeta::registry_entry();
        assert_eq!(
            base.shader_path,
            "compiler/uber-kernels/zk_sumcheck_fp61e2_fold.wgsl"
        );
        assert_eq!(base.workgroup_size, 64);
        assert_eq!(base.limb_lo_bits, 32);
        assert_eq!(base.limb_hi_bits, 29);
        assert_eq!(base.group0_buffer_count, 4);
        assert_eq!(base.group1_buffer_count, 1);
        assert_eq!(base.eval_points, 4);

        let plan = ZkSumcheckFp61E2DispatchMeta::plan(256)?;
        assert_eq!(plan.half_len, 128);
        assert_eq!(plan.workgroups_x, 2);

        let small = ZkSumcheckFp61E2DispatchMeta::plan(2)?;
        assert_eq!(small.half_len, 1);
        assert_eq!(small.workgroups_x, 1);

        assert_eq!(
            ZkSumcheckFp61E2DispatchMeta::plan(1),
            Err(WebGpuProverError::InvalidPowerOfTwo)
        );
        assert_eq!(
            ZkSumcheckFp61E2DispatchMeta::plan(3),
            Err(WebGpuProverError::InvalidPowerOfTwo)
        );
        Ok(())
    }

    #[test]
    fn fp61_32x29_limb_bit_exact_against_ext2_boundaries() -> Result<(), WebGpuProverError> {
        let corners: [u64; 10] = [
            0,
            1,
            2,
            0xFFFF,
            0x1_0000,
            0x7FFF_FFFF,
            0x8000_0000,
            u64::from(u32::MAX),
            P61 - 2,
            P61 - 1,
        ];
        for &a in &corners {
            let la = Fp61Limb32x29::from_u64_checked(a)?;
            assert!(la.is_canonical());
            assert_eq!(la.to_u64(), a);
            assert_eq!(la.neg().to_u64(), m61_sub(0, a));
            for &b in &corners {
                let lb = Fp61Limb32x29::from_u64_checked(b)?;
                assert_eq!(la.add(lb).to_u64(), m61_add(a, b));
                assert_eq!(la.sub(lb).to_u64(), m61_sub(a, b));
                assert_eq!(la.mul(lb).to_u64(), m61_mul(a, b));
                assert!(la.add(lb).is_canonical());
                assert!(la.sub(lb).is_canonical());
                assert!(la.mul(lb).is_canonical());
            }
        }
        assert_eq!(
            Fp61Limb32x29::from_u64_checked(P61),
            Err(WebGpuProverError::NonCanonicalLimb)
        );
        assert_eq!(
            Fp61Limb32x29::from_u64_mod(u64::MAX).to_u64(),
            u64::MAX % P61
        );
        assert_eq!(Fp61Limb32x29::from_u64_mod(0).to_u64(), 0);
        assert_eq!(Fp61Limb32x29::from_u64_mod(P61 - 1).to_u64(), P61 - 1);
        assert_eq!(Fp61Limb32x29::from_u64_mod(P61).to_u64(), 0);
        assert_eq!(Fp61Limb32x29::from_u64_mod(P61 + 1).to_u64(), 1);
        let wrap_pairs: [(u64, u64); 5] = [
            (P61 - 2, P61 - 2),
            (P61 - 2, P61 - 3),
            (3, 1_537_228_672_809_129_301),
            (5, 1_844_674_407_370_955_161),
            (P61 - 1, P61 - 1),
        ];
        for &(x, y) in &wrap_pairs {
            let lx = Fp61Limb32x29::from_u64_checked(x)?;
            let ly = Fp61Limb32x29::from_u64_checked(y)?;
            assert_eq!(lx.mul(ly).to_u64(), m61_mul(x, y));
            assert!(lx.mul(ly).is_canonical());
            assert_eq!(lx.add(ly).to_u64(), m61_add(x, y));
            assert!(lx.add(ly).is_canonical());
        }
        let carry_a = Fp61Limb32x29 {
            lo: MASK32_LIMB,
            hi: MASK29_LIMB - 1,
        };
        assert!(carry_a.is_canonical());
        let carry_b = Fp61Limb32x29::from_u64_checked(1u64 << 32)?;
        assert_eq!(carry_a.add(carry_b).to_u64(), 0);
        assert_eq!(
            Fp61Ext2Vec4Mirror::from_vec4([MASK32_LIMB, MASK29_LIMB, 0, 0]),
            Err(WebGpuProverError::NonCanonicalLimb)
        );
        assert_eq!(
            Fp61Ext2Vec4Mirror::from_vec4([0, 0x2000_0000, 0, 0]),
            Err(WebGpuProverError::NonCanonicalLimb)
        );
        Ok(())
    }

    #[test]
    fn fp61_ext2_vec4_mirror_bit_exact_randomized() -> Result<(), WebGpuProverError> {
        let mut rng = 0x51C0_3229_E2F1_2026u64;
        for _ in 0..1_024 {
            let ea = Ext2::new(splitmix64(&mut rng), splitmix64(&mut rng));
            let eb = Ext2::new(splitmix64(&mut rng), splitmix64(&mut rng));
            let ma = Fp61Ext2Vec4Mirror::from_ext2(ea)?;
            let mb = Fp61Ext2Vec4Mirror::from_ext2(eb)?;
            assert_eq!(Fp61Ext2Vec4Mirror::from_vec4(ma.to_vec4())?, ma);
            assert_eq!(ma.add(mb).to_ext2(), ea.add(eb));
            assert_eq!(ma.sub(mb).to_ext2(), ea.sub(eb));
            assert_eq!(ma.mul(mb).to_ext2(), ea.mul(eb));
        }
        Ok(())
    }

    #[test]
    fn zk_sumcheck_wgsl_round_eval_mirror_matches_ext2_oracle() -> Result<(), WebGpuProverError> {
        let mut rng = 0xDECA_FBAD_3229_0001u64;
        for &table_len in &[2usize, 64, 128, 256] {
            let mut pa_ext = Vec::with_capacity(table_len);
            let mut pb_ext = Vec::with_capacity(table_len);
            let mut pa_mir = Vec::with_capacity(table_len);
            let mut pb_mir = Vec::with_capacity(table_len);
            for _ in 0..table_len {
                let ea = Ext2::new(splitmix64(&mut rng), splitmix64(&mut rng));
                let eb = Ext2::new(splitmix64(&mut rng), splitmix64(&mut rng));
                pa_ext.push(ea);
                pb_ext.push(eb);
                pa_mir.push(Fp61Ext2Vec4Mirror::from_ext2(ea)?);
                pb_mir.push(Fp61Ext2Vec4Mirror::from_ext2(eb)?);
            }
            let rho_ext = Ext2::new(splitmix64(&mut rng), splitmix64(&mut rng));
            let rho_mir = Fp61Ext2Vec4Mirror::from_ext2(rho_ext)?;
            let mask_ext = [
                Ext2::new(splitmix64(&mut rng), splitmix64(&mut rng)),
                Ext2::new(splitmix64(&mut rng), splitmix64(&mut rng)),
                Ext2::new(splitmix64(&mut rng), splitmix64(&mut rng)),
                Ext2::new(splitmix64(&mut rng), splitmix64(&mut rng)),
            ];
            let mask_mir = [
                Fp61Ext2Vec4Mirror::from_ext2(mask_ext[0])?,
                Fp61Ext2Vec4Mirror::from_ext2(mask_ext[1])?,
                Fp61Ext2Vec4Mirror::from_ext2(mask_ext[2])?,
                Fp61Ext2Vec4Mirror::from_ext2(mask_ext[3])?,
            ];

            let half = table_len >> 1;
            let mut ref_unmasked = [Ext2::ZERO; 4];
            for i in 0..half {
                let a0 = pa_ext[i];
                let a1 = pa_ext[i + half];
                let b0 = pb_ext[i];
                let b1 = pb_ext[i + half];
                let da = a1.sub(a0);
                let db = b1.sub(b0);
                let a2 = a1.add(da);
                let b2 = b1.add(db);
                let a3 = a2.add(da);
                let b3 = b2.add(db);
                ref_unmasked[0] = ref_unmasked[0].add(a0.mul(b0));
                ref_unmasked[1] = ref_unmasked[1].add(a1.mul(b1));
                ref_unmasked[2] = ref_unmasked[2].add(a2.mul(b2));
                ref_unmasked[3] = ref_unmasked[3].add(a3.mul(b3));
            }

            let got_unmasked =
                zk_sumcheck_wgsl_round_eval_mirror(&pa_mir, &pb_mir, None, rho_mir)?;
            for k in 0..4usize {
                assert_eq!(got_unmasked[k].to_ext2(), ref_unmasked[k]);
            }

            let got_masked =
                zk_sumcheck_wgsl_round_eval_mirror(&pa_mir, &pb_mir, Some(&mask_mir), rho_mir)?;
            for k in 0..4usize {
                let expected = ref_unmasked[k].add(rho_ext.mul(mask_ext[k]));
                assert_eq!(got_masked[k].to_ext2(), expected);
            }
        }
        Ok(())
    }
}