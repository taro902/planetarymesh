use pm_scheduler::{
    DILOCO_OUTER_LR, DILOCO_OUTER_MOMENTUM, NesterovOuterStalenessDamper, StreamingFedNovaRound,
};

#[test]
fn fmea_p3_heterogeneous_50x_step_spread_preserves_unbiased_outer_update() {
    let Ok(mut round) = StreamingFedNovaRound::<4>::try_new(0.0) else {
        assert_eq!(0, 1);
        return;
    };

    let true_grad = [1.5f32, -0.75, 2.25, -1.0];
    let steps = [500u32, 120, 40, 10];
    for &tau in &steps {
        let delta = [
            true_grad[0] * (tau as f32),
            true_grad[1] * (tau as f32),
            true_grad[2] * (tau as f32),
            true_grad[3] * (tau as f32),
        ];
        assert_eq!(round.absorb_worker_delta(250, tau, 1.0, &delta), Ok(()));
    }

    let mut outer_delta = [0.0f32; 4];
    let Ok(tau_eff) = round.finalize_outer_delta(&mut outer_delta) else {
        assert_eq!(0, 1);
        return;
    };
    assert!((tau_eff - 167.5).abs() < 0.1);
    for i in 0..4 {
        assert!((outer_delta[i] - true_grad[i] * tau_eff).abs() < 0.05);
    }

    let mut opt = NesterovOuterStalenessDamper::<4>::new(DILOCO_OUTER_LR, DILOCO_OUTER_MOMENTUM);
    let mut weights = [100.0f32; 4];
    assert_eq!(opt.apply_outer_step(&mut weights, &outer_delta, 1), Ok(0.5));
    assert!(weights[0] < 100.0 && weights[1] > 100.0);
}