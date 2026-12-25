use alloc::vec;
use alloc::vec::Vec;

use crate::{IvcError, NU_VARS, P61};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct Fp61(u64);

impl Fp61 {
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(1);
    pub const INV_4: Self = Self(1u64 << 59);

    pub const fn from_canonical(v: u64) -> Option<Self> {
        if v < P61 {
            Some(Self(v))
        } else {
            None
        }
    }

    pub const fn from_u64_reduced(v: u64) -> Self {
        let s0 = (v & P61) + (v >> 61);
        let s1 = (s0 & P61) + (s0 >> 61);
        Self((s1 + ((s1 + 1) >> 61)) & P61)
    }

    pub const fn from_u256_limbs_reduced(w0: u64, w1: u64, w2: u64, w3: u64) -> Self {
        let acc = (w0 as u128)
            + ((w1 as u128) << 3)
            + ((w2 as u128) << 6)
            + ((w3 as u128) << 9);
        let p = P61 as u128;
        let s0 = (acc & p) + (acc >> 61);
        let s1 = ((s0 & p) + (s0 >> 61)) as u64;
        Self((s1 + ((s1 + 1) >> 61)) & P61)
    }

    pub const fn raw(self) -> u64 {
        self.0
    }

    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub const fn add(self, rhs: Self) -> Self {
        let sum = self.0 + rhs.0;
        let s = (sum & P61) + (sum >> 61);
        Self((s + ((s + 1) >> 61)) & P61)
    }

    pub const fn sub(self, rhs: Self) -> Self {
        let sum = self.0 + (P61 - rhs.0);
        let s = (sum & P61) + (sum >> 61);
        Self((s + ((s + 1) >> 61)) & P61)
    }

    pub const fn neg(self) -> Self {
        let s = P61 - self.0;
        Self((s + ((s + 1) >> 61)) & P61)
    }

    pub const fn mul(self, rhs: Self) -> Self {
        let prod = (self.0 as u128) * (rhs.0 as u128);
        let p = P61 as u128;
        let s0 = (prod & p) + (prod >> 61);
        let s1 = ((s0 & p) + (s0 >> 61)) as u64;
        Self((s1 + ((s1 + 1) >> 61)) & P61)
    }

    pub const fn to_le_bytes(self) -> [u8; 8] {
        self.0.to_le_bytes()
    }

