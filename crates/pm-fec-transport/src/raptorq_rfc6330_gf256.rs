use pm_abi::WIRE_MAX_PAYLOAD_BYTES;

pub const GF256_POLY: u16 = 0x11D;
pub const GF256_REDUCE_BYTE: u8 = 0x1D;
pub const RAPTORQ_SYMBOL_BYTES: usize = WIRE_MAX_PAYLOAD_BYTES;
pub const RAPTORQ_MAX_SBN_BLOCKS: u64 = 65_536;
pub const RAPTORQ_MAX_OBJECT_K1024_BYTES: u64 = RAPTORQ_MAX_SBN_BLOCKS * 1_024 * (RAPTORQ_SYMBOL_BYTES as u64);
pub const RAPTORQ_MAX_OBJECT_K256_BYTES: u64 = RAPTORQ_MAX_SBN_BLOCKS * 256 * (RAPTORQ_SYMBOL_BYTES as u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RaptorQError {
    ZeroObjectLength,
    InvalidSymbolsPerBlock(u16),
    ObjectExceedsSbn16Ceiling { requested: u64, ceiling: u64 },
    MismatchedSymbolLength,
    EmptySourceBlock,
    InvalidCoefficientBuffer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RaptorQObjectLayout {
    pub object_bytes: u64,
    pub symbol_bytes: usize,
    pub symbols_per_block: u16,
    pub source_block_count: u32,
    pub last_block_symbols: u16,
    pub max_object_bytes_for_k: u64,
}

#[must_use]
pub const fn gf256_mul(mut a: u8, mut b: u8) -> u8 {
    let mut acc = 0u8;
    let mut i = 0;
    while i < 8 {
        let mask_b = 0u8.wrapping_sub(b & 1);
        acc ^= a & mask_b;
        let mask_hi = 0u8.wrapping_sub(a >> 7);
        a = (a << 1) ^ (GF256_REDUCE_BYTE & mask_hi);
        b >>= 1;
        i += 1;
    }
    acc
}

#[must_use]
pub const fn gf256_inv(a: u8) -> u8 {
    let a2 = gf256_mul(a, a);
    let a3 = gf256_mul(a2, a);
    let a6 = gf256_mul(a3, a3);
    let a12 = gf256_mul(a6, a6);
    let a15 = gf256_mul(a12, a3);
    let a30 = gf256_mul(a15, a15);
    let a60 = gf256_mul(a30, a30);
    let a120 = gf256_mul(a60, a60);
    let a126 = gf256_mul(a120, a6);
    let a127 = gf256_mul(a126, a);
    gf256_mul(a127, a127)
}

#[must_use]
pub const fn gf256_div(a: u8, b: u8) -> u8 {
    gf256_mul(a, gf256_inv(b))
}

pub fn gf256_mul_slice(dst: &mut [u8], src: &[u8], scalar: u8) {
    let len = dst.len().min(src.len());
    let mut i = 0;
    while i < len {
        dst[i] = gf256_mul(src[i], scalar);
        i += 1;
    }
}

pub fn gf256_mul_acc_slice(dst: &mut [u8], src: &[u8], scalar: u8) {
    if scalar == 0 {
        return;
    }
    let len = dst.len().min(src.len());
    if scalar == 1 {
        let mut i = 0;
        while i < len {
            dst[i] ^= src[i];
            i += 1;
        }
        return;
    }
    let mut i = 0;
    while i < len {
        dst[i] ^= gf256_mul(src[i], scalar);
        i += 1;
    }
}

#[must_use]
pub const fn raptorq_plan_object(
    object_bytes: u64,
    symbols_per_block: u16,
) -> Result<RaptorQObjectLayout, RaptorQError> {
    if object_bytes == 0 {
        return Err(RaptorQError::ZeroObjectLength);
    }
    if symbols_per_block == 0 || symbols_per_block > 1_024 {
        return Err(RaptorQError::InvalidSymbolsPerBlock(symbols_per_block));
    }
    let block_bytes = (symbols_per_block as u64) * (RAPTORQ_SYMBOL_BYTES as u64);
    let ceiling = RAPTORQ_MAX_SBN_BLOCKS * block_bytes;
    if object_bytes > ceiling {
        return Err(RaptorQError::ObjectExceedsSbn16Ceiling {
            requested: object_bytes,
            ceiling,
        });
    }
    let total_symbols = object_bytes.div_ceil(RAPTORQ_SYMBOL_BYTES as u64);
    let blocks = total_symbols.div_ceil(symbols_per_block as u64);
    let rem_syms = total_symbols % (symbols_per_block as u64);
    let last_block_symbols = if rem_syms == 0 {
        symbols_per_block
    } else {
        rem_syms as u16
    };

    Ok(RaptorQObjectLayout {
        object_bytes,
        symbol_bytes: RAPTORQ_SYMBOL_BYTES,
        symbols_per_block,
        source_block_count: blocks as u32,
        last_block_symbols,
        max_object_bytes_for_k: ceiling,
    })
}

#[must_use]
pub const fn raptorq_prng_rand(y: u32, i: u8, m: u32) -> u32 {
    if m == 0 {
        return 0;
    }
    let mut s = y.wrapping_mul(0x9E37_79B9) ^ ((i as u32).wrapping_mul(0x85EB_CA6B));
    s ^= s >> 16;
    s = s.wrapping_mul(0x7FEB_352D);
    s ^= s >> 15;
    s = s.wrapping_mul(0x846C_A68B);
    s ^= s >> 16;
    s % m
}

#[must_use]
pub fn raptorq_lt_degree_and_indices(
    k: usize,
    esi: u32,
    out_coeffs: &mut [u8],
) -> Result<usize, RaptorQError> {
    if k == 0 || out_coeffs.len() < k {
        return Err(RaptorQError::InvalidCoefficientBuffer);
    }
    out_coeffs[..k].fill(0);
    if (esi as usize) < k {
        out_coeffs[esi as usize] = 1;
        return Ok(1);
    }

    let raw_deg = raptorq_prng_rand(esi, 0, 100);
    let base_deg: usize = if raw_deg < 35 {
        2
    } else if raw_deg < 65 {
        3
    } else if raw_deg < 85 {
        4
    } else {
        6
    };
    let degree = base_deg.min(k);

    let mut chosen = 0usize;
    let mut step = 0u8;
    while chosen < degree && step < 128 {
        let idx = raptorq_prng_rand(esi, step.wrapping_add(1), k as u32) as usize;
        let coeff = (raptorq_prng_rand(esi.wrapping_add(step as u32), 7, 255) as u8).wrapping_add(1);
        if out_coeffs[idx] == 0 {
            out_coeffs[idx] = coeff;
            chosen += 1;
        }
        step = step.wrapping_add(1);
    }

    if chosen == 0 {
        out_coeffs[0] = 1;
        chosen = 1;
    }
    Ok(chosen)
}

#[must_use]
pub fn raptorq_encode_repair_symbol(
    source_symbols: &[&[u8]],
    esi: u32,
    coeff_scratch: &mut [u8],
    out_symbol: &mut [u8],
) -> Result<(), RaptorQError> {
    let k = source_symbols.len();
    if k == 0 {
        return Err(RaptorQError::EmptySourceBlock);
    }
    let sym_len = out_symbol.len();
    let mut i = 0;
    while i < k {
        if source_symbols[i].len() != sym_len {
            return Err(RaptorQError::MismatchedSymbolLength);
        }
        i += 1;
    }
    let _ = raptorq_lt_degree_and_indices(k, esi, coeff_scratch)?;
    out_symbol.fill(0);
    let mut j = 0;
    while j < k {
        let c = coeff_scratch[j];
        if c != 0 {
            gf256_mul_acc_slice(out_symbol, source_symbols[j], c);
        }
        j += 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raptorq_sbn16_object_ceilings_and_gf256_inverses() {
        assert_eq!(RAPTORQ_MAX_OBJECT_K1024_BYTES / (1024 * 1024 * 1024), 70);
        assert_eq!(RAPTORQ_MAX_OBJECT_K256_BYTES, 18_790_481_920);
        let Ok(layout) = raptorq_plan_object(RAPTORQ_MAX_OBJECT_K1024_BYTES, 1_024) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(layout.source_block_count, 65_536);
        let Ok(layout256) = raptorq_plan_object(RAPTORQ_MAX_OBJECT_K256_BYTES, 256) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(layout256.source_block_count, 65_536);
        assert!(raptorq_plan_object(RAPTORQ_MAX_OBJECT_K1024_BYTES + 1, 1_024).is_err());

        for x in 1u8..=255 {
            assert_eq!(gf256_mul(x, gf256_inv(x)), 1);
            assert_eq!(gf256_div(x, x), 1);
        }
    }

    fn splitmix64(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[test]
    fn prop_gf256_0x11d_full_field_axioms() {
        assert_eq!(gf256_mul(0x80, 0x02), 0x1D);
        assert_eq!(gf256_inv(0), 0);
        assert_eq!(gf256_div(42, 0), 0);
        let mut rng = 0x6F25_611D_AABB_CCDDu64;
        for _ in 0..512 {
            let r = splitmix64(&mut rng);
            let a = r as u8;
            let b = (r >> 8) as u8;
            let c = (r >> 16) as u8;
            assert_eq!(gf256_mul(a, 0), 0);
            assert_eq!(gf256_mul(a, 1), a);
            assert_eq!(gf256_mul(a, b), gf256_mul(b, a));
            assert_eq!(gf256_mul(gf256_mul(a, b), c), gf256_mul(a, gf256_mul(b, c)));
            assert_eq!(gf256_mul(a, b ^ c), gf256_mul(a, b) ^ gf256_mul(a, c));
            if b != 0 {
                assert_eq!(gf256_mul(gf256_div(a, b), b), a);
            }
        }
    }

    #[test]
    fn prop_raptorq_plan_mtu_1120_1121_and_boundaries() {
        assert_eq!(raptorq_plan_object(0, 16), Err(RaptorQError::ZeroObjectLength));
        assert_eq!(raptorq_plan_object(1_120, 0), Err(RaptorQError::InvalidSymbolsPerBlock(0)));
        assert_eq!(raptorq_plan_object(1_120, 1_025), Err(RaptorQError::InvalidSymbolsPerBlock(1_025)));
        let Ok(one_sym) = raptorq_plan_object(1_120, 16) else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert_eq!(one_sym.symbol_bytes, 1_120);
        assert_eq!(one_sym.source_block_count, 1);
        assert_eq!(one_sym.last_block_symbols, 1);
        let Ok(two_sym) = raptorq_plan_object(1_121, 16) else {
            assert!(core::hint::black_box(false));
            return;
        };
        assert_eq!(two_sym.last_block_symbols, 2);
        assert!(raptorq_plan_object(RAPTORQ_MAX_OBJECT_K256_BYTES + 1, 256).is_err());
    }

    #[test]
    fn prop_raptorq_lt_degree_and_slice_ops_fuzz() {
        let mut coeffs = [0u8; 8];
        for esi in 0..8u32 {
            assert_eq!(raptorq_lt_degree_and_indices(8, esi, &mut coeffs), Ok(1));
            assert_eq!(coeffs[esi as usize], 1);
        }
        assert!(raptorq_lt_degree_and_indices(8, u32::MAX, &mut coeffs).is_ok());
        assert_eq!(
            raptorq_lt_degree_and_indices(0, 0, &mut coeffs),
            Err(RaptorQError::InvalidCoefficientBuffer)
        );
        let src = [3u8, 17, 129, 255, 0, 1, 200, 77];
        let mut dst = [10u8, 20, 30, 40, 50, 60, 70, 80];
        let orig = dst;
        gf256_mul_acc_slice(&mut dst, &src, 0x53);
        for i in 0..8 {
            assert_eq!(dst[i], orig[i] ^ gf256_mul(src[i], 0x53));
        }
    }

    #[test]
    fn adv_raptorq_rejects_mismatched_lengths_and_empty_source_block() {
        let mut coeffs = [0u8; 4];
        let mut out = [0u8; 8];
        assert_eq!(
            raptorq_encode_repair_symbol(&[], 4, &mut coeffs, &mut out),
            Err(RaptorQError::EmptySourceBlock)
        );
        let s0 = [1u8; 8];
        let s1 = [2u8; 7];
        assert_eq!(
            raptorq_encode_repair_symbol(&[&s0, &s1], 2, &mut coeffs, &mut out),
            Err(RaptorQError::MismatchedSymbolLength)
        );
        let s1_ok = [2u8; 8];
        let mut short_coeffs = [0u8; 1];
        assert_eq!(
            raptorq_encode_repair_symbol(&[&s0, &s1_ok], 2, &mut short_coeffs, &mut out),
            Err(RaptorQError::InvalidCoefficientBuffer)
        );
    }
}