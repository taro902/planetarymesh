#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
#[repr(C)]
pub struct Ext2 {
    pub c0: u64,
    pub c1: u64,
}

pub const P61: u64 = 0x1FFF_FFFF_FFFF_FFFF;
pub const INV_2_M61: u64 = 1u64 << 60;
pub const INV_4_M61: u64 = 1u64 << 59;
pub const OMEGA_62: Ext2 = Ext2 {
    c0: 1_649_274_078_120_318_132,
    c1: 1_985_410_294_053_884_626,
};
pub const I_UNIT: Ext2 = Ext2 { c0: 0, c1: 1 };

#[inline]
pub const fn m61_reduce_u64(x: u64) -> u64 {
    let s1 = (x & P61) + (x >> 61);
    let carry = (s1 + 1) >> 61;
    (s1 + carry) & P61
}

#[inline]
pub const fn m61_reduce_u128(x: u128) -> u64 {
    let p = P61 as u128;
    let s1 = (x & p) + (x >> 61);
    let s2 = ((s1 & p) + (s1 >> 61)) as u64;
    let carry = (s2 + 1) >> 61;
    (s2 + carry) & P61
}

#[inline]
pub const fn m61_add(a: u64, b: u64) -> u64 {
    m61_reduce_u64(m61_reduce_u64(a) + m61_reduce_u64(b))
}

#[inline]
pub const fn m61_sub(a: u64, b: u64) -> u64 {
    m61_reduce_u64(m61_reduce_u64(a) + P61 - m61_reduce_u64(b))
}

#[inline]
pub const fn m61_mul(a: u64, b: u64) -> u64 {
    m61_reduce_u128((m61_reduce_u64(a) as u128) * (m61_reduce_u64(b) as u128))
}

#[inline]
pub const fn m61_from_i64(v: i64) -> u64 {
    if v >= 0 {
        m61_reduce_u64(v as u64)
    } else {
        let mag = m61_reduce_u64(v.unsigned_abs());
        m61_sub(0, mag)
    }
}

#[inline]
const fn m61_sqrn(mut x: u64, n: u32) -> u64 {
    let mut idx = 0u32;
    while idx < n {
        x = m61_mul(x, x);
        idx += 1;
    }
    x
}

pub const fn m61_inv(x_in: u64) -> u64 {
    let x = m61_reduce_u64(x_in);
    let x2 = m61_mul(m61_sqrn(x, 1), x);
    let x3 = m61_mul(m61_sqrn(x2, 1), x);
    let x6 = m61_mul(m61_sqrn(x3, 3), x3);
    let x7 = m61_mul(m61_sqrn(x6, 1), x);
    let x14 = m61_mul(m61_sqrn(x7, 7), x7);
    let x28 = m61_mul(m61_sqrn(x14, 14), x14);
    let x29 = m61_mul(m61_sqrn(x28, 1), x);
    let x58 = m61_mul(m61_sqrn(x29, 29), x29);
    let x59 = m61_mul(m61_sqrn(x58, 1), x);
    m61_mul(m61_sqrn(x59, 2), x)
}

impl Ext2 {
    pub const ZERO: Self = Self { c0: 0, c1: 0 };
    pub const ONE: Self = Self { c0: 1, c1: 0 };

    #[inline]
    pub const fn new(c0: u64, c1: u64) -> Self {
        Self {
            c0: m61_reduce_u64(c0),
            c1: m61_reduce_u64(c1),
        }
    }

    #[inline]
    pub const fn from_base(c0: u64) -> Self {
        Self {
            c0: m61_reduce_u64(c0),
            c1: 0,
        }
    }

    #[inline]
    pub const fn from_i64(v: i64) -> Self {
        Self {
            c0: m61_from_i64(v),
            c1: 0,
        }
    }

    #[inline]
    pub const fn is_zero(self) -> bool {
        self.c0 == 0 && self.c1 == 0
    }

    #[inline]
    pub const fn add(self, rhs: Self) -> Self {
        Self {
            c0: m61_add(self.c0, rhs.c0),
            c1: m61_add(self.c1, rhs.c1),
        }
    }

    #[inline]
    pub const fn sub(self, rhs: Self) -> Self {
        Self {
            c0: m61_sub(self.c0, rhs.c0),
            c1: m61_sub(self.c1, rhs.c1),
        }
    }

    #[inline]
    pub const fn neg(self) -> Self {
        Self {
            c0: m61_sub(0, self.c0),
            c1: m61_sub(0, self.c1),
        }
    }

    #[inline]
    pub const fn mul(self, rhs: Self) -> Self {
        let t0 = m61_mul(self.c0, rhs.c0);
        let t1 = m61_mul(self.c1, rhs.c1);
        let sa = m61_add(self.c0, self.c1);
        let sb = m61_add(rhs.c0, rhs.c1);
        let t2 = m61_mul(sa, sb);
        Self {
            c0: m61_sub(t0, t1),
            c1: m61_sub(t2, m61_add(t0, t1)),
        }
    }

    #[inline]
    pub const fn sqr(self) -> Self {
        let sa = m61_add(self.c0, self.c1);
        let da = m61_sub(self.c0, self.c1);
        let p01 = m61_mul(self.c0, self.c1);
        Self {
            c0: m61_mul(sa, da),
            c1: m61_add(p01, p01),
        }
    }

    #[inline]
    pub const fn scale(self, s: u64) -> Self {
        let sr = m61_reduce_u64(s);
        Self {
            c0: m61_mul(self.c0, sr),
            c1: m61_mul(self.c1, sr),
        }
    }

    #[inline]
    pub const fn mul_i(self) -> Self {
        Self {
            c0: m61_sub(0, self.c1),
            c1: self.c0,
        }
    }

