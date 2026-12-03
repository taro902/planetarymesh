use crate::minami_ozaki_slicer::{
    OZAKI_FMA_TILE_K, OZAKI_MAX_DIGIT, OZAKI_MAX_TILE_SUM, OZAKI_MIN_ANCHOR_EXP,
    OZAKI_SLICES_EXACT_F32, extract_slice_step, ozaki_decompose_f32_exact,
};
use crate::subnormal_ftz_nan::{
    F32_EXP_BIAS, F32_FRAC_MASK, F32_MANTISSA_BITS, extract_exact_dyadic,
};

#[kani::proof]
fn proof_single_slice_digit_bound_and_exact_dyadic_residual() {
    let e_p: i32 = kani::any();
    if !(e_p >= -80 && e_p <= 100) { return; }

    let sign: u32 = kani::any();
    if !(sign <= 1) { return; }
    let e_x: i32 = kani::any();
    if !(e_x >= e_p - 23 && e_x <= e_p) { return; }
    let frac: u32 = kani::any();
    if !(frac <= F32_FRAC_MASK) { return; }

    let biased = (e_x + F32_EXP_BIAS) as u32;
    let x = f32::from_bits((sign << 31) | (biased << F32_MANTISSA_BITS) | frac);

    let step = match extract_slice_step(x, e_p) {
        Ok(s) => s,
        Err(_) => {
            kani::assert(false, "valid normal float and anchor must extract");
            return;
        }
    };

    kani::assert(
        step.digit >= -OZAKI_MAX_DIGIT && step.digit <= OZAKI_MAX_DIGIT,
        "extracted Minami-Ozaki digit strictly within [-127, +127]",
    );
    kani::assert(step.delta_exp2 == e_p - 6, "delta scale must be 2^(E_p - 6)");

    let d_x = match extract_exact_dyadic(x) {
        Ok(d) => d,
        Err(_) => {
            kani::assert(false, "x must be finite dyadic");
            return;
        }
    };
    let d_r = match extract_exact_dyadic(step.residual) {
        Ok(d) => d,
        Err(_) => {
            kani::assert(false, "residual must be finite dyadic");
            return;
        }
    };

    let base_exp = d_x.exp2.min(step.delta_exp2).min(if d_r.signed_mantissa == 0 { d_x.exp2 } else { d_r.exp2 });
    let x_scaled: i128 = (d_x.signed_mantissa as i128) << ((d_x.exp2 - base_exp) as u32);
    let term_scaled: i128 = (step.digit as i128) << ((step.delta_exp2 - base_exp) as u32);
    let r_scaled: i128 = if d_r.signed_mantissa == 0 {
        0
    } else {
        (d_r.signed_mantissa as i128) << ((d_r.exp2 - base_exp) as u32)
    };

    kani::assert(
        x_scaled == term_scaled + r_scaled,
        "exact zero-rounding identity x == digit * 2^(E_p - 6) + residual",
    );

    let delta_scaled: i128 = 1i128 << ((step.delta_exp2 - base_exp) as u32);
    kani::assert(
        r_scaled.abs() < delta_scaled,
        "strict residual contraction |residual| < 2^(E_p - 6)",
    );
}

#[kani::proof]
fn proof_four_slices_exhaust_all_24_significand_bits_exactly() {
    let sign: u32 = kani::any();
    if !(sign <= 1) { return; }
    let e0: i32 = kani::any();
    if !(e0 >= -90 && e0 <= 100) { return; }
    let frac: u32 = kani::any();
    if !(frac <= F32_FRAC_MASK) { return; }

    let biased = (e0 + F32_EXP_BIAS) as u32;
    let x = f32::from_bits((sign << 31) | (biased << F32_MANTISSA_BITS) | frac);

    let dec = match ozaki_decompose_f32_exact(x) {
        Ok(d) => d,
        Err(_) => {
            kani::assert(false, "normal float in safe exponent range must decompose");
            return;
        }
    };

    kani::assert(dec.final_residual == 0.0, "4 slices x 7 bits = 28 >= 24 bits leaves exact zero residual");

    let d_x = match extract_exact_dyadic(x) {
        Ok(d) => d,
        Err(_) => {
            kani::assert(false, "x is exact dyadic");
            return;
        }
    };
    let base_exp = e0 - 27;
    let x_scaled: i128 = (d_x.signed_mantissa as i128) << ((d_x.exp2 - base_exp) as u32);

    let mut reconstructed: i128 = 0;
    let mut s = 0;
    while s < OZAKI_SLICES_EXACT_F32 {
        kani::assert(
            dec.digits[s] >= -OZAKI_MAX_DIGIT && dec.digits[s] <= OZAKI_MAX_DIGIT,
            "every slice digit bounded by [-127, 127]",
        );
        reconstructed += (dec.digits[s] as i128) << ((dec.delta_exps[s] - base_exp) as u32);
        s += 1;
    }

    kani::assert(
        reconstructed == x_scaled,
        "sum of 4 slices equals exact IEEE-754 significand with zero error",
    );
}

#[kani::proof]
fn proof_ozaki_fma_tile_accumulation_exact_in_fp32() {
    let k: u64 = kani::any();
    if !(k <= OZAKI_FMA_TILE_K as u64) { return; }
    let a: i8 = kani::any();
    let b: i8 = kani::any();
    if !(a >= -OZAKI_MAX_DIGIT && a <= OZAKI_MAX_DIGIT) { return; }
    if !(b >= -OZAKI_MAX_DIGIT && b <= OZAKI_MAX_DIGIT) { return; }

    let single_prod_abs = ((a as i32) * (b as i32)).unsigned_abs() as u64;
    let max_acc = k * single_prod_abs;
    kani::assert(max_acc <= OZAKI_MAX_TILE_SUM, "tile sum <= 4,129,024");
    kani::assert(max_acc < (1u64 << 22), "tile sum strictly below 2^22");
    kani::assert(max_acc < (1u64 << 24), "tile sum exact in 24-bit IEEE-754 FP32 significand");
}

#[kani::proof]
fn proof_ozaki_rejects_anchor_below_min_normal() {
    let bad_anchor: i32 = kani::any();
    if !(bad_anchor < OZAKI_MIN_ANCHOR_EXP) { return; }
    kani::assert(
        extract_slice_step(1.0, bad_anchor).is_err(),
        "anchor below -120 would make delta_p subnormal and must be rejected",
    );
}
