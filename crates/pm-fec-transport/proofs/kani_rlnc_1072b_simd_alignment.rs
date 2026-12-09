use pm_abi::{
    RLNC_CIPHERTEXT_BYTES, RLNC_COEFFS_BYTES, RLNC_HM_MAC_BYTES, RLNC_SIMD128_CHUNK_BYTES,
    RLNC_SIMD128_CHUNKS, WIRE_MAX_PAYLOAD_BYTES,
};

use crate::raptorq_rfc6330_gf256::gf256_mul;

#[kani::proof]
fn proof_rlnc_type8_body_1072b_exact_simd128_alignment() {
    kani::assert(
        RLNC_COEFFS_BYTES + RLNC_HM_MAC_BYTES + RLNC_CIPHERTEXT_BYTES == WIRE_MAX_PAYLOAD_BYTES,
        "32 + 16 + 1072 == 1120 B wire payload",
    );
    kani::assert(
        RLNC_CIPHERTEXT_BYTES == RLNC_SIMD128_CHUNKS * RLNC_SIMD128_CHUNK_BYTES,
        "1072 B ciphertext == exact 67 x 16 B WASM SIMD128 vectors",
    );
    kani::assert(RLNC_COEFFS_BYTES % RLNC_SIMD128_CHUNK_BYTES == 0, "32 B coeffs is 2 x v128");
    kani::assert(RLNC_HM_MAC_BYTES % RLNC_SIMD128_CHUNK_BYTES == 0, "16 B HM-MAC is 1 x v128");
    kani::assert(
        WIRE_MAX_PAYLOAD_BYTES / RLNC_SIMD128_CHUNK_BYTES == 70,
        "full 1120 B RLNC body is exact 70 x v128 lanes with zero scalar tail",
    );
}

#[kani::proof]
fn proof_gf256_distributivity_and_associativity_for_homomorphic_recoding() {
    let a: u8 = kani::any();
    let b: u8 = kani::any();
    let w: u8 = kani::any();

    kani::assert(
        gf256_mul(w, a ^ b) == (gf256_mul(w, a) ^ gf256_mul(w, b)),
        "GF(256) multiplication distributes over XOR addition",
    );
    kani::assert(
        gf256_mul(2, gf256_mul(w, a)) == gf256_mul(gf256_mul(2, w), a),
        "GF(256) generator x=2 associativity implies full associative ring",
    );
    kani::assert(gf256_mul(a, b) == gf256_mul(b, a), "GF(256) multiplication is commutative");
    kani::assert(gf256_mul(a, 1) == a && gf256_mul(a, 0) == 0, "GF(256) identity and zero");
}