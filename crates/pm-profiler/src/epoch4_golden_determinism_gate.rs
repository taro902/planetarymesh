use pm_numerics::ftz_canonical_f32;

use crate::epoch0_adapter_limits::midpoint_elapsed_us;

pub const EPOCH4_BUDGET_US: u32 = 4_500;
pub const EPOCH4_GOLDEN_WINDOW_US: u32 = 1_500;
pub const EPOCH4_TBASE_WINDOW_US: u32 = 3_000;

pub const GOLDEN_VECTOR_COUNT: usize = 64;
pub const GOLDEN_OUTPUT_WORDS: usize = GOLDEN_VECTOR_COUNT * 4;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeterminismGrade {
    BitExactVerified = 0,
    BoundedHighamOnly = 1,
    QuarantinedNonDeterministic = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GoldenVerificationResult {
    pub passed: bool,
    pub mismatch_count: u32,
    pub first_mismatch_index: Option<usize>,
    pub grade: DeterminismGrade,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Epoch4Report {
    pub golden: GoldenVerificationResult,
    pub baseline_cadence_us: f32,
    pub thermal_headroom_score: f32,
}

#[must_use]
pub fn generate_golden_inputs() -> (
    [f32; GOLDEN_VECTOR_COUNT],
    [f32; GOLDEN_VECTOR_COUNT],
    [f32; GOLDEN_VECTOR_COUNT],
) {
    let mut a = [0.0f32; GOLDEN_VECTOR_COUNT];
    let mut b = [0.0f32; GOLDEN_VECTOR_COUNT];
    let mut c = [0.0f32; GOLDEN_VECTOR_COUNT];
    let mut i = 0;
    while i < GOLDEN_VECTOR_COUNT {
        let ii = i as i32;
        a[i] = ftz_canonical_f32(((ii - 32) as f32) * 0.25);
        b[i] = ftz_canonical_f32((((ii * 5) % 17 - 8) as f32) * 0.5);
        c[i] = ftz_canonical_f32((((ii % 9) - 4) as f32) * 0.125);
        i += 1;
    }
    (a, b, c)
}

#[must_use]
pub fn compute_expected_golden_words() -> [u32; GOLDEN_OUTPUT_WORDS] {
    let (a, b, c) = generate_golden_inputs();
    let mut expected = [0u32; GOLDEN_OUTPUT_WORDS];
    let mut idx = 0;
    while idx < GOLDEN_VECTOR_COUNT {
        let av = a[idx];
        let bv = b[idx];
        let cv = c[idx];
        let prod = ftz_canonical_f32(av * bv);
        let sum_res = ftz_canonical_f32(prod + cv);
        let fma_res = sum_res;
        let sub_res = ftz_canonical_f32(fma_res - sum_res);

        let rns_a = ((idx % 251) as i32) - 125;
        let rns_b = (((idx * 17 + 3) % 251) as i32) - 125;
        let rns_acc = 64i32 * rns_a * rns_b;

        expected[idx * 4] = fma_res.to_bits();
        expected[idx * 4 + 1] = sum_res.to_bits();
        expected[idx * 4 + 2] = sub_res.to_bits();
        expected[idx * 4 + 3] = rns_acc as u32;
        idx += 1;
    }
    expected
}

#[must_use]
pub fn verify_golden_words(observed: &[u32; GOLDEN_OUTPUT_WORDS]) -> GoldenVerificationResult {
    let expected = compute_expected_golden_words();
    let mut mismatches = 0u32;
    let mut first_mismatch: Option<usize> = None;
    let mut rns_corrupted = false;

    let mut i = 0;
    while i < GOLDEN_OUTPUT_WORDS {
        if observed[i] != expected[i] {
            if first_mismatch.is_none() {
                first_mismatch = Some(i);
            }
            mismatches += 1;
            if (i & 3) == 3 {
                rns_corrupted = true;
            }
        }
        i += 1;
    }

    let grade = if mismatches == 0 {
        DeterminismGrade::BitExactVerified
    } else if !rns_corrupted && mismatches <= 8 {
        DeterminismGrade::BoundedHighamOnly
    } else {
        DeterminismGrade::QuarantinedNonDeterministic
    };

    GoldenVerificationResult {
        passed: mismatches == 0,
        mismatch_count: mismatches,
        first_mismatch_index: first_mismatch,
        grade,
    }
}

#[must_use]
pub fn evaluate_epoch4(
    observed_golden_words: &[u32; GOLDEN_OUTPUT_WORDS],
    tbase_floor_us: f64,
    granularity_us: f32,
) -> Epoch4Report {
    let golden = verify_golden_words(observed_golden_words);
    let baseline = midpoint_elapsed_us(tbase_floor_us, granularity_us) as f32;
    let headroom = if baseline <= 0.0 {
        0.0
    } else {
        let ratio = (EPOCH4_TBASE_WINDOW_US as f32) / baseline;
        if ratio > 1.0 { 1.0 } else { ratio }
    };

    Epoch4Report {
        golden,
        baseline_cadence_us: baseline,
        thermal_headroom_score: headroom,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_64vec_exact_pass_and_tamper_quarantine() {
        let mut expected = compute_expected_golden_words();
        let rep_ok = evaluate_epoch4(&expected, 2_900.0, 20.0);
        assert!(rep_ok.golden.passed);
        assert_eq!(rep_ok.golden.grade, DeterminismGrade::BitExactVerified);
        assert_eq!(rep_ok.golden.mismatch_count, 0);

        expected[3] ^= 1;
        let rep_bad = evaluate_epoch4(&expected, 2_900.0, 20.0);
        assert!(!rep_bad.golden.passed);
        assert_eq!(rep_bad.golden.first_mismatch_index, Some(3));
        assert_eq!(
            rep_bad.golden.grade,
            DeterminismGrade::QuarantinedNonDeterministic
        );
    }
}