    #[inline]
    pub const fn inv(self) -> Option<Self> {
        let norm = m61_add(m61_mul(self.c0, self.c0), m61_mul(self.c1, self.c1));
        if norm == 0 {
            return None;
        }
        let inv_n = m61_inv(norm);
        Some(Self {
            c0: m61_mul(self.c0, inv_n),
            c1: m61_mul(m61_sub(0, self.c1), inv_n),
        })
    }

    pub const fn pow_u64(self, mut exp: u64) -> Self {
        let mut acc = Self::ONE;
        let mut base = self;
        while exp > 0 {
            if (exp & 1) != 0 {
                acc = acc.mul(base);
            }
            base = base.sqr();
            exp >>= 1;
        }
        acc
    }

    pub const fn pow2(self, squarings: u32) -> Self {
        let mut acc = self;
        let mut idx = 0u32;
        while idx < squarings {
            acc = acc.sqr();
            idx += 1;
        }
        acc
    }

    pub const fn primitive_root(log2_n: u32) -> Option<Self> {
        if log2_n == 0 || log2_n > 62 {
            return None;
        }
        Some(OMEGA_62.pow2(62 - log2_n))
    }

    #[inline]
    pub const fn to_le_bytes(self) -> [u8; 16] {
        let b0 = self.c0.to_le_bytes();
        let b1 = self.c1.to_le_bytes();
        [
            b0[0], b0[1], b0[2], b0[3], b0[4], b0[5], b0[6], b0[7],
            b1[0], b1[1], b1[2], b1[3], b1[4], b1[5], b1[6], b1[7],
        ]
    }

    #[inline]
    pub const fn from_le_bytes(b: [u8; 16]) -> Option<Self> {
        let c0 = u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
        let c1 = u64::from_le_bytes([b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]]);
        if c0 >= P61 || c1 >= P61 {
            return None;
        }
        Some(Self { c0, c1 })
    }
}

pub fn batch_invert(elems: &mut [Ext2]) -> bool {
    let n = elems.len();
    if n == 0 {
        return true;
    }
    let mut prefixes = alloc::vec::Vec::with_capacity(n);
    let mut acc = Ext2::ONE;
    for &e in elems.iter() {
        if e.is_zero() {
            return false;
        }
        acc = acc.mul(e);
        prefixes.push(acc);
    }
    let Some(mut inv_acc) = acc.inv() else {
        return false;
    };
    let mut idx = n;
    while idx > 1 {
        idx -= 1;
        let orig = elems[idx];
        elems[idx] = inv_acc.mul(prefixes[idx - 1]);
        inv_acc = inv_acc.mul(orig);
    }
    elems[0] = inv_acc;
    true
}

fn bit_reverse_permute(buf: &mut [Ext2], log2_n: u32) {
    let n = buf.len();
    for idx in 0..n {
        let mut rev = 0usize;
        for bit in 0..log2_n {
            rev = (rev << 1) | ((idx >> bit) & 1);
        }
        if idx < rev {
            buf.swap(idx, rev);
        }
    }
}

fn ntt_core(buf: &mut [Ext2], inverse: bool) -> bool {
    let n = buf.len();
    if n < 2 || !n.is_power_of_two() {
        return false;
    }
    let log2_n = n.trailing_zeros();
    if log2_n > 62 {
        return false;
    }
    bit_reverse_permute(buf, log2_n);
    let mut stage_log = 1u32;
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let Some(root_fwd) = Ext2::primitive_root(stage_log) else {
            return false;
        };
        let wlen = if inverse {
            let Some(inv_r) = root_fwd.inv() else {
                return false;
            };
            inv_r
        } else {
            root_fwd
        };
        let mut start = 0usize;
        while start < n {
            let mut w_cur = Ext2::ONE;
            for j in 0..half {
                let ev = buf[start + j];
                let od = buf[start + j + half].mul(w_cur);
                buf[start + j] = ev.add(od);
                buf[start + j + half] = ev.sub(od);
                w_cur = w_cur.mul(wlen);
            }
            start += len;
        }
        len <<= 1;
        stage_log += 1;
    }
    if inverse {
        let inv_n = m61_inv(n as u64);
        for elem in buf.iter_mut() {
            *elem = elem.scale(inv_n);
        }
    }
    true
}

pub fn ntt_forward(buf: &mut [Ext2]) -> bool {
    ntt_core(buf, false)
}

pub fn ntt_inverse(buf: &mut [Ext2]) -> bool {
    ntt_core(buf, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    #[test]
    fn ext2_roots_batch_inv_and_ntt_roundtrip() {
        assert_eq!(OMEGA_62.pow2(61), Ext2::new(P61 - 1, 0));
        assert_eq!(OMEGA_62.pow2(62), Ext2::ONE);
        assert_eq!(Ext2::primitive_root(2), Some(I_UNIT));
        assert_eq!(
            Ext2::primitive_root(20),
            Some(Ext2::new(2_012_373_484_684_548_776, 1_762_625_266_934_443_452))
        );

        let mut vals = Vec::new();
        for i in 1u64..=32 {
            vals.push(Ext2::new(i * 19 + 7, i * 37 + 11));
        }
        let orig = vals.clone();
        assert!(batch_invert(&mut vals));
        for (a, b) in orig.iter().zip(vals.iter()) {
            assert_eq!(a.mul(*b), Ext2::ONE);
        }

        let mut poly = Vec::new();
        for i in 0u64..128 {
            poly.push(Ext2::new(i * 13 + 3, i * 29 + 5));
        }
        let saved = poly.clone();
        assert!(ntt_forward(&mut poly));
        assert!(ntt_inverse(&mut poly));
        assert_eq!(poly, saved);
    }
}