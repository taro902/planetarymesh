pub const P8_PRIMES: [u32; 8] = [251, 241, 239, 233, 229, 227, 223, 211];
pub const P4_PRIMES: [u32; 4] = [251, 241, 239, 233];
pub const P5_PRIMES: [u32; 5] = [251, 241, 239, 233, 229];

pub const M4_PRODUCT: u64 = 3_368_562_317;
pub const M4_HALF: i64 = 1_684_281_158;
pub const M5_PRODUCT: u64 = 771_400_770_593;
pub const M5_HALF: i64 = 385_700_385_296;
pub const M8_PRODUCT: u64 = 8_239_355_544_127_721_383;
pub const M8_HALF: i64 = 4_119_677_772_063_860_691;

pub const P61_MOD: u64 = 0x1FFF_FFFF_FFFF_FFFF;

pub const HALF_THRESH_4: [u32; 4] = [125, 120, 119, 116];
pub const HALF_THRESH_5: [u32; 5] = [125, 120, 119, 116, 114];

pub const PREFIX_MOD_P61_5: [u64; 5] = [1, 251, 60_491, 14_457_349, 3_368_562_317];

pub const RNS4_MAX_K_INT8: u64 = 102_800;
pub const RNS4_MAX_K_INT4: u64 = 26_316_893;
pub const RNS5_MAX_K_FP16_MANTISSA: u64 = 92_048;
pub const RNS5_MAX_K_INT8: u64 = 23_541_283;
pub const RNS8_MAX_K_FP32_SPLIT: u64 = 8_192;

const GARNER_INV_5: [[u32; 4]; 5] = [
    [0, 0, 0, 0],
    [217, 0, 0, 0],
    [20, 120, 0, 0],
    [13, 204, 39, 0],
    [177, 210, 23, 172],
];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RnsBaseTier {
    Rns4Vec4,
    Rns5Fast,
    Rns8Full,
    RequiresSplitK,
}

pub const fn select_exact_rns_tier(max_abs_a: u64, max_abs_b: u64, k_len: u64) -> RnsBaseTier {
    let Some(ab) = (max_abs_a as u128).checked_mul(max_abs_b as u128) else {
        return RnsBaseTier::RequiresSplitK;
    };
    let Some(prod) = ab.checked_mul(k_len as u128) else {
        return RnsBaseTier::RequiresSplitK;
    };
    if prod <= M4_HALF as u128 {
        RnsBaseTier::Rns4Vec4
    } else if prod <= M5_HALF as u128 {
        RnsBaseTier::Rns5Fast
    } else if prod <= M8_HALF as u128 {
        RnsBaseTier::Rns8Full
    } else {
        RnsBaseTier::RequiresSplitK
    }
}

#[inline]
const fn mod_prime_i64(val: i64, p: u32) -> u32 {
    let p_i64 = p as i64;
    let rem = val % p_i64;
    if rem < 0 {
        (rem + p_i64) as u32
    } else {
        rem as u32
    }
}

#[inline]
const fn m61_red(x: u128) -> u64 {
    let p = P61_MOD as u128;
    let s1 = (x & p) + (x >> 61);
    let s2 = ((s1 & p) + (s1 >> 61)) as u64;
    let carry = (s2 + 1) >> 61;
    (s2 + carry) & P61_MOD
}

pub const fn decompose_rns4(val: i64) -> Option<[u32; 4]> {
    if val < -M4_HALF || val > M4_HALF {
        return None;
    }
    Some([
        mod_prime_i64(val, P4_PRIMES[0]),
        mod_prime_i64(val, P4_PRIMES[1]),
        mod_prime_i64(val, P4_PRIMES[2]),
        mod_prime_i64(val, P4_PRIMES[3]),
    ])
}

pub const fn decompose_rns5(val: i64) -> Option<[u32; 5]> {
    if val < -M5_HALF || val > M5_HALF {
        return None;
    }
    Some([
        mod_prime_i64(val, P5_PRIMES[0]),
        mod_prime_i64(val, P5_PRIMES[1]),
        mod_prime_i64(val, P5_PRIMES[2]),
        mod_prime_i64(val, P5_PRIMES[3]),
        mod_prime_i64(val, P5_PRIMES[4]),
    ])
}

pub const fn garner_mrc_digits_4(residues: [u32; 4]) -> Option<[u32; 4]> {
    let mut idx = 0usize;
    while idx < 4 {
        if residues[idx] >= P4_PRIMES[idx] {
            return None;
        }
        idx += 1;
    }
    let mut v = [0u32; 4];
    v[0] = residues[0];
    let mut i = 1usize;
    while i < 4 {
        let p = P4_PRIMES[i] as i64;
        let mut u = residues[i] as i64;
        let mut j = 0usize;
        while j < i {
            let mut diff = u - (v[j] as i64);
            diff %= p;
            if diff < 0 {
                diff += p;
            }
            u = (diff * (GARNER_INV_5[i][j] as i64)) % p;
            j += 1;
        }
        v[i] = u as u32;
        i += 1;
    }
    Some(v)
}

