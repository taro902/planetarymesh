use crate::WebGpuProverError;

pub const P61_U64: u64 = (1u64 << 61) - 1;
pub const LIMB_LO_MASK: u32 = 0x7FFF_FFFF;
pub const LIMB_HI_MASK: u32 = 0x3FFF_FFFF;
pub const MASK16: u32 = 0xFFFF;
pub const MASK15: u32 = 0x7FFF;
pub const MASK13: u32 = 0x1FFF;

pub const OMEGA_14_C0_U64: u64 = 0x1B28_3469_9CED_E929;
pub const OMEGA_14_C1_U64: u64 = 0x06C6_D1B6_AC5D_41A6;
pub const OMEGA_14_INV_C1_U64: u64 = P61_U64 - OMEGA_14_C1_U64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fp61Limb32 {
    pub lo: u32,
    pub hi: u32,
}

impl Fp61Limb32 {
    pub const fn zero() -> Self {
        Self { lo: 0, hi: 0 }
    }

    pub const fn one() -> Self {
        Self { lo: 1, hi: 0 }
    }

    pub const fn from_u32_small(v: u32) -> Self {
        let lo = v & LIMB_LO_MASK;
        let hi = v >> 31;
        Self { lo, hi }
    }

    pub const fn is_canonical(self) -> bool {
        self.lo <= LIMB_LO_MASK
            && self.hi <= LIMB_HI_MASK
            && !(self.lo == LIMB_LO_MASK && self.hi == LIMB_HI_MASK)
    }

    pub const fn norm_u32(lo: u32, hi: u32) -> Self {
        if lo == LIMB_LO_MASK && hi == LIMB_HI_MASK {
            Self { lo: 0, hi: 0 }
        } else {
            Self { lo, hi }
        }
    }

    pub fn from_u64_checked(v: u64) -> Result<Self, WebGpuProverError> {
        if v >= P61_U64 {
            return Err(WebGpuProverError::NonCanonicalLimb);
        }
        let lo = (v as u32) & LIMB_LO_MASK;
        let hi = (v >> 31) as u32;
        Ok(Self { lo, hi })
    }

    pub const fn from_u64_mod(v: u64) -> Self {
        let reduced = v % P61_U64;
        Self {
            lo: (reduced as u32) & LIMB_LO_MASK,
            hi: (reduced >> 31) as u32,
        }
    }

    pub const fn to_u64(self) -> u64 {
        (self.lo as u64) | ((self.hi as u64) << 31)
    }

    pub const fn to_u32_pair(self) -> [u32; 2] {
        [self.lo, self.hi]
    }

    pub fn from_u32_pair(pair: [u32; 2]) -> Result<Self, WebGpuProverError> {
        let cand = Self {
            lo: pair[0],
            hi: pair[1],
        };
        if !cand.is_canonical() {
            return Err(WebGpuProverError::NonCanonicalLimb);
        }
        Ok(cand)
    }

    pub const fn add(self, rhs: Self) -> Self {
        let s_lo = self.lo + rhs.lo;
        let carry = s_lo >> 31;
        let r_lo = s_lo & LIMB_LO_MASK;
        let s_hi = self.hi + rhs.hi + carry;
        let fold = s_hi >> 30;
        let r_hi = s_hi & LIMB_HI_MASK;
        let s_lo2 = r_lo + fold;
        let carry2 = s_lo2 >> 31;
        let f_lo = s_lo2 & LIMB_LO_MASK;
        let f_hi = r_hi + carry2;
        Self::norm_u32(f_lo, f_hi)
    }

    pub const fn neg(self) -> Self {
        if self.lo == 0 && self.hi == 0 {
            Self::zero()
        } else {
            Self {
                lo: LIMB_LO_MASK - self.lo,
                hi: LIMB_HI_MASK - self.hi,
            }
        }
    }

    pub const fn sub(self, rhs: Self) -> Self {
        self.add(rhs.neg())
    }

