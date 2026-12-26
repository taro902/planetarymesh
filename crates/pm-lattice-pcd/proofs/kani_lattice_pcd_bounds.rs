pub const KANI_RING_Q: u32 = 3_329;
pub const KANI_RING_N: usize = 256;
pub const KANI_AJTAI_ROWS: usize = 4;
pub const KANI_AJTAI_COLS: usize = 8;
pub const KANI_DECOMP_BASIS_B: u32 = 16;
pub const KANI_DECOMP_DIGITS: usize = 3;
pub const KANI_FOLD_ARITY_16: usize = 16;
pub const KANI_LEAVES_DEPTH_4: u64 = 65_536;
pub const KANI_LEAVES_DEPTH_5: u64 = 1_048_576;
pub const KANI_GAIN_VS_4ARY_D4: u64 = 256;
pub const KANI_GAIN_VS_4ARY_D5: u64 = 1_024;
pub const KANI_WIRE_HEADER_BYTES: usize = 32;
pub const KANI_WIRE_MAX_PAYLOAD_BYTES: usize = 1_120;
pub const KANI_WIRE_MAX_FRAME_BYTES: usize = 1_152;
pub const KANI_IPV6_MIN_MTU_BYTES: usize = 1_280;
pub const KANI_WIRE_KIND_CONSENSUS_PROOF: u8 = 10;
pub const KANI_WIRE_SUBKIND_LATTICEFOLD_PCD: u8 = 0x05;
pub const KANI_LATTICE_PCD_PAYLOAD_HEADER_BYTES: usize = 72;
pub const KANI_LATTICE_PCD_MAX_BODY_BYTES: usize = 1_048;
pub const KANI_SAB_CACHE_LINE_BYTES: usize = 128;
pub const KANI_SAB_CL23_BYTE_OFFSET: usize = 2_944;
pub const KANI_SAB_CL23_I32_BASE: usize = 736;
pub const KANI_SAB_CL23_I32_WORDS: usize = 32;
pub const KANI_SAB_CL23_MAGIC: u32 = 0x504D_4C46;
pub const KANI_SAB_CL23_VERSION: u32 = 1;

pub const fn kani_decompose_coeff_base16(val: u16) -> [u16; KANI_DECOMP_DIGITS] {
    let mask = (KANI_DECOMP_BASIS_B - 1) as u16;
    [val & mask, (val >> 4) & mask, (val >> 8) & mask]
}

pub const fn kani_recompose_coeff_base16(digits: [u16; KANI_DECOMP_DIGITS]) -> u32 {
    (digits[0] as u32)
        + (digits[1] as u32) * KANI_DECOMP_BASIS_B
        + (digits[2] as u32) * KANI_DECOMP_BASIS_B * KANI_DECOMP_BASIS_B
}

pub const fn kani_linf_norm_centered(coeff: u16) -> u16 {
    let c = ((coeff as u32) % KANI_RING_Q) as u16;
    let half = (KANI_RING_Q / 2) as u16;
    if c <= half {
        c
    } else {
        (KANI_RING_Q - (c as u32)) as u16
    }
}

pub const fn kani_wire_body_fits_mtu(body_len: usize) -> bool {
    if body_len > KANI_LATTICE_PCD_MAX_BODY_BYTES {
        return false;
    }
    let payload_len = KANI_LATTICE_PCD_PAYLOAD_HEADER_BYTES + body_len;
    let frame_len = KANI_WIRE_HEADER_BYTES + payload_len;
    payload_len <= KANI_WIRE_MAX_PAYLOAD_BYTES
        && frame_len <= KANI_WIRE_MAX_FRAME_BYTES
        && frame_len < KANI_IPV6_MIN_MTU_BYTES
}

#[kani::proof]
fn proof_16ary_dag_interval_contiguity_and_depth_gains() {
    const {
        assert!(KANI_RING_N == 256);
        assert!(KANI_AJTAI_ROWS == 4);
        assert!(KANI_AJTAI_COLS == 8);
        assert!(KANI_FOLD_ARITY_16 == 16);
        assert!((1u64 << (4 * 4)) == KANI_LEAVES_DEPTH_4);
        assert!((1u64 << (5 * 4)) == KANI_LEAVES_DEPTH_5);
        assert!((1u64 << (4 * 2)) == KANI_GAIN_VS_4ARY_D4);
        assert!((1u64 << (5 * 2)) == KANI_GAIN_VS_4ARY_D5);
        assert!(KANI_LEAVES_DEPTH_4 == 256 * KANI_GAIN_VS_4ARY_D4);
        assert!(KANI_LEAVES_DEPTH_5 == 1_024 * KANI_GAIN_VS_4ARY_D5);
    }

    let parent_start: u64 = u64::from(kani::any::<u16>());
    let step: u64 = u64::from(kani::any::<u16>() % 4_096) + 1;
    let arity_u64: u64 = KANI_FOLD_ARITY_16 as u64;
    let parent_end: u64 = parent_start + arity_u64 * step;
    let span: u64 = parent_end - parent_start;
    assert!(span.is_multiple_of(arity_u64));
    assert!(span / arity_u64 == step);

    let idx: usize = usize::from(kani::any::<u8>() & 15);
    let iv_start: u64 = parent_start + (idx as u64) * step;
    let iv_end: u64 = iv_start + step;
    assert!(iv_start < iv_end);
    assert!(parent_start <= iv_start && iv_end <= parent_end);
    if idx == 0 {
        assert!(iv_start == parent_start);
    }
    if idx + 1 == KANI_FOLD_ARITY_16 {
        assert!(iv_end == parent_end);
    } else {
        let next_start: u64 = parent_start + ((idx + 1) as u64) * step;
        assert!(iv_end == next_start);
    }
}

