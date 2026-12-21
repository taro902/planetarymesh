use std::hint::black_box;
use std::process::ExitCode;
use std::time::Instant;

use pm_numerics::{MERSENNE_P61, mersenne61_add, mersenne61_mul};
use pm_verify_adversarial::{
    FiatShamirTranscript, FreivaldsLayerTriple, derive_independent_challenges,
    verify_batched_bilinear_freivalds,
};

const DIM: usize = 64;
const MATRIX_ELEMS: usize = DIM * DIM;
const ITERATIONS: usize = 250;

fn main() -> ExitCode {
    let mut a = vec![0u64; MATRIX_ELEMS];
    let mut b = vec![0u64; MATRIX_ELEMS];
    let mut c = vec![0u64; MATRIX_ELEMS];

    for r in 0..DIM {
        for col in 0..DIM {
            a[r * DIM + col] = ((r * 131 + col * 17 + 5) as u64) % MERSENNE_P61;
            b[r * DIM + col] = ((r * 29 + col * 97 + 11) as u64) % MERSENNE_P61;
        }
    }

    for r in 0..DIM {
        for col in 0..DIM {
            let mut acc = 0u64;
            for k in 0..DIM {
                acc = mersenne61_add(acc, mersenne61_mul(a[r * DIM + k], b[k * DIM + col]));
            }
            c[r * DIM + col] = acc;
        }
    }

    let layers = [
        FreivaldsLayerTriple { m: DIM, k: DIM, n: DIM, a_m61: &a, b_m61: &b, c_m61: &c },
        FreivaldsLayerTriple { m: DIM, k: DIM, n: DIM, a_m61: &a, b_m61: &b, c_m61: &c },
        FreivaldsLayerTriple { m: DIM, k: DIM, n: DIM, a_m61: &a, b_m61: &b, c_m61: &c },
        FreivaldsLayerTriple { m: DIM, k: DIM, n: DIM, a_m61: &a, b_m61: &b, c_m61: &c },
    ];
    let payload_bytes = layers.len() * MATRIX_ELEMS * 8;
    assert_eq!(payload_bytes, 131_072);

    let mut transcript = FiatShamirTranscript::new(b"PM-BENCH-FREIVALDS-128KIB");
    let start = Instant::now();
    let mut verified = 0usize;

    for _ in 0..ITERATIONS {
        let ch = derive_independent_challenges(&mut transcript);
        match verify_batched_bilinear_freivalds(black_box(&layers), black_box(&ch)) {
            Ok(res) if res.passed => verified += 1,
            _ => return ExitCode::FAILURE,
        }
    }

    let elapsed_us = start.elapsed().as_micros().max(1);
    let avg_us = (elapsed_us as f64) / (ITERATIONS as f64);
    let mib_per_sec =
        ((payload_bytes as f64) * (ITERATIONS as f64) / (1024.0 * 1024.0)) / ((elapsed_us as f64) * 1e-6);

    println!(
        "bilinear_freivalds_128kib_auditor: verified={verified}/{ITERATIONS} payload_bytes={payload_bytes} avg_us={avg_us:.2} throughput_mib_s={mib_per_sec:.2}"
    );
    ExitCode::SUCCESS
}