    pub const fn mul(self, rhs: Self) -> Self {
        let a0 = self.lo & MASK16;
        let a1 = (self.lo >> 16) | ((self.hi & 1) << 15);
        let a2 = (self.hi >> 1) & MASK16;
        let a3 = self.hi >> 17;

        let b0 = rhs.lo & MASK16;
        let b1 = (rhs.lo >> 16) | ((rhs.hi & 1) << 15);
        let b2 = (rhs.hi >> 1) & MASK16;
        let b3 = rhs.hi >> 17;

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

        let c0 = p00 & MASK16;
        let c1 = (p00 >> 16) + (p01 & MASK16) + (p10 & MASK16);
        let c2 = (p01 >> 16) + (p10 >> 16) + (p02 & MASK16) + (p11 & MASK16) + (p20 & MASK16);
        let c3 = (p02 >> 16)
            + (p11 >> 16)
            + (p20 >> 16)
            + (p03 & MASK16)
            + (p12 & MASK16)
            + (p21 & MASK16)
            + (p30 & MASK16);
        let c4 = (p03 >> 16)
            + (p12 >> 16)
            + (p21 >> 16)
            + (p30 >> 16)
            + (p13 & MASK16)
            + (p22 & MASK16)
            + (p31 & MASK16);
        let c5 = (p13 >> 16) + (p22 >> 16) + (p31 >> 16) + (p23 & MASK16) + (p32 & MASK16);
        let c6 = (p23 >> 16) + (p32 >> 16) + (p33 & MASK16);
        let c7 = p33 >> 16;

        let s0 = c0 + (c4 << 3);
        let s1 = c1 + (c5 << 3);
        let s2 = c2 + (c6 << 3);
        let s3 = c3 + (c7 << 3);

        let t0 = s0 & MASK16;
        let s1b = s1 + (s0 >> 16);
        let t1 = s1b & MASK16;
        let s2b = s2 + (s1b >> 16);
        let t2 = s2b & MASK16;
        let s3b = s3 + (s2b >> 16);
        let t3 = s3b & MASK13;
        let top = s3b >> 13;

        let u0 = t0 + top;
        let r0 = u0 & MASK16;
        let u1 = t1 + (u0 >> 16);
        let r1 = u1 & MASK16;
        let u2 = t2 + (u1 >> 16);
        let r2 = u2 & MASK16;
        let u3 = t3 + (u2 >> 16);
        let r3 = u3 & MASK13;
        let top2 = u3 >> 13;

        let lo = r0 | ((r1 & MASK15) << 16);
        let hi = (r1 >> 15) | (r2 << 1) | (r3 << 17);
        if top2 != 0 {
            Self::norm_u32(lo + top2, hi)
        } else {
            Self::norm_u32(lo, hi)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fp61Ext2Limb32 {
    pub c0: Fp61Limb32,
    pub c1: Fp61Limb32,
}

impl Fp61Ext2Limb32 {
    pub const fn zero() -> Self {
        Self {
            c0: Fp61Limb32::zero(),
            c1: Fp61Limb32::zero(),
        }
    }

    pub const fn one() -> Self {
        Self {
            c0: Fp61Limb32::one(),
            c1: Fp61Limb32::zero(),
        }
    }

    pub const fn from_fp61(v: Fp61Limb32) -> Self {
        Self {
            c0: v,
            c1: Fp61Limb32::zero(),
        }
    }

    pub const fn omega_14() -> Self {
        Self {
            c0: Fp61Limb32::from_u64_mod(OMEGA_14_C0_U64),
            c1: Fp61Limb32::from_u64_mod(OMEGA_14_C1_U64),
        }
    }

    pub const fn omega_14_inv() -> Self {
        Self {
            c0: Fp61Limb32::from_u64_mod(OMEGA_14_C0_U64),
            c1: Fp61Limb32::from_u64_mod(OMEGA_14_INV_C1_U64),
        }
    }

    pub const fn add(self, rhs: Self) -> Self {
        Self {
            c0: self.c0.add(rhs.c0),
            c1: self.c1.add(rhs.c1),
        }
    }

    pub const fn sub(self, rhs: Self) -> Self {
        Self {
            c0: self.c0.sub(rhs.c0),
            c1: self.c1.sub(rhs.c1),
        }
    }

    pub const fn neg(self) -> Self {
        Self {
            c0: self.c0.neg(),
            c1: self.c1.neg(),
        }
    }

    pub const fn conjugate(self) -> Self {
        Self {
            c0: self.c0,
            c1: self.c1.neg(),
        }
    }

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

    pub const fn pow_u32(self, mut exp: u32) -> Self {
        let mut acc = Self::one();
        let mut base = self;
        while exp > 0 {
            if (exp & 1) == 1 {
                acc = acc.mul(base);
            }
            base = base.mul(base);
            exp >>= 1;
        }
        acc
    }

    pub const fn to_u32_quad(self) -> [u32; 4] {
        [self.c0.lo, self.c0.hi, self.c1.lo, self.c1.hi]
    }

    pub fn from_u32_quad(q: [u32; 4]) -> Result<Self, WebGpuProverError> {
        Ok(Self {
            c0: Fp61Limb32::from_u32_pair([q[0], q[1]])?,
            c1: Fp61Limb32::from_u32_pair([q[2], q[3]])?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ext2_mul_u128_oracle(a: (u64, u64), b: (u64, u64)) -> (u64, u64) {
        let p = u128::from(P61_U64);
        let ac = (u128::from(a.0) * u128::from(b.0)) % p;
        let bd = (u128::from(a.1) * u128::from(b.1)) % p;
        let c0 = (ac + p - bd) % p;
        let c1 = (u128::from(a.0) * u128::from(b.1) + u128::from(a.1) * u128::from(b.0)) % p;
        (c0 as u64, c1 as u64)
    }

    #[test]
    fn zero_bit_diff_all_corner_values_and_omega14() -> Result<(), WebGpuProverError> {
        let corners: [u64; 10] = [
            0,
            1,
            2,
            (1u64 << 16) - 1,
            1u64 << 16,
            (1u64 << 31) - 1,
            1u64 << 31,
            P61_U64 - 2,
            P61_U64 - 1,
            OMEGA_14_C0_U64,
        ];
        let p = u128::from(P61_U64);
        for &a in &corners {
            let la = Fp61Limb32::from_u64_checked(a)?;
            assert!(la.is_canonical());
            assert_eq!(la.to_u64(), a);
            for &b in &corners {
                let lb = Fp61Limb32::from_u64_checked(b)?;
                let sum = la.add(lb);
                let diff = la.sub(lb);
                let prod = la.mul(lb);
                assert!(sum.is_canonical());
                assert!(diff.is_canonical());
                assert!(prod.is_canonical());
                assert_eq!(sum.to_u64(), ((u128::from(a) + u128::from(b)) % p) as u64);
                assert_eq!(
                    diff.to_u64(),
                    ((u128::from(a) + p - u128::from(b)) % p) as u64
                );
                assert_eq!(prod.to_u64(), ((u128::from(a) * u128::from(b)) % p) as u64);
            }
        }

        let ext_corners: [(u64, u64); 6] = [
            (0, 0),
            (1, 0),
            ((1u64 << 31) - 1, 1u64 << 31),
            (P61_U64 - 1, P61_U64 - 1),
            (OMEGA_14_C0_U64, OMEGA_14_C1_U64),
            (OMEGA_14_C0_U64, OMEGA_14_INV_C1_U64),
        ];
        for &ea in &ext_corners {
            let xa = Fp61Ext2Limb32 {
                c0: Fp61Limb32::from_u64_checked(ea.0)?,
                c1: Fp61Limb32::from_u64_checked(ea.1)?,
            };
            for &eb in &ext_corners {
                let xb = Fp61Ext2Limb32 {
                    c0: Fp61Limb32::from_u64_checked(eb.0)?,
                    c1: Fp61Limb32::from_u64_checked(eb.1)?,
                };
                let got = xa.mul(xb);
                let ref_val = ext2_mul_u128_oracle(ea, eb);
                assert_eq!((got.c0.to_u64(), got.c1.to_u64()), ref_val);
            }
        }

        let w = Fp61Ext2Limb32::omega_14();
        let w_inv = Fp61Ext2Limb32::omega_14_inv();
        assert_eq!(w.mul(w_inv), Fp61Ext2Limb32::one());
        assert_eq!(w.pow_u32(1u32 << 13), Fp61Ext2Limb32::one().neg());
        assert_eq!(w.pow_u32(1u32 << 14), Fp61Ext2Limb32::one());
        Ok(())
    }
}