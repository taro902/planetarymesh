use pm_lattice_pcd::{
    BALANCED_BASE16_HARD_CAP, BALANCED_BASE16_NORM_RESET, FOLD_ARITY_16,
    FOLD_RAW_NORM_SLACK_MAX, FoldBatch16Aggregator, LEAVES_DEPTH_5, LatticePcdError,
    balanced_base16_decomp, balanced_base16_recompose, check_raw_norm_envelope,
};

#[test]
fn fmea_48_latticefold_norm_slack_overflow_rejected() -> Result<(), &'static str> {
    if check_raw_norm_envelope(2_048, FOLD_RAW_NORM_SLACK_MAX).is_err() {
        return Err("boundary 2048 unexpectedly rejected");
    }
    if check_raw_norm_envelope(2_049, FOLD_RAW_NORM_SLACK_MAX)
        != Err(LatticePcdError::NormBoundExceeded)
    {
        return Err("slack overflow 2049 accepted");
    }
    if check_raw_norm_envelope(-2_049, FOLD_RAW_NORM_SLACK_MAX)
        != Err(LatticePcdError::NormBoundExceeded)
    {
        return Err("negative slack overflow -2049 accepted");
    }
    if check_raw_norm_envelope(i64::from(BALANCED_BASE16_HARD_CAP), BALANCED_BASE16_HARD_CAP)
        != Err(LatticePcdError::NormBoundExceeded)
    {
        return Err("hard cap 16383 accepted");
    }

    for &val in &[-16_383, -2_048, -9, -8, -1, 0, 1, 7, 8, 2_048, 16_383] {
        let digits = balanced_base16_decomp(val).map_err(|_| "balanced decomp failed")?;
        for &d in &digits {
            if !(-8..=7).contains(&d) {
                return Err("balanced base16 digit outside [-8, +7]");
            }
        }
        let back = balanced_base16_recompose(digits).map_err(|_| "balanced recompose failed")?;
        if back != val {
            return Err("balanced base16 roundtrip mismatch");
        }
    }

    let mut agg = FoldBatch16Aggregator::new_depth5();
    if agg.total_leaves != LEAVES_DEPTH_5 {
        return Err("unexpected depth-5 leaf count");
    }
    let mut overflow_c = [0i8; FOLD_ARITY_16];
    overflow_c[0] = 1;
    let w_over = [2_049i32, 0, 0, 0];
    let w_zero = [0i32; 4];
    let over_children: [&[i32]; FOLD_ARITY_16] = [
        &w_over, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero,
        &w_zero, &w_zero, &w_zero, &w_zero, &w_zero, &w_zero,
    ];
    if agg.fold_level(&overflow_c, &over_children) != Err(LatticePcdError::NormBoundExceeded) {
        return Err("fold accepted norm slack overflow");
    }
    if agg.current_level != 0 {
        return Err("rejected fold mutated level");
    }

    let mut c_l1_17 = [1i8; FOLD_ARITY_16];
    c_l1_17[0] = 2;
    let w_one = [1i32; 4];
    let one_children: [&[i32]; FOLD_ARITY_16] = [&w_one; FOLD_ARITY_16];
    if agg.fold_level(&c_l1_17, &one_children) != Err(LatticePcdError::NormBoundExceeded) {
        return Err("challenge with l1 norm > 16 accepted");
    }

    let good_c: [i8; FOLD_ARITY_16] = [
        1, -1, 1, -1, 1, -1, 1, -1, 1, -1, 1, -1, 1, -1, 1, -1,
    ];
    let mut cur = alloc::vec![120i32, -120, 64, -64];
    for level in 0..5u32 {
        let children: [&[i32]; FOLD_ARITY_16] = [&cur; FOLD_ARITY_16];
        let res = agg
            .fold_level(&good_c, &children)
            .map_err(|_| "valid fold level failed")?;
        if res.level != level || res.reset_linf_norm > BALANCED_BASE16_NORM_RESET {
            return Err("fold level failed to reset infinity norm <= 8");
        }
        cur = FoldBatch16Aggregator::next_digit_plane(&res.digits, 0)
            .map_err(|_| "next digit plane failed")?;
    }
    if !agg.is_complete() {
        return Err("depth-5 aggregator not marked complete");
    }
    Ok(())
}

extern crate alloc;
