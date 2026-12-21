use pm_zk_sumcheck::field_ext2::Ext2;
use pm_zk_sumcheck::logup_nonlinear::{build_exp2_q824_table, prove_logup, verify_logup};
use pm_zk_sumcheck::multilinear_sumcheck::{prove_matmul_sumcheck, verify_matmul_sumcheck};
use pm_zk_sumcheck::transcript_blake3::FiatShamirTranscript;

#[test]
fn fmea_p6_nonlinear_1bit_backdoor_caught_100pct_by_logup_and_sumcheck() {
    let table = build_exp2_q824_table(256);
    let mut queries = Vec::with_capacity(1024);
    for i in 0..1024 {
        queries.push(table[(i * 29 + 7) % table.len()]);
    }

    let mut tp = FiatShamirTranscript::new(b"fmea-logup-p6");
    let Some(proof) = prove_logup(&queries, &table, &mut tp) else {
        assert!(core::hint::black_box(false));
        return;
    };
    let mut tv_honest = FiatShamirTranscript::new(b"fmea-logup-p6");
    assert!(verify_logup(&queries, &table, &proof, &mut tv_honest));

    let mut poisoned = queries.clone();
    poisoned[777].output_q824 ^= 1;
    let mut tv_poison = FiatShamirTranscript::new(b"fmea-logup-p6");
    assert!(!verify_logup(&poisoned, &table, &proof, &mut tv_poison));

    let mut a = Vec::with_capacity(64);
    let mut b = Vec::with_capacity(64);
    for i in 0..64 {
        a.push(Ext2::from_base((i as u64) * 5 + 1));
        b.push(Ext2::from_base((i as u64) * 13 + 3));
    }
    let mut c = vec![Ext2::ZERO; 64];
    for r in 0..8 {
        for col in 0..8 {
            let mut acc = Ext2::ZERO;
            for k in 0..8 {
                acc = acc.add(a[r * 8 + k].mul(b[k * 8 + col]));
            }
            c[r * 8 + col] = acc;
        }
    }
    let mut tm_p = FiatShamirTranscript::new(b"fmea-mm-p6");
    let Some((_rx, _ry, _claim, mm_proof)) = prove_matmul_sumcheck(&a, &b, &c, 3, 3, 3, &mut tm_p) else {
        assert!(core::hint::black_box(false));
        return;
    };
    let mut tm_v = FiatShamirTranscript::new(b"fmea-mm-p6");
    assert!(verify_matmul_sumcheck(&a, &b, &c, 3, 3, 3, &mm_proof, &mut tm_v));

    c[41] = c[41].add(Ext2::ONE);
    let mut tm_bad = FiatShamirTranscript::new(b"fmea-mm-p6");
    assert!(!verify_matmul_sumcheck(&a, &b, &c, 3, 3, 3, &mm_proof, &mut tm_bad));
}