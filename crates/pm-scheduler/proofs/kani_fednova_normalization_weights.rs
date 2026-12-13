use crate::streaming_fednova_diloco::{
    FedNovaError, FedNovaWorkerReport, compute_fednova_exact_weights,
};

#[kani::proof]
fn proof_fednova_exact_weights_objective_consistency_and_positivity() {
    let p0: u64 = kani::any();
    let p1: u64 = kani::any();
    let p2: u64 = kani::any();
    if !(p0 >= 1 && p0 <= 8) { return; }
    if !(p1 >= 1 && p1 <= 8) { return; }
    if !(p2 >= 1 && p2 <= 8) { return; }

    let tau0: u32 = kani::any();
    let tau1: u32 = kani::any();
    let tau2: u32 = kani::any();
    if !(tau0 >= 1 && tau0 <= 8) { return; }
    if !(tau1 >= 1 && tau1 <= 8) { return; }
    if !(tau2 >= 1 && tau2 <= 8) { return; }

    let reports = [
        FedNovaWorkerReport {
            worker_id: 0,
            data_weight: p0,
            local_steps_tau: tau0,
        },
        FedNovaWorkerReport {
            worker_id: 1,
            data_weight: p1,
            local_steps_tau: tau1,
        },
        FedNovaWorkerReport {
            worker_id: 2,
            data_weight: p2,
            local_steps_tau: tau2,
        },
    ];

    let plan = match compute_fednova_exact_weights(&reports) {
        Ok(p) => p,
        Err(_) => {
            kani::assert(false, "valid heterogeneous worker cohort must produce exact weights");
            return;
        }
    };

    let sum_p = (p0 as u128) + (p1 as u128) + (p2 as u128);
    kani::assert(plan.total_data_weight as u128 == sum_p, "total data weight conserved");

    let expected_tau_eff_num =
        (p0 as u128) * (tau0 as u128) + (p1 as u128) * (tau1 as u128) + (p2 as u128) * (tau2 as u128);
    kani::assert(
        plan.tau_eff_numerator == expected_tau_eff_num,
        "tau_eff numerator matches sum(p_i * tau_i)",
    );

    let mut unbiased_lhs_num: u128 = 0;
    let common_den = sum_p * sum_p;
    let mut i = 0;
    while i < 3 {
        let w = plan.weights[i];
        kani::assert(w.weight_numerator > 0 && w.weight_denominator > 0, "strictly positive weight");
        kani::assert(
            w.weight_denominator == common_den * (w.local_steps_tau as u128),
            "exact denominator sum_p^2 * tau_i",
        );
        unbiased_lhs_num += w.weight_numerator;
        i += 1;
    }

    kani::assert(
        unbiased_lhs_num == sum_p * expected_tau_eff_num,
        "sum(w_i * tau_i) == tau_eff exact unbiasedness across heterogeneous steps",
    );
}

#[kani::proof]
fn proof_fednova_uniform_steps_collapses_to_standard_fedavg() {
    let p0: u64 = kani::any();
    let p1: u64 = kani::any();
    if !(p0 >= 1 && p0 <= 16) { return; }
    if !(p1 >= 1 && p1 <= 16) { return; }

    let tau: u32 = kani::any();
    if !(tau >= 1 && tau <= 16) { return; }

    let reports = [
        FedNovaWorkerReport {
            worker_id: 0,
            data_weight: p0,
            local_steps_tau: tau,
        },
        FedNovaWorkerReport {
            worker_id: 1,
            data_weight: p1,
            local_steps_tau: tau,
        },
    ];

    let plan = match compute_fednova_exact_weights(&reports) {
        Ok(p) => p,
        Err(_) => {
            kani::assert(false, "uniform cohort must succeed");
            return;
        }
    };

    let sum_p = (p0 as u128) + (p1 as u128);
    kani::assert(
        plan.tau_eff_numerator == sum_p * (tau as u128),
        "uniform tau_eff == tau",
    );
    kani::assert(
        (plan.weights[0].weight_numerator as u64 as u128) * (sum_p as u64 as u128) == (p0 as u128) * (plan.weights[0].weight_denominator as u64 as u128),
        "worker 0 weight reduces identically to p0 / (p0 + p1)",
    );
    kani::assert(
        (plan.weights[1].weight_numerator as u64 as u128) * (sum_p as u64 as u128) == (p1 as u128) * (plan.weights[1].weight_denominator as u64 as u128),
        "worker 1 weight reduces identically to p1 / (p0 + p1)",
    );
}

#[kani::proof]
fn proof_fednova_monotonic_step_normalization_prevents_fast_worker_dominance() {
    let p: u64 = kani::any();
    if !(p >= 1 && p <= 64) { return; }
    let tau_fast: u32 = kani::any();
    let tau_slow: u32 = kani::any();
    if !(tau_slow >= 1 && tau_fast > tau_slow && tau_fast <= 32) { return; }

    let reports = [
        FedNovaWorkerReport {
            worker_id: 0,
            data_weight: p,
            local_steps_tau: tau_fast,
        },
        FedNovaWorkerReport {
            worker_id: 1,
            data_weight: p,
            local_steps_tau: tau_slow,
        },
    ];

    let plan = match compute_fednova_exact_weights(&reports) {
        Ok(pl) => pl,
        Err(_) => {
            kani::assert(false, "valid cohort");
            return;
        }
    };

    let w_fast_cross = (plan.weights[0].weight_numerator as u64 as u128) * (plan.weights[1].weight_denominator as u64 as u128);
    let w_slow_cross = (plan.weights[1].weight_numerator as u64 as u128) * (plan.weights[0].weight_denominator as u64 as u128);
    kani::assert(
        w_fast_cross < w_slow_cross,
        "faster worker with equal data weight receives strictly smaller per-delta weight",
    );
}

#[kani::proof]
fn proof_fednova_rejects_zero_steps_or_zero_weight() {
    let bad_steps = [FedNovaWorkerReport {
        worker_id: 0,
        data_weight: 100,
        local_steps_tau: 0,
    }];
    kani::assert(
        compute_fednova_exact_weights(&bad_steps)
            == Err(FedNovaError::ZeroLocalSteps { worker_index: 0 }),
        "zero local steps rejected",
    );

    let bad_weight = [FedNovaWorkerReport {
        worker_id: 0,
        data_weight: 0,
        local_steps_tau: 10,
    }];
    kani::assert(
        compute_fednova_exact_weights(&bad_weight)
            == Err(FedNovaError::ZeroDataWeight { worker_index: 0 }),
        "zero data weight rejected",
    );
}