pub const fn garner_mrc_digits_5(residues: [u32; 5]) -> Option<[u32; 5]> {
    let mut idx = 0usize;
    while idx < 5 {
        if residues[idx] >= P5_PRIMES[idx] {
            return None;
        }
        idx += 1;
    }
    let mut v = [0u32; 5];
    v[0] = residues[0];
    let mut i = 1usize;
    while i < 5 {
        let p = P5_PRIMES[i] as i64;
        let mut u = residues[i] as i64;
        let mut j = 0usize;
        while j < i {
            let mut diff = u - (v[j] as i64);
            diff %= p;
            if diff < 0 {
                diff += p;
            }
            u = (diff * (GARNER_INV_5[i][j] as i64)) % p;
            j += 1;
        }
        v[i] = u as u32;
        i += 1;
    }
    Some(v)
}

pub const fn garner_is_negative_4(v: [u32; 4]) -> bool {
    let mut i = 4usize;
    while i > 0 {
        i -= 1;
        if v[i] > HALF_THRESH_4[i] {
            return true;
        }
        if v[i] < HALF_THRESH_4[i] {
            return false;
        }
    }
    false
}

pub const fn garner_is_negative_5(v: [u32; 5]) -> bool {
    let mut i = 5usize;
    while i > 0 {
        i -= 1;
        if v[i] > HALF_THRESH_5[i] {
            return true;
        }
        if v[i] < HALF_THRESH_5[i] {
            return false;
        }
    }
    false
}

pub const fn reconstruct_rns4_i64(residues: [u32; 4]) -> Option<i64> {
    let Some(v) = garner_mrc_digits_4(residues) else {
        return None;
    };
    let mut val = 0u64;
    let mut prod = 1u64;
    let mut i = 0usize;
    while i < 4 {
        val += (v[i] as u64) * prod;
        prod *= P4_PRIMES[i] as u64;
        i += 1;
    }
    if garner_is_negative_4(v) {
        Some((val as i64) - (M4_PRODUCT as i64))
    } else {
        Some(val as i64)
    }
}

pub const fn reconstruct_rns5_i64(residues: [u32; 5]) -> Option<i64> {
    let Some(v) = garner_mrc_digits_5(residues) else {
        return None;
    };
    let mut val = 0u64;
    let mut prod = 1u64;
    let mut i = 0usize;
    while i < 5 {
        val += (v[i] as u64) * prod;
        prod *= P5_PRIMES[i] as u64;
        i += 1;
    }
    if garner_is_negative_5(v) {
        Some((val as i64) - (M5_PRODUCT as i64))
    } else {
        Some(val as i64)
    }
}

pub const fn project_rns4_to_m61(residues: [u32; 4]) -> Option<u64> {
    let Some(v) = garner_mrc_digits_4(residues) else {
        return None;
    };
    let mut acc = 0u128;
    let mut i = 0usize;
    while i < 4 {
        acc += (v[i] as u128) * (PREFIX_MOD_P61_5[i] as u128);
        i += 1;
    }
    let pos_mod = m61_red(acc);
    if garner_is_negative_4(v) {
        Some(m61_red((pos_mod as u128) + (P61_MOD as u128) - (M4_PRODUCT as u128)))
    } else {
        Some(pos_mod)
    }
}

pub const fn project_rns5_to_m61(residues: [u32; 5]) -> Option<u64> {
    let Some(v) = garner_mrc_digits_5(residues) else {
        return None;
    };
    let mut acc = 0u128;
    let mut i = 0usize;
    while i < 5 {
        acc += (v[i] as u128) * (PREFIX_MOD_P61_5[i] as u128);
        i += 1;
    }
    let pos_mod = m61_red(acc);
    if garner_is_negative_5(v) {
        Some(m61_red((pos_mod as u128) + (P61_MOD as u128) - (M5_PRODUCT as u128)))
    } else {
        Some(pos_mod)
    }
}

