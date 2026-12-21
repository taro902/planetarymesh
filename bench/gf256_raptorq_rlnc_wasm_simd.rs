use std::hint::black_box;
use std::process::ExitCode;
use std::time::Instant;

use pm_abi::{
    RLNC_CIPHERTEXT_BYTES, RLNC_COEFFS_BYTES, RLNC_HM_MAC_BYTES, WIRE_MAX_PAYLOAD_BYTES,
};
use pm_fec_transport::{
    HM_MAC_KEY_LEN, RecodePacketView, compute_hm_mac_128, derive_recoding_weights,
    gf256_mul_acc_slice, raptorq_encode_repair_symbol, recode_rlnc_packets, verify_hm_mac_128,
};

const RECODE_ITERS: usize = 20_000;
const MAC_ITERS: usize = 2_000;
const RAPTORQ_ITERS: usize = 20_000;

fn main() -> ExitCode {
    let key = [0x4Au8; HM_MAC_KEY_LEN];
    let mut c0 = [0u8; RLNC_COEFFS_BYTES];
    let mut c1 = [0u8; RLNC_COEFFS_BYTES];
    let mut c2 = [0u8; RLNC_COEFFS_BYTES];
    let mut c3 = [0u8; RLNC_COEFFS_BYTES];
    c0[0] = 1;
    c1[1] = 1;
    c2[2] = 1;
    c3[3] = 1;

    let ct0 = [0x11u8; RLNC_CIPHERTEXT_BYTES];
    let ct1 = [0x22u8; RLNC_CIPHERTEXT_BYTES];
    let ct2 = [0x33u8; RLNC_CIPHERTEXT_BYTES];
    let ct3 = [0x44u8; RLNC_CIPHERTEXT_BYTES];

    let t0 = compute_hm_mac_128(&key, 1, 1, &c0, &ct0);
    let t1 = compute_hm_mac_128(&key, 1, 1, &c1, &ct1);
    let t2 = compute_hm_mac_128(&key, 1, 1, &c2, &ct2);
    let t3 = compute_hm_mac_128(&key, 1, 1, &c3, &ct3);

    let views = [
        RecodePacketView { coeffs: &c0, hm_mac: &t0, ciphertext: &ct0 },
        RecodePacketView { coeffs: &c1, hm_mac: &t1, ciphertext: &ct1 },
        RecodePacketView { coeffs: &c2, hm_mac: &t2, ciphertext: &ct2 },
        RecodePacketView { coeffs: &c3, hm_mac: &t3, ciphertext: &ct3 },
    ];
    let mut weights = [0u8; 4];
    derive_recoding_weights(0xABCD_1234, 1, &mut weights);

    let mut out_c = [0u8; RLNC_COEFFS_BYTES];
    let mut out_t = [0u8; RLNC_HM_MAC_BYTES];
    let mut out_ct = [0u8; RLNC_CIPHERTEXT_BYTES];

    let t_recode = Instant::now();
    for _ in 0..RECODE_ITERS {
        if recode_rlnc_packets(
            black_box(&views),
            black_box(&weights),
            &mut out_c,
            &mut out_t,
            &mut out_ct,
        )
        .is_err()
        {
            return ExitCode::FAILURE;
        }
    }
    let recode_us = t_recode.elapsed().as_micros().max(1);

    let t_mac = Instant::now();
    for _ in 0..MAC_ITERS {
        if verify_hm_mac_128(
            black_box(&key),
            1,
            1,
            black_box(&out_c),
            black_box(&out_t),
            black_box(&out_ct),
        )
        .is_err()
        {
            return ExitCode::FAILURE;
        }
    }
    let mac_us = t_mac.elapsed().as_micros().max(1);

    let src_sym0 = [0x5Au8; WIRE_MAX_PAYLOAD_BYTES];
    let src_sym1 = [0xA5u8; WIRE_MAX_PAYLOAD_BYTES];
    let src_sym2 = [0x3Cu8; WIRE_MAX_PAYLOAD_BYTES];
    let src_sym3 = [0xC3u8; WIRE_MAX_PAYLOAD_BYTES];
    let src_refs: [&[u8]; 4] = [&src_sym0, &src_sym1, &src_sym2, &src_sym3];
    let mut coeff_scratch = [0u8; 4];
    let mut repair = [0u8; WIRE_MAX_PAYLOAD_BYTES];

    let t_rq = Instant::now();
    for esi in 4..(4 + RAPTORQ_ITERS as u32) {
        if raptorq_encode_repair_symbol(black_box(&src_refs), esi, &mut coeff_scratch, &mut repair)
            .is_err()
        {
            return ExitCode::FAILURE;
        }
    }
    let rq_us = t_rq.elapsed().as_micros().max(1);

    let mut acc_buf = [0u8; RLNC_CIPHERTEXT_BYTES];
    gf256_mul_acc_slice(&mut acc_buf, &ct0, 0xB7);
    let _ = black_box(acc_buf[0]);

    let recode_mib_s = ((RECODE_ITERS as f64) * 4.0 * (RLNC_CIPHERTEXT_BYTES as f64)
        / (1024.0 * 1024.0))
        / ((recode_us as f64) * 1e-6);
    let mac_us_per_pkt = (mac_us as f64) / (MAC_ITERS as f64);
    let rq_mib_s = ((RAPTORQ_ITERS as f64) * (WIRE_MAX_PAYLOAD_BYTES as f64) / (1024.0 * 1024.0))
        / ((rq_us as f64) * 1e-6);

    println!(
        "gf256_raptorq_rlnc_wasm_simd: recode_mib_s={recode_mib_s:.2} hm_mac_us={mac_us_per_pkt:.2} raptorq_repair_mib_s={rq_mib_s:.2}"
    );
    ExitCode::SUCCESS
}