    pub const fn from_le_bytes(bytes: [u8; 8]) -> Result<Self, IvcError> {
        match Self::from_canonical(u64::from_le_bytes(bytes)) {
            Some(v) => Ok(v),
            None => Err(IvcError::NonCanonicalFieldElement),
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[repr(C)]
pub struct Fp61Ext2 {
    pub c0: Fp61,
    pub c1: Fp61,
}

impl Fp61Ext2 {
    pub const ZERO: Self = Self {
        c0: Fp61::ZERO,
        c1: Fp61::ZERO,
    };
    pub const ONE: Self = Self {
        c0: Fp61::ONE,
        c1: Fp61::ZERO,
    };
    pub const I_UNIT: Self = Self {
        c0: Fp61::ZERO,
        c1: Fp61::ONE,
    };
    pub const INV_4: Self = Self {
        c0: Fp61::INV_4,
        c1: Fp61::ZERO,
    };

    pub const OMEGA_2048: Self = Self {
        c0: Fp61(993_423_666_724_940_640),
        c1: Fp61(212_850_265_319_495_583),
    };
    pub const OMEGA_512: Self = Self {
        c0: Fp61(1_162_924_952_062_003_402),
        c1: Fp61(1_009_680_593_068_264_951),
    };
    pub const OMEGA_128: Self = Self {
        c0: Fp61(459_451_661_878_738_420),
        c1: Fp61(1_281_498_681_413_237_723),
    };
    pub const OMEGA_32: Self = Self {
        c0: Fp61(697_323_983_679_957_246),
        c1: Fp61(83_304_533_336_094_567),
    };

    pub const fn new(c0: Fp61, c1: Fp61) -> Self {
        Self { c0, c1 }
    }

    pub const fn is_zero(self) -> bool {
        self.c0.is_zero() && self.c1.is_zero()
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

    pub const fn mul(self, rhs: Self) -> Self {
        let t0 = self.c0.mul(rhs.c0);
        let t1 = self.c1.mul(rhs.c1);
        let t2 = self.c0.add(self.c1).mul(rhs.c0.add(rhs.c1));
        Self {
            c0: t0.sub(t1),
            c1: t2.sub(t0).sub(t1),
        }
    }

    pub const fn mul_i(self) -> Self {
        Self {
            c0: self.c1.neg(),
            c1: self.c0,
        }
    }

    pub const fn mul_base(self, s: Fp61) -> Self {
        Self {
            c0: self.c0.mul(s),
            c1: self.c1.mul(s),
        }
    }

    pub const fn sqr(self) -> Self {
        let c0 = self.c0.add(self.c1).mul(self.c0.sub(self.c1));
        let p = self.c0.mul(self.c1);
        Self { c0, c1: p.add(p) }
    }

    pub const fn pow(self, mut exp: u64) -> Self {
        let mut res = Self::ONE;
        let mut base = self;
        while exp > 0 {
            if (exp & 1) == 1 {
                res = res.mul(base);
            }
            base = base.sqr();
            exp >>= 1;
        }
        res
    }

    pub const fn to_le_bytes(self) -> [u8; 16] {
        let b0 = self.c0.to_le_bytes();
        let b1 = self.c1.to_le_bytes();
        [
            b0[0], b0[1], b0[2], b0[3], b0[4], b0[5], b0[6], b0[7],
            b1[0], b1[1], b1[2], b1[3], b1[4], b1[5], b1[6], b1[7],
        ]
    }

    pub const fn from_le_bytes(bytes: [u8; 16]) -> Result<Self, IvcError> {
        let b0 = [
            bytes[0], bytes[1], bytes[2], bytes[3],
            bytes[4], bytes[5], bytes[6], bytes[7],
        ];
        let b1 = [
            bytes[8], bytes[9], bytes[10], bytes[11],
            bytes[12], bytes[13], bytes[14], bytes[15],
        ];
        let c0 = match Fp61::from_le_bytes(b0) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        let c1 = match Fp61::from_le_bytes(b1) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        Ok(Self { c0, c1 })
    }
}

pub fn ntt_radix2(coeffs: &[Fp61Ext2], domain_size: usize, omega: Fp61Ext2) -> Vec<Fp61Ext2> {
    if domain_size == 0 || !domain_size.is_power_of_two() {
        return Vec::new();
    }
    let mut a = vec![Fp61Ext2::ZERO; domain_size];
    let copy_len = coeffs.len().min(domain_size);
    a[..copy_len].copy_from_slice(&coeffs[..copy_len]);

    let mut j = 0usize;
    for i in 1..domain_size {
        let mut bit = domain_size >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            a.swap(i, j);
        }
    }

    let mut len = 2usize;
    while len <= domain_size {
        let wlen = omega.pow((domain_size / len) as u64);
        let half = len / 2;
        let mut i = 0usize;
        while i < domain_size {
            let mut w = Fp61Ext2::ONE;
            for k in 0..half {
                let u = a[i + k];
                let v = a[i + k + half].mul(w);
                a[i + k] = u.add(v);
                a[i + k + half] = u.sub(v);
                w = w.mul(wlen);
            }
            i += len;
        }
        len <<= 1;
    }
    a
}

pub const fn basefold_4_weights(ra: Fp61Ext2, rb: Fp61Ext2) -> [Fp61Ext2; 4] {
    let one_m_a = Fp61Ext2::ONE.sub(ra);
    let one_m_b = Fp61Ext2::ONE.sub(rb);
    [
        one_m_a.mul(one_m_b),
        ra.mul(one_m_b),
        one_m_a.mul(rb),
        ra.mul(rb),
    ]
}

pub fn basefold_4to1_coeffs(
    coeffs: &[Fp61Ext2],
    ra: Fp61Ext2,
    rb: Fp61Ext2,
) -> Vec<Fp61Ext2> {
    let w = basefold_4_weights(ra, rb);
    let out_len = coeffs.len() / 4;
    let mut out = Vec::with_capacity(out_len);
    for k in 0..out_len {
        let base = k * 4;
        let folded = w[0]
            .mul(coeffs[base])
            .add(w[1].mul(coeffs[base + 1]))
            .add(w[2].mul(coeffs[base + 2]))
            .add(w[3].mul(coeffs[base + 3]));
        out.push(folded);
    }
    out
}

pub const fn basefold_4to1_coset(
    coset: [Fp61Ext2; 4],
    x_inv: Fp61Ext2,
    ra: Fp61Ext2,
    rb: Fp61Ext2,
) -> Fp61Ext2 {
    let w = basefold_4_weights(ra, rb);
    let t02_p = coset[0].add(coset[2]);
    let t02_m = coset[0].sub(coset[2]);
    let t13_p = coset[1].add(coset[3]);
    let t13_m = coset[1].sub(coset[3]);
    let i_t13_m = t13_m.mul_i();

    let s0 = t02_p.add(t13_p).mul_base(Fp61::INV_4);
    let s1 = t02_m.sub(i_t13_m).mul_base(Fp61::INV_4);
    let s2 = t02_p.sub(t13_p).mul_base(Fp61::INV_4);
    let s3 = t02_m.add(i_t13_m).mul_base(Fp61::INV_4);

    let x_inv2 = x_inv.sqr();
    let x_inv3 = x_inv2.mul(x_inv);

    w[0].mul(s0)
        .add(w[1].mul(s1.mul(x_inv)))
        .add(w[2].mul(s2.mul(x_inv2)))
        .add(w[3].mul(s3.mul(x_inv3)))
}

pub const fn eval_poly_4(coeffs: &[Fp61Ext2; 4], x: Fp61Ext2) -> Fp61Ext2 {
    let acc = coeffs[3].mul(x).add(coeffs[2]);
    let acc = acc.mul(x).add(coeffs[1]);
    acc.mul(x).add(coeffs[0])
}

pub const fn eval_mle_4(coeffs: &[Fp61Ext2; 4], r6: Fp61Ext2, r7: Fp61Ext2) -> Fp61Ext2 {
    let w = basefold_4_weights(r6, r7);
    w[0].mul(coeffs[0])
        .add(w[1].mul(coeffs[1]))
        .add(w[2].mul(coeffs[2]))
        .add(w[3].mul(coeffs[3]))
}

pub fn eq_table(r_vec: &[Fp61Ext2; NU_VARS]) -> Vec<Fp61Ext2> {
    let mut tab = vec![Fp61Ext2::ONE];
    let mut idx = NU_VARS;
    while idx > 0 {
        idx -= 1;
        let rb = r_vec[idx];
        let one_m_r = Fp61Ext2::ONE.sub(rb);
        let mut nxt = Vec::with_capacity(tab.len() * 2);
        for &v in &tab {
            nxt.push(v.mul(one_m_r));
            nxt.push(v.mul(rb));
        }
        tab = nxt;
    }
    tab
}

pub const fn eq_point_eval(r_a: &[Fp61Ext2; NU_VARS], r_b: &[Fp61Ext2; NU_VARS]) -> Fp61Ext2 {
    let mut acc = Fp61Ext2::ONE;
    let mut i = 0;
    while i < NU_VARS {
        let a = r_a[i];
        let b = r_b[i];
        let term = a
            .mul(b)
            .add(Fp61Ext2::ONE.sub(a).mul(Fp61Ext2::ONE.sub(b)));
        acc = acc.mul(term);
        i += 1;
    }
    acc
}

pub fn eval_mle_full(coeffs: &[Fp61Ext2], r_vec: &[Fp61Ext2; NU_VARS]) -> Fp61Ext2 {
    let eq = eq_table(r_vec);
    let mut acc = Fp61Ext2::ZERO;
    let len = coeffs.len().min(eq.len());
    for i in 0..len {
        acc = acc.add(coeffs[i].mul(eq[i]));
    }
    acc
}