#[kani::proof]
fn proof_base16_3digit_decomposition_roundtrip_and_bounds() {
    const {
        assert!(KANI_RING_Q == 3_329);
        assert!(KANI_DECOMP_BASIS_B == 16);
        assert!(KANI_DECOMP_DIGITS == 3);
        assert!(KANI_DECOMP_BASIS_B * KANI_DECOMP_BASIS_B * KANI_DECOMP_BASIS_B > KANI_RING_Q);
    }

    let val: u16 = kani::any::<u16>() % (KANI_RING_Q as u16);
    let digits = kani_decompose_coeff_base16(val);
    assert!(u32::from(digits[0]) < KANI_DECOMP_BASIS_B);
    assert!(u32::from(digits[1]) < KANI_DECOMP_BASIS_B);
    assert!(u32::from(digits[2]) < KANI_DECOMP_BASIS_B);
    assert!(digits[2] <= 13);

    let recomposed: u32 = kani_recompose_coeff_base16(digits);
    assert!(recomposed == u32::from(val));

    let centered = kani_linf_norm_centered(val);
    assert!(u32::from(centered) <= KANI_RING_Q / 2);
    assert!(centered <= 1_664);
    assert!(u32::from(kani_linf_norm_centered(digits[0])) < KANI_DECOMP_BASIS_B);
    assert!(u32::from(kani_linf_norm_centered(digits[1])) < KANI_DECOMP_BASIS_B);
    assert!(u32::from(kani_linf_norm_centered(digits[2])) < KANI_DECOMP_BASIS_B);
}

#[kani::proof]
fn proof_ajtai_linear_homomorphism_8point_mod_3329() {
    let q: u32 = KANI_RING_Q;
    let lattice: [u32; 8] = [0, 1, 2, 17, 1_664, 1_665, 3_327, 3_328];
    let ia: usize = usize::from(kani::any::<u8>() & 7);
    let ib: usize = usize::from(kani::any::<u8>() & 7);
    let ix: usize = usize::from(kani::any::<u8>() & 7);
    let iy: usize = usize::from(kani::any::<u8>() & 7);

    let a: u32 = lattice[ia];
    let b: u32 = lattice[ib];
    let x0: u32 = lattice[ix];
    let y0: u32 = lattice[iy];
    let x1: u32 = lattice[ix ^ 3];
    let y1: u32 = lattice[iy ^ 5];

    let m0: u32 = 1_713;
    let m1: u32 = 2_905;

    let comb0: u32 = ((a * x0) % q + (b * y0) % q) % q;
    let comb1: u32 = ((a * x1) % q + (b * y1) % q) % q;

    let com_comb: u32 = ((m0 * comb0) % q + (m1 * comb1) % q) % q;
    let com_x: u32 = ((m0 * x0) % q + (m1 * x1) % q) % q;
    let com_y: u32 = ((m0 * y0) % q + (m1 * y1) % q) % q;
    let rhs: u32 = ((a * com_x) % q + (b * com_y) % q) % q;
    assert!(com_comb == rhs);

    let neg_comb: u32 = ((m0 * comb0) % q + q - (m1 * comb1) % q) % q;
    let neg_x: u32 = ((m0 * x0) % q + q - (m1 * x1) % q) % q;
    let neg_y: u32 = ((m0 * y0) % q + q - (m1 * y1) % q) % q;
    let neg_rhs: u32 = ((a * neg_x) % q + (b * neg_y) % q) % q;
    assert!(neg_comb == neg_rhs);
}

