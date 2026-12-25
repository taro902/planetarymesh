use crate::{HALF_P61, MpcRssError, P61};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct Fp61(u64);

impl Fp61 {
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(1);
    pub const INV_2: Self = Self(1u64 << 60);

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
        let canon = (s1 + ((s1 + 1) >> 61)) & P61;
        Self(canon)
    }

    pub const fn from_u256_limbs_reduced(w0: u64, w1: u64, w2: u64, w3: u64) -> Self {
        let acc = (w0 as u128)
            + ((w1 as u128) << 3)
            + ((w2 as u128) << 6)
            + ((w3 as u128) << 9);
        let p = P61 as u128;
        let s0 = (acc & p) + (acc >> 61);
        let s1 = ((s0 & p) + (s0 >> 61)) as u64;
        let canon = (s1 + ((s1 + 1) >> 61)) & P61;
        Self(canon)
    }

    pub const fn from_i64(v: i64) -> Self {
        let mag = Self::from_u64_reduced(v.unsigned_abs());
        let neg = mag.neg();
        let mask = 0u64.wrapping_sub(((v >> 63) & 1) as u64);
        Self((mag.0 & !mask) | (neg.0 & mask))
    }

    pub const fn to_signed_centered(self) -> i64 {
        if self.0 <= HALF_P61 {
            self.0 as i64
        } else {
            -((P61 - self.0) as i64)
        }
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
        let non_zero_mask = 0u64.wrapping_sub((self.0 != 0) as u64);
        Self((P61 - self.0) & non_zero_mask)
    }

    pub const fn mul(self, rhs: Self) -> Self {
        let prod = (self.0 as u128) * (rhs.0 as u128);
        let p = P61 as u128;
        let s0 = (prod & p) + (prod >> 61);
        let s1 = ((s0 & p) + (s0 >> 61)) as u64;
        Self((s1 + ((s1 + 1) >> 61)) & P61)
    }

    pub const fn sqr(self) -> Self {
        self.mul(self)
    }

    const fn sqr_n(self, mut n: u32) -> Self {
        let mut r = self;
        while n > 0 {
            r = r.sqr();
            n -= 1;
        }
        r
    }

    pub const fn inv(self) -> Option<Self> {
        if self.0 == 0 {
            return None;
        }
        let t1 = self;
        let t2 = t1.sqr_n(1).mul(t1);
        let t4 = t2.sqr_n(2).mul(t2);
        let t8 = t4.sqr_n(4).mul(t4);
        let t16 = t8.sqr_n(8).mul(t8);
        let t32 = t16.sqr_n(16).mul(t16);
        let t48 = t32.sqr_n(16).mul(t16);
        let t56 = t48.sqr_n(8).mul(t8);
        let t58 = t56.sqr_n(2).mul(t2);
        let t59 = t58.sqr_n(1).mul(t1);
        Some(t59.sqr_n(2).mul(t1))
    }

    pub const fn to_le_bytes(self) -> [u8; 8] {
        self.0.to_le_bytes()
    }

    pub const fn from_le_bytes(bytes: [u8; 8]) -> Result<Self, MpcRssError> {
        let raw = u64::from_le_bytes(bytes);
        match Self::from_canonical(raw) {
            Some(v) => Ok(v),
            None => Err(MpcRssError::NonCanonicalFieldElement),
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

    pub const fn new(c0: Fp61, c1: Fp61) -> Self {
        Self { c0, c1 }
    }

    pub const fn from_base(c0: Fp61) -> Self {
        Self {
            c0,
            c1: Fp61::ZERO,
        }
    }

    pub const fn from_raw_limbs(limbs: [u64; 2]) -> Result<Self, MpcRssError> {
        match (
            Fp61::from_canonical(limbs[0]),
            Fp61::from_canonical(limbs[1]),
        ) {
            (Some(c0), Some(c1)) => Ok(Self { c0, c1 }),
            _ => Err(MpcRssError::NonCanonicalFieldElement),
        }
    }

    pub const fn to_raw_limbs(self) -> [u64; 2] {
        [self.c0.raw(), self.c1.raw()]
    }

    pub const fn is_zero(self) -> bool {
        (self.c0.raw() | self.c1.raw()) == 0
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

    pub const fn mul(self, rhs: Self) -> Self {
        let t0 = self.c0.mul(rhs.c0);
        let t1 = self.c1.mul(rhs.c1);
        let t2 = self.c0.add(self.c1).mul(rhs.c0.add(rhs.c1));
        let c0 = t0.sub(t1);
        let c1 = t2.sub(t0).sub(t1);
        Self { c0, c1 }
    }

    pub const fn mul_base(self, s: Fp61) -> Self {
        Self {
            c0: self.c0.mul(s),
            c1: self.c1.mul(s),
        }
    }

    pub const fn sqr(self) -> Self {
        let c0 = self.c0.add(self.c1).mul(self.c0.sub(self.c1));
        let prod = self.c0.mul(self.c1);
        let c1 = prod.add(prod);
        Self { c0, c1 }
    }

    pub const fn conjugate(self) -> Self {
        Self {
            c0: self.c0,
            c1: self.c1.neg(),
        }
    }

    pub const fn norm(self) -> Fp61 {
        self.c0.sqr().add(self.c1.sqr())
    }

    pub const fn inv(self) -> Option<Self> {
        match self.norm().inv() {
            Some(inv_n) => Some(Self {
                c0: self.c0.mul(inv_n),
                c1: self.c1.neg().mul(inv_n),
            }),
            None => None,
        }
    }

    pub const fn to_le_bytes(self) -> [u8; 16] {
        let b0 = self.c0.to_le_bytes();
        let b1 = self.c1.to_le_bytes();
        [
            b0[0], b0[1], b0[2], b0[3], b0[4], b0[5], b0[6], b0[7],
            b1[0], b1[1], b1[2], b1[3], b1[4], b1[5], b1[6], b1[7],
        ]
    }

    pub const fn from_le_bytes(bytes: [u8; 16]) -> Result<Self, MpcRssError> {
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