pub fn dot_int8_rns4_exact(a: &[i8], b: &[i8]) -> Option<i64> {
    if a.len() != b.len() || (a.len() as u64) > RNS4_MAX_K_INT8 {
        return None;
    }
    let mut acc = [0u64; 4];
    for (&xa, &xb) in a.iter().zip(b.iter()) {
        let pa = xa as i64;
        let pb = xb as i64;
        for c in 0..4 {
            let p = P4_PRIMES[c];
            let ra = mod_prime_i64(pa, p) as u64;
            let rb = mod_prime_i64(pb, p) as u64;
            acc[c] = (acc[c] + ra * rb) % (p as u64);
        }
    }
    reconstruct_rns4_i64([acc[0] as u32, acc[1] as u32, acc[2] as u32, acc[3] as u32])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rns4_and_rns5_exact_bijection_and_m61_projection() {
        assert_eq!(select_exact_rns_tier(128, 128, RNS4_MAX_K_INT8), RnsBaseTier::Rns4Vec4);
        assert_eq!(select_exact_rns_tier(2047, 2047, RNS5_MAX_K_FP16_MANTISSA), RnsBaseTier::Rns5Fast);
        assert_eq!(select_exact_rns_tier(1 << 24, 1 << 24, RNS8_MAX_K_FP32_SPLIT), RnsBaseTier::Rns8Full);

        let rns4_vals = [0, 1, -1, 250, -250, M4_HALF - 1, M4_HALF, -M4_HALF, -M4_HALF + 1];
        for v in rns4_vals {
            let Some(res) = decompose_rns4(v) else {
                assert!(core::hint::black_box(false));
                return;
            };
            assert_eq!(reconstruct_rns4_i64(res), Some(v));
            let expected_m61 = if v >= 0 {
                (v as u64) % P61_MOD
            } else {
                P61_MOD - (v.unsigned_abs() % P61_MOD)
            };
            assert_eq!(project_rns4_to_m61(res), Some(expected_m61 % P61_MOD));
        }

        let rns5_vals = [0, 1, -1, M4_HALF + 1, -(M4_HALF + 1), M5_HALF - 1, M5_HALF, -M5_HALF];
        for v in rns5_vals {
            let Some(res) = decompose_rns5(v) else {
                assert!(core::hint::black_box(false));
                return;
            };
            assert_eq!(reconstruct_rns5_i64(res), Some(v));
            let expected_m61 = if v >= 0 {
                (v as u64) % P61_MOD
            } else {
                P61_MOD - (v.unsigned_abs() % P61_MOD)
            };
            assert_eq!(project_rns5_to_m61(res), Some(expected_m61 % P61_MOD));
        }

        let mut a = [0i8; 256];
        let mut b = [0i8; 256];
        let mut ref_sum = 0i64;
        for i in 0..256 {
            a[i] = ((i as i32 * 13 - 97) % 127) as i8;
            b[i] = ((i as i32 * 29 - 61) % 127) as i8;
            ref_sum += (a[i] as i64) * (b[i] as i64);
        }
        assert_eq!(dot_int8_rns4_exact(&a, &b), Some(ref_sum));
    }

    fn splitmix64(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[test]
    fn prop_rns4_rns5_stress_roundtrip_and_boundaries() {
        let mut rng = 0x51A7_C0DE_4455_6677u64;
        let span4 = (M4_HALF as u128) * 2 + 1;
        let span5 = (M5_HALF as u128) * 2 + 1;
        for _ in 0..2_048 {
            let r4 = splitmix64(&mut rng) as u128;
            let v4 = ((r4 % span4) as i128 - (M4_HALF as i128)) as i64;
            let Some(res4) = decompose_rns4(v4) else {
                assert!(core::hint::black_box(false));
                return;
            };
            assert_eq!(reconstruct_rns4_i64(res4), Some(v4));
            let exp4 = (v4 as i128).rem_euclid(P61_MOD as i128) as u64;
            assert_eq!(project_rns4_to_m61(res4), Some(exp4));

            let r5 = splitmix64(&mut rng) as u128;
            let v5 = ((r5 % span5) as i128 - (M5_HALF as i128)) as i64;
            let Some(res5) = decompose_rns5(v5) else {
                assert!(core::hint::black_box(false));
                return;
            };
            assert_eq!(reconstruct_rns5_i64(res5), Some(v5));
            let exp5 = (v5 as i128).rem_euclid(P61_MOD as i128) as u64;
            assert_eq!(project_rns5_to_m61(res5), Some(exp5));
        }
        assert_eq!(decompose_rns4(M4_HALF + 1), None);
        assert_eq!(decompose_rns4(-M4_HALF - 1), None);
        assert_eq!(decompose_rns5(M5_HALF + 1), None);
        assert_eq!(decompose_rns5(-M5_HALF - 1), None);
        assert_eq!(reconstruct_rns4_i64([251, 0, 0, 0]), None);
        assert_eq!(reconstruct_rns5_i64([0, 0, 0, 0, 229]), None);
    }

    #[test]
    fn prop_rns_tier_selection_monotonicity_and_overflow() {
        assert_eq!(select_exact_rns_tier(u64::MAX, u64::MAX, u64::MAX), RnsBaseTier::RequiresSplitK);
        assert_eq!(select_exact_rns_tier(0, u64::MAX, u64::MAX), RnsBaseTier::Rns4Vec4);
        assert_eq!(select_exact_rns_tier(1, M4_HALF as u64, 1), RnsBaseTier::Rns4Vec4);
        assert_eq!(select_exact_rns_tier(1, (M4_HALF as u64) + 1, 1), RnsBaseTier::Rns5Fast);
        assert_eq!(select_exact_rns_tier(1, M5_HALF as u64, 1), RnsBaseTier::Rns5Fast);
        assert_eq!(select_exact_rns_tier(1, (M5_HALF as u64) + 1, 1), RnsBaseTier::Rns8Full);
        assert_eq!(select_exact_rns_tier(1, M8_HALF as u64, 1), RnsBaseTier::Rns8Full);
        assert_eq!(select_exact_rns_tier(1, (M8_HALF as u64) + 1, 1), RnsBaseTier::RequiresSplitK);
    }
}