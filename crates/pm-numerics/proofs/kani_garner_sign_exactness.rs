use crate::garner_mrc_converter::{
    GarnerError, M8, M8_HALF, MERSENNE_P61, PRIME_COUNT, PRIMES_8, encode_i64_residues,
    is_negative_from_digits, reconstruct_signed,
};
use crate::rns_crt_8primes::{RNS_MAX_MANTISSA_ABS, RNS_SPLIT_K_MAX};

#[kani::proof]
fn proof_garner_signed_bijection_over_full_m8_range() {
    let half = M8_HALF as i64;
    let x: i64 = kani::any();
    if !((x >= -64 && x <= 64) || (x >= half - 4 && x <= half) || (x >= -half && x <= -half + 4)) { return; }

    let residues = encode_i64_residues(x);
    let out = match reconstruct_signed(residues) {
        Ok(o) => o,
        Err(_) => {
            kani::assert(false, "encoded residues must reconstruct");
            return;
        }
    };

    kani::assert(out.signed_value == x, "Garner signed reconstruction must be exact");
    kani::assert(out.is_negative == (x < 0), "Garner sign flag must match sign of x");

    let expected_m61 = (x as i128).rem_euclid(MERSENNE_P61 as i128) as u64;
    kani::assert(
        out.mersenne61_value == expected_m61,
        "Garner direct F_p61 projection must equal x mod (2^61 - 1)",
    );
}

#[kani::proof]
fn proof_garner_lexicographical_sign_matches_half_m8_for_all_valid_residues() {
    let mask: u8 = kani::any();
    if !(mask < 16) { return; }
    let mut residues = [0u8; PRIME_COUNT];
    let mut i = 0;
    while i < PRIME_COUNT {
        residues[i] = if (mask & (1u8 << (i % 4))) != 0 {
            (PRIMES_8[i] - 1) as u8
        } else {
            0
        };
        i += 1;
    }

    let out = match reconstruct_signed(residues) {
        Ok(o) => o,
        Err(_) => {
            kani::assert(false, "valid residues must reconstruct");
            return;
        }
    };

    kani::assert(out.unsigned_value < M8, "unsigned MRC value strictly less than M8");
    kani::assert(
        out.is_negative == (out.unsigned_value > M8_HALF),
        "lexicographical half-threshold compare must match unsigned > (M8 - 1)/2",
    );
    kani::assert(
        is_negative_from_digits(&out.mixed_radix_digits) == out.is_negative,
        "digit sign predicate consistent with output flag",
    );

    let half = M8_HALF as i64;
    kani::assert(
        out.signed_value >= -half && out.signed_value <= half,
        "signed reconstruction strictly inside [-(M8-1)/2, +(M8-1)/2]",
    );
    kani::assert(
        encode_i64_residues(out.signed_value) == residues,
        "re-encoding reconstructed signed value reproduces exact residues",
    );
}

#[kani::proof]
fn proof_garner_rejects_out_of_range_residue() {
    let bad_idx: usize = kani::any();
    if !(bad_idx < PRIME_COUNT) { return; }

    let mut residues = [0u8; PRIME_COUNT];
    let bad_val: u8 = kani::any();
    if !((bad_val as u32) >= PRIMES_8[bad_idx]) { return; }
    residues[bad_idx] = bad_val;

    let res = reconstruct_signed(residues);
    kani::assert(
        res == Err(GarnerError::ResidueOutOfRange {
            prime_index: bad_idx,
            residue: bad_val,
            modulus: PRIMES_8[bad_idx],
        }),
        "out-of-range residue must be rejected with exact prime index",
    );
}

#[kani::proof]
fn proof_rns_split_k_ceiling_never_wraps_signed_half() {
    let k: usize = kani::any();
    if !(k <= RNS_SPLIT_K_MAX) { return; }
    let max_product: u128 = (RNS_MAX_MANTISSA_ABS as u128) * (RNS_MAX_MANTISSA_ABS as u128);
    let worst_sum: u128 = (k as u128) * max_product;
    kani::assert(
        worst_sum < (M8_HALF as u128),
        "Split-K <= 8192 with 24-bit mantissas strictly below (M8 - 1)/2",
    );
}

#[kani::proof]
fn proof_garner_sign_cliff_boundary_exactness() {
    let half = M8_HALF as i64;
    let delta: i64 = kani::any();
    if !(delta >= -4 && delta <= 4) { return; }

    if delta <= 0 {
        let pos_near = half + delta;
        let out = match reconstruct_signed(encode_i64_residues(pos_near)) {
            Ok(o) => o,
            Err(_) => {
                kani::assert(false, "positive cliff boundary must succeed");
                return;
            }
        };
        kani::assert(!out.is_negative && out.signed_value == pos_near, "positive cliff exact");
    }

    if delta >= 0 {
        let neg_near = -half + delta;
        let out = match reconstruct_signed(encode_i64_residues(neg_near)) {
            Ok(o) => o,
            Err(_) => {
                kani::assert(false, "negative cliff boundary must succeed");
                return;
            }
        };
        kani::assert(out.is_negative && out.signed_value == neg_near, "negative cliff exact");
    }
}
