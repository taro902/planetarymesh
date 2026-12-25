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

    fn splitmix64(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn rand_ext2(rng: &mut u64) -> Ext2 {
        Ext2::new(splitmix64(rng), splitmix64(rng))
    }

    #[test]
    fn prop_ext2_field_axioms_comm_assoc_distrib() {
        let mut rng = 0xE2F1_E1D0_9876_5432u64;
        for _ in 0..1_024 {
            let a = rand_ext2(&mut rng);
            let b = rand_ext2(&mut rng);
            let c = rand_ext2(&mut rng);

            assert!(a.c0 < P61 && a.c1 < P61);
            assert_eq!(a.add(b), b.add(a));
            assert_eq!(a.add(b).add(c), a.add(b.add(c)));
            assert_eq!(a.add(Ext2::ZERO), a);
            assert_eq!(a.add(a.neg()), Ext2::ZERO);
            assert_eq!(a.sub(b), a.add(b.neg()));

            assert_eq!(a.mul(b), b.mul(a));
            assert_eq!(a.mul(b).mul(c), a.mul(b.mul(c)));
            assert_eq!(a.mul(Ext2::ONE), a);
            assert_eq!(a.mul(Ext2::ZERO), Ext2::ZERO);
            assert_eq!(a.mul(b.add(c)), a.mul(b).add(a.mul(c)));
            assert_eq!(a.sqr(), a.mul(a));
            assert_eq!(a.mul_i(), a.mul(I_UNIT));
            assert_eq!(I_UNIT.sqr(), Ext2::new(P61 - 1, 0));
        }
    }

    #[test]
    fn prop_ext2_multiplicative_inverse_and_batch_invert() {
        assert_eq!(Ext2::ZERO.inv(), None);
        assert_eq!(Ext2::ONE.inv(), Some(Ext2::ONE));
        assert_eq!(I_UNIT.inv(), Some(I_UNIT.neg()));
        let mut empty: Vec<Ext2> = Vec::new();
        assert!(batch_invert(&mut empty));

        let mut with_zero = alloc::vec![Ext2::ONE, Ext2::ZERO, I_UNIT];
        assert!(!batch_invert(&mut with_zero));

        let mut rng = 0x1A2B_3C4D_5E6F_7081u64;
        for _ in 0..512 {
            let mut x = rand_ext2(&mut rng);
            if x.is_zero() {
                x = Ext2::ONE;
            }
            let Some(inv) = x.inv() else {
                assert!(core::hint::black_box(false));
                return;
            };
            assert_eq!(x.mul(inv), Ext2::ONE);
            assert_eq!(inv.mul(x), Ext2::ONE);
            assert!(inv.c0 < P61 && inv.c1 < P61);
        }
    }

    #[test]
    fn prop_ext2_canonical_p61_and_overflow_extremes() {
        assert_eq!(m61_reduce_u64(P61), 0);
        assert_eq!(m61_reduce_u64(P61 + 1), 1);
        assert_eq!(m61_reduce_u64(u64::MAX), 7);
        assert_eq!(m61_reduce_u128(u128::MAX), 63);
        assert_eq!(m61_mul(P61 - 1, P61 - 1), 1);
        assert_eq!(m61_mul(u64::MAX, u64::MAX), 49);
        assert_eq!(m61_add(P61, P61), 0);
        assert_eq!(m61_sub(0, P61), 0);
        assert_eq!(m61_inv(0), 0);
        assert_eq!(Ext2::new(P61, P61), Ext2::ZERO);
        assert_eq!(Ext2::from_i64(i64::MIN).add(Ext2::from_i64(i64::MAX)), Ext2::from_i64(-1));
        assert_eq!(m61_mul(2, INV_2_M61), 1);
        assert_eq!(m61_mul(4, INV_4_M61), 1);

        let mut bad0 = [0u8; 16];
        bad0[..8].copy_from_slice(&P61.to_le_bytes());
        assert_eq!(Ext2::from_le_bytes(bad0), None);
        let mut bad1 = [0u8; 16];
        bad1[8..].copy_from_slice(&P61.to_le_bytes());
        assert_eq!(Ext2::from_le_bytes(bad1), None);
        let sample = Ext2::new(P61 - 1, 123_456_789);
        assert_eq!(Ext2::from_le_bytes(sample.to_le_bytes()), Some(sample));
        assert_eq!(Ext2::primitive_root(0), None);
        assert_eq!(Ext2::primitive_root(63), None);
    }

    #[test]
    fn prop_ext2_ntt_roundtrip_and_linearity() {
        assert!(!ntt_forward(&mut []));
        assert!(!ntt_forward(&mut [Ext2::ONE]));
        assert!(!ntt_forward(&mut [Ext2::ONE; 3]));
        assert!(!ntt_inverse(&mut [Ext2::ONE; 6]));

        let mut rng = 0x7777_8888_9999_AAAAu64;
        for log2_n in 1..=8u32 {
            let n = 1usize << log2_n;
            let mut x = Vec::with_capacity(n);
            let mut y = Vec::with_capacity(n);
            for _ in 0..n {
                x.push(rand_ext2(&mut rng));
                y.push(rand_ext2(&mut rng));
            }
            let a = rand_ext2(&mut rng);
            let b = rand_ext2(&mut rng);

            let mut comb: Vec<Ext2> = x
                .iter()
                .zip(y.iter())
                .map(|(xi, yi)| a.mul(*xi).add(b.mul(*yi)))
                .collect();
            let mut nx = x.clone();
            let mut ny = y.clone();
            assert!(ntt_forward(&mut nx));
            assert!(ntt_forward(&mut ny));
            assert!(ntt_forward(&mut comb));
            for i in 0..n {
                assert_eq!(comb[i], a.mul(nx[i]).add(b.mul(ny[i])));
            }
            assert!(ntt_inverse(&mut nx));
            assert_eq!(nx, x);
        }
    }

    #[test]
    fn prop_ext2_ntt_convolution_theorem() {
        let n = 32usize;
        let mut rng = 0xC047_0107_1122_3344u64;
        let a: Vec<Ext2> = (0..n).map(|_| rand_ext2(&mut rng)).collect();
        let b: Vec<Ext2> = (0..n).map(|_| rand_ext2(&mut rng)).collect();
        let mut expected = alloc::vec![Ext2::ZERO; n];
        for i in 0..n {
            for j in 0..n {
                let idx = (i + j) % n;
                expected[idx] = expected[idx].add(a[i].mul(b[j]));
            }
        }
        let mut fa = a;
        let mut fb = b;
        assert!(ntt_forward(&mut fa));
        assert!(ntt_forward(&mut fb));
        let mut fc: Vec<Ext2> = fa.iter().zip(fb.iter()).map(|(x, y)| x.mul(*y)).collect();
        assert!(ntt_inverse(&mut fc));
        assert_eq!(fc, expected);
    }
}