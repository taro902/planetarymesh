pub const PRIME_COUNT: usize = 8;

pub const PRIMES_8: [u32; PRIME_COUNT] = [251, 241, 239, 233, 229, 227, 223, 211];

pub const M4: u64 = 3_368_562_317;
pub const M8: u64 = 8_239_355_544_127_721_383;
pub const M8_HALF: u64 = 4_119_677_772_063_860_691;
pub const MERSENNE_P61: u64 = 0x1FFF_FFFF_FFFF_FFFF;
pub const M8_MOD_P61: u64 = 0x1258_1236_A1E0_CFAA;

pub const GARNER_HALF_THRESHOLDS: [u8; PRIME_COUNT] = [125, 120, 119, 116, 114, 113, 111, 105];

pub const GARNER_PREFIX_PRODUCTS: [u64; PRIME_COUNT] = [
    1,
    251,
    60_491,
    14_457_349,
    3_368_562_317,
    771_400_770_593,
    175_107_974_924_611,
    39_049_078_408_188_253,
];

pub const GARNER_PREFIX_PRODUCTS_MOD_P61: [u64; PRIME_COUNT] = [
    0x1,
    0xFB,
    0xEC4B,
    0xDC_9A05,
    0xC8C8_2E8D,
    0xB3_9B11_A421,
    0x9F42_80A4_8943,
    0x8A_BAEE_0F53_915D,
];