#[kani::proof]
fn proof_wire_kind10_subkind0x05_payload_and_ipv6_mtu() {
    const {
        assert!(KANI_WIRE_KIND_CONSENSUS_PROOF == 10);
        assert!(KANI_WIRE_SUBKIND_LATTICEFOLD_PCD == 0x05);
        assert!(KANI_WIRE_HEADER_BYTES == 32);
        assert!(KANI_LATTICE_PCD_PAYLOAD_HEADER_BYTES == 72);
        assert!(KANI_LATTICE_PCD_MAX_BODY_BYTES == 1_048);
        assert!(KANI_WIRE_MAX_PAYLOAD_BYTES == 1_120);
        assert!(KANI_WIRE_MAX_FRAME_BYTES == 1_152);
        assert!(KANI_WIRE_MAX_FRAME_BYTES < KANI_IPV6_MIN_MTU_BYTES);
    }

    let raw_len: usize = usize::from(kani::any::<u16>());
    if raw_len <= KANI_LATTICE_PCD_MAX_BODY_BYTES {
        assert!(kani_wire_body_fits_mtu(raw_len));
        let payload_len = KANI_LATTICE_PCD_PAYLOAD_HEADER_BYTES + raw_len;
        let frame_len = KANI_WIRE_HEADER_BYTES + payload_len;
        assert!(payload_len <= KANI_WIRE_MAX_PAYLOAD_BYTES);
        assert!(frame_len <= KANI_WIRE_MAX_FRAME_BYTES);
        assert!(frame_len < KANI_IPV6_MIN_MTU_BYTES);
    } else {
        assert!(!kani_wire_body_fits_mtu(raw_len));
    }
}

#[kani::proof]
fn proof_sab_cl23_alignment_and_boundaries() {
    const {
        assert!(KANI_SAB_CACHE_LINE_BYTES == 128);
        assert!(KANI_SAB_CL23_BYTE_OFFSET == 2_944);
        assert!(KANI_SAB_CL23_I32_BASE == 736);
        assert!(KANI_SAB_CL23_I32_WORDS == 32);
        assert!(KANI_SAB_CL23_MAGIC == 0x504D_4C46);
        assert!(KANI_SAB_CL23_VERSION == 1);
        assert!((KANI_SAB_CL23_BYTE_OFFSET & 127) == 0);
        assert!(KANI_SAB_CL23_I32_BASE * 4 == KANI_SAB_CL23_BYTE_OFFSET);
        assert!(KANI_SAB_CL23_BYTE_OFFSET == 23 * KANI_SAB_CACHE_LINE_BYTES);
        assert!(KANI_SAB_CL23_BYTE_OFFSET == 2_816 + 128);
        assert!(KANI_SAB_CL23_BYTE_OFFSET + 128 == 3_072);
    }

    let word_idx: usize = usize::from(kani::any::<u8>() & 31);
    assert!(KANI_SAB_CL23_BYTE_OFFSET.is_multiple_of(KANI_SAB_CACHE_LINE_BYTES));

    let abs_i32 = KANI_SAB_CL23_I32_BASE + word_idx;
    assert!((736..=767).contains(&abs_i32));
    let abs_byte = abs_i32 * 4;
    assert!(abs_byte >= 2_944 && abs_byte + 4 <= 3_072);
}

#[kani::proof]
#[kani::unwind(6)]
fn proof_balanced_base16_roundtrip_and_bounds() {
    let mag: i32 = i32::from(kani::any::<u16>() & 0x3FFF);
    let neg: bool = kani::any();
    let val: i32 = if neg { -mag } else { mag };
    let Ok(digits) = crate::balanced_base16_decomp(val) else {
        kani::assert(false, "in-range value must decompose");
        return;
    };
    let mut k = 0usize;
    while k < 4 {
        assert!(digits[k] >= -8 && digits[k] <= 7);
        k += 1;
    }
    let Ok(rebuilt) = crate::balanced_base16_recompose(digits) else {
        kani::assert(false, "canonical digits must recompose");
        return;
    };
    assert!(rebuilt == val);

    let oob: i32 = 16_384 + i32::from(kani::any::<u8>());
    assert!(crate::balanced_base16_decomp(oob).is_err());
    assert!(crate::balanced_base16_decomp(-oob).is_err());
}

#[kani::proof]
#[kani::unwind(18)]
fn proof_fold_batch16_norm_reset() {
    let mut acc: i32 = 0;
    let mut idx = 0usize;
    while idx < KANI_FOLD_ARITY_16 {
        let sign_bit: u8 = kani::any::<u8>() & 1;
        let c: i32 = if sign_bit == 0 { -1 } else { 1 };
        let w: i32 = i32::from(kani::any::<i8>());
        acc += c * w;
        idx += 1;
    }
    assert!(acc >= -2_048 && acc <= 2_048);
    assert!(crate::check_raw_norm_envelope(i64::from(acc), 2_048) == Ok(acc));
    assert!(crate::check_raw_norm_envelope(2_049, 2_048).is_err());
    let Ok(digits) = crate::balanced_base16_decomp(acc) else {
        kani::assert(false, "bounded folded norm must decompose");
        return;
    };
    let mut k = 0usize;
    while k < 4 {
        let d = i32::from(digits[k]);
        assert!(d >= -8 && d <= 7);
        assert!(d.abs() <= 8);
        k += 1;
    }
    assert!(crate::balanced_base16_recompose(digits) == Ok(acc));
}
