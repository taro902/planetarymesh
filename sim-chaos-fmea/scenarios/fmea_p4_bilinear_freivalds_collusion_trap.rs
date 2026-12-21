use pm_verify_adversarial::{
    DefconCircuitBreaker, DefconLevel, FiatShamirTranscript, FreivaldsLayerTriple, PeerReputation,
    ReputationStatus, derive_independent_challenges, verify_batched_bilinear_freivalds,
};

#[test]
fn fmea_p4_independent_alpha_freivalds_catches_colluding_layer_forgery_and_slashes() {
    let a0 = [2u64, 3, 4, 5];
    let b0 = [6u64, 7, 8, 9];
    let c0_exact = [36u64, 41, 64, 73];

    let a1 = [1u64, 4, 2, 3];
    let b1 = [5u64, 1, 2, 6];
    let c1_forged = [13u64, 25, 16, 21];

    let layers = [
        FreivaldsLayerTriple { m: 2, k: 2, n: 2, a_m61: &a0, b_m61: &b0, c_m61: &c0_exact },
        FreivaldsLayerTriple { m: 2, k: 2, n: 2, a_m61: &a1, b_m61: &b1, c_m61: &c1_forged },
    ];

    let mut tr = FiatShamirTranscript::new(b"PM-FMEA-P4-COLLUSION");
    let ch = derive_independent_challenges(&mut tr);
    assert_ne!(ch[0].alpha, ch[1].alpha);

    let Ok(res) = verify_batched_bilinear_freivalds(&layers, &ch) else {
        assert_eq!(0, 1);
        return;
    };
    assert!(!res.passed);

    let mut rep = PeerReputation::new_probationary();
    for _ in 0..77 {
        assert!(rep.record_honest_epoch().is_ok());
    }
    assert_eq!(rep.status(), ReputationStatus::EligibleValidator);
    rep.cliff_slash();
    assert_eq!(rep.status(), ReputationStatus::SlashedQuarantined);
    assert_eq!(rep.score(), 0.0);

    let mut defcon = DefconCircuitBreaker::new();
    for _ in 0..98 {
        let _ = defcon.record_audit_outcome(false);
    }
    let _ = defcon.record_audit_outcome(true);
    let tripped = defcon.record_audit_outcome(true);
    assert_eq!(tripped.level, DefconLevel::Defcon2CircuitTripped);
    assert!(tripped.freeze_outer_aggregation);
}