pub const GARNER_INVERSES: [[u32; PRIME_COUNT]; PRIME_COUNT] = [
    [0, 0, 0, 0, 0, 0, 0, 0],
    [217, 0, 0, 0, 0, 0, 0, 0],
    [20, 120, 0, 0, 0, 0, 0, 0],
    [13, 204, 39, 0, 0, 0, 0, 0],
    [177, 210, 23, 172, 0, 0, 0, 0],
    [123, 146, 19, 38, 114, 0, 0, 0],
    [8, 62, 14, 67, 186, 56, 0, 0],
    [153, 204, 98, 48, 129, 66, 88, 0],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GarnerError {
    ResidueOutOfRange {
        prime_index: usize,
        residue: u8,
        modulus: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GarnerOutput {
    pub mixed_radix_digits: [u8; PRIME_COUNT],
    pub is_negative: bool,
    pub unsigned_value: u64,
    pub signed_value: i64,
    pub mersenne61_value: u64,
}

#[must_use]
pub const fn mersenne61_canonicalize(r: u64) -> u64 {
    let carry = (r + 1) >> 61;
    (r + carry) & MERSENNE_P61
}

#[must_use]
pub const fn mersenne61_reduce_u64(x: u64) -> u64 {
    let s1 = (x & MERSENNE_P61) + (x >> 61);
    let s2 = (s1 & MERSENNE_P61) + (s1 >> 61);
    mersenne61_canonicalize(s2)
}

#[must_use]
pub const fn mersenne61_add(a: u64, b: u64) -> u64 {
    let ra = mersenne61_reduce_u64(a);
    let rb = mersenne61_reduce_u64(b);
    let sum = ra + rb;
    let folded = (sum & MERSENNE_P61) + (sum >> 61);
    mersenne61_canonicalize(folded)
}

#[must_use]
pub const fn mersenne61_sub(a: u64, b: u64) -> u64 {
    let ra = mersenne61_reduce_u64(a);
    let rb = mersenne61_reduce_u64(b);
    let sum = ra + (MERSENNE_P61 - rb);
    let folded = (sum & MERSENNE_P61) + (sum >> 61);
    mersenne61_canonicalize(folded)
}

#[must_use]
pub const fn mersenne61_mul(a: u64, b: u64) -> u64 {
    let ra = mersenne61_reduce_u64(a) as u128;
    let rb = mersenne61_reduce_u64(b) as u128;
    let prod = ra * rb;
    let lo = (prod & (MERSENNE_P61 as u128)) as u64;
    let hi = (prod >> 61) as u64;
    let sum = lo + hi;
    let r = (sum & MERSENNE_P61) + (sum >> 61);
    mersenne61_canonicalize(r)
}

#[must_use]
pub const fn encode_i64_residues(value: i64) -> [u8; PRIME_COUNT] {
    let mut out = [0u8; PRIME_COUNT];
    let mut i = 0;
    while i < PRIME_COUNT {
        let p = PRIMES_8[i] as i64;
        out[i] = value.rem_euclid(p) as u8;
        i += 1;
    }
    out
}

#[must_use]
pub const fn compute_mixed_radix_digits(
    residues: [u8; PRIME_COUNT],
) -> Result<[u8; PRIME_COUNT], GarnerError> {
    let mut k = 0;
    while k < PRIME_COUNT {
        if (residues[k] as u32) >= PRIMES_8[k] {
            return Err(GarnerError::ResidueOutOfRange {
                prime_index: k,
                residue: residues[k],
                modulus: PRIMES_8[k],
            });
        }
        k += 1;
    }

    let mut v = [0u32; PRIME_COUNT];
    v[0] = residues[0] as u32;
    let mut i = 1;
    while i < PRIME_COUNT {
        let mi = PRIMES_8[i];
        let mut t = residues[i] as u32;
        let mut j = 0;
        while j < i {
            let diff = t + (2 * mi) - v[j];
            t = (diff * GARNER_INVERSES[i][j]) % mi;
            j += 1;
        }
        v[i] = t;
        i += 1;
    }

    Ok([
        v[0] as u8,
        v[1] as u8,
        v[2] as u8,
        v[3] as u8,
        v[4] as u8,
        v[5] as u8,
        v[6] as u8,
        v[7] as u8,
    ])
}

#[must_use]
pub const fn is_negative_from_digits(digits: &[u8; PRIME_COUNT]) -> bool {
    let mut i = PRIME_COUNT;
    while i > 0 {
        i -= 1;
        if digits[i] > GARNER_HALF_THRESHOLDS[i] {
            return true;
        }
        if digits[i] < GARNER_HALF_THRESHOLDS[i] {
            return false;
        }
    }
    false
}

#[must_use]
pub const fn reconstruct_signed(residues: [u8; PRIME_COUNT]) -> Result<GarnerOutput, GarnerError> {
    let digits = match compute_mixed_radix_digits(residues) {
        Ok(d) => d,
        Err(err) => return Err(err),
    };
    let is_negative = is_negative_from_digits(&digits);

    let mut unsigned_value: u64 = 0;
    let mut m61_acc: u64 = 0;
    let mut i = 0;
    while i < PRIME_COUNT {
        let d = digits[i] as u64;
        unsigned_value += d * GARNER_PREFIX_PRODUCTS[i];
        let term = mersenne61_mul(d, GARNER_PREFIX_PRODUCTS_MOD_P61[i]);
        m61_acc = mersenne61_add(m61_acc, term);
        i += 1;
    }

    let signed_value = if is_negative {
        (unsigned_value as i64) - (M8 as i64)
    } else {
        unsigned_value as i64
    };
    let mersenne61_value = if is_negative {
        mersenne61_sub(m61_acc, M8_MOD_P61)
    } else {
        m61_acc
    };

    Ok(GarnerOutput {
        mixed_radix_digits: digits,
        is_negative,
        unsigned_value,
        signed_value,
        mersenne61_value,
    })
}

const _: () = {
    let mut prod: u64 = 1;
    let mut half_acc: u64 = 0;
    let mut i = 0;
    while i < PRIME_COUNT {
        assert!(GARNER_PREFIX_PRODUCTS[i] == prod);
        assert!(GARNER_PREFIX_PRODUCTS_MOD_P61[i] == prod % MERSENNE_P61);
        half_acc += (GARNER_HALF_THRESHOLDS[i] as u64) * prod;
        prod *= PRIMES_8[i] as u64;
        i += 1;
    }
    assert!(prod == M8);
    assert!(half_acc == M8_HALF);
    assert!(M8_HALF * 2 + 1 == M8);
    assert!(M8 % MERSENNE_P61 == M8_MOD_P61);
    assert!(GARNER_PREFIX_PRODUCTS[4] == M4);

    let mut row = 1;
    while row < PRIME_COUNT {
        let mut col = 0;
        while col < row {
            assert!((PRIMES_8[col] * GARNER_INVERSES[row][col]) % PRIMES_8[row] == 1);
            col += 1;
        }
        row += 1;
    }
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_boundary_sign_cliff_and_m61_projection() {
        let half = M8_HALF as i64;
        let split_k_limit = 8_192i64 * (1i64 << 48);
        let samples = [
            0,
            1,
            -1,
            250,
            251,
            -251,
            split_k_limit,
            -split_k_limit,
            half - 1,
            half,
            -half,
            -half + 1,
        ];
        for &x in &samples {
            let res = encode_i64_residues(x);
            let Ok(out) = reconstruct_signed(res) else {
                assert_eq!(0, 1);
                return;
            };
            assert_eq!(out.signed_value, x);
            assert_eq!(out.is_negative, x < 0);
            let exp_m61 = (x as i128).rem_euclid(MERSENNE_P61 as i128) as u64;
            assert_eq!(out.mersenne61_value, exp_m61);
        }

        assert_eq!(
            reconstruct_signed([251, 0, 0, 0, 0, 0, 0, 0]),
            Err(GarnerError::ResidueOutOfRange {
                prime_index: 0,
                residue: 251,
                modulus: 251,
            })
        );
    }
}
