use crate::tit_for_tat_accounting::{
    BPS_SCALE, TitForTatConfig, TitForTatError, TitForTatLedger,
};

fn pick_adv_u64(sel: u8) -> u64 {
    match sel & 7 {
        0 => 0,
        1 => 1,
        2 => 200,
        3 => 500,
        4 => 1_000,
        5 => 1_500,
        6 => u64::MAX - 500,
        _ => u64::MAX,
    }
}

fn pick_bps(sel: u8) -> u32 {
    match sel & 7 {
        0 => 0,
        1 => 1,
        2 => 1_000,
        3 => 2_500,
        4 => 5_000,
        5 => 8_000,
        6 => 9_999,
        _ => 10_000,
    }
}

#[kani::proof]
#[kani::unwind(66)]
fn proof_tft_credit_conservation() {
    let peer_id: u64 = kani::any();
    let decay_bps: u32 = pick_bps(kani::any());
    let contrib: u64 = u64::from(kani::any::<u16>());
    if !(contrib >= 1 && contrib <= 2_000) {
        return;
    }
    let consume_debt: u64 = u64::from(kani::any::<u16>());
    if !(consume_debt >= 1 && consume_debt <= 400) {
        return;
    }
    let consume_after: u64 = u64::from(kani::any::<u16>());
    if !(consume_after >= 1 && consume_after <= 1_500) {
        return;
    }

    let cfg = TitForTatConfig {
        max_credit_window: 1_000,
        max_debt_cap: 200,
        decay_bps,
        min_reciprocity_bps: 8_000,
        throttle_floor_bps: 1_000,
    };
    let mut ledger = match TitForTatLedger::new(cfg) {
        Ok(l) => l,
        Err(_) => {
            kani::assert(false, "valid tit-for-tat config must construct ledger");
            return;
        }
    };
    if ledger.register_peer(peer_id).is_err() {
        kani::assert(false, "first peer registration must succeed");
        return;
    }
    kani::assert(
        ledger.check_conservation_invariant(),
        "empty ledger satisfies conservation",
    );

    let _ = ledger.request_compute_consumption(peer_id, consume_debt);
    kani::assert(
        ledger.check_conservation_invariant(),
        "consumption preserves conservation",
    );

    if ledger.record_verified_contribution(peer_id, contrib).is_err() {
        kani::assert(false, "bounded verified contribution must succeed");
        return;
    }
    kani::assert(
        ledger.check_conservation_invariant(),
        "verified contribution preserves conservation",
    );

    let _ = ledger.request_compute_consumption(peer_id, consume_after);
    kani::assert(
        ledger.check_conservation_invariant(),
        "post-contribution consumption preserves conservation",
    );

    if ledger.apply_epoch_decay().is_err() {
        kani::assert(false, "epoch decay must succeed");
        return;
    }
    kani::assert(
        ledger.check_conservation_invariant(),
        "epoch decay preserves conservation",
    );
}

#[kani::proof]
#[kani::unwind(66)]
fn proof_tft_no_overflow_or_panic_adversarial() {
    let decay_bps: u32 = pick_bps(kani::any());
    let contrib1: u64 = pick_adv_u64(kani::any());
    let contrib2: u64 = pick_adv_u64(kani::any());
    let consume_adv: u64 = pick_adv_u64(kani::any());

    let cfg = TitForTatConfig {
        max_credit_window: 1_000,
        max_debt_cap: 500,
        decay_bps,
        min_reciprocity_bps: 5_000,
        throttle_floor_bps: 1_000,
    };
    let mut ledger = match TitForTatLedger::new(cfg) {
        Ok(l) => l,
        Err(_) => {
            kani::assert(false, "valid config must construct ledger");
            return;
        }
    };
    if ledger.register_peer(1).is_err() || ledger.register_peer(2).is_err() {
        kani::assert(false, "registering two distinct peers must succeed");
        return;
    }

    let r1 = ledger.record_verified_contribution(1, contrib1);
    if contrib1 == 0 {
        kani::assert(
            r1 == Err(TitForTatError::ZeroWorkUnits),
            "zero contribution rejected",
        );
    } else {
        kani::assert(r1.is_ok(), "non-zero contribution never fails or overflows");
    }
    kani::assert(
        ledger.check_conservation_invariant(),
        "invariant holds after adversarial contribution 1",
    );

    let r2 = ledger.record_verified_contribution(2, contrib2);
    if contrib2 == 0 {
        kani::assert(
            r2 == Err(TitForTatError::ZeroWorkUnits),
            "zero contribution rejected for peer 2",
        );
    } else {
        kani::assert(
            r2.is_ok(),
            "non-zero adversarial contribution 2 clamps without overflow",
        );
    }
    kani::assert(
        ledger.check_conservation_invariant(),
        "invariant holds after adversarial contribution 2",
    );

    let rc = ledger.request_compute_consumption(1, consume_adv);
    if consume_adv == 0 {
        kani::assert(
            rc == Err(TitForTatError::ZeroWorkUnits),
            "zero consumption rejected",
        );
    }
    kani::assert(
        ledger.check_conservation_invariant(),
        "invariant holds after adversarial consumption",
    );

    if ledger.apply_epoch_decay().is_err() {
        kani::assert(false, "epoch decay must not fail under adversarial balances");
        return;
    }
    kani::assert(
        ledger.check_conservation_invariant(),
        "invariant holds after adversarial epoch decay",
    );

    match ledger.throttle_bps(1) {
        Ok(bps) => {
            kani::assert(
                bps >= cfg.throttle_floor_bps && bps <= BPS_SCALE,
                "throttle bps remains bounded",
            );
        }
        Err(_) => {
            kani::assert(false, "registered peer throttle bps must succeed");
        }
    }
}

#[kani::proof]
#[kani::unwind(66)]
fn proof_tft_freerider_throttle_and_debt_cap() {
    let peer_id: u64 = kani::any();
    let max_debt_cap: u64 = u64::from(kani::any::<u16>());
    if !(max_debt_cap <= 500) {
        return;
    }
    let floor_bps: u32 = pick_bps(kani::any());
    let min_reciprocity_bps: u32 = pick_bps(kani::any());
    let extra: u64 = pick_adv_u64(kani::any());
    if !(extra >= 1) {
        return;
    }

    let cfg = TitForTatConfig {
        max_credit_window: 1_000,
        max_debt_cap,
        decay_bps: 1_000,
        min_reciprocity_bps,
        throttle_floor_bps: floor_bps,
    };
    let mut ledger = match TitForTatLedger::new(cfg) {
        Ok(l) => l,
        Err(_) => {
            kani::assert(false, "valid config must construct ledger");
            return;
        }
    };
    if ledger.register_peer(peer_id).is_err() {
        kani::assert(false, "peer registration must succeed");
        return;
    }

    if max_debt_cap > 0 {
        let initial = ledger.request_compute_consumption(peer_id, max_debt_cap);
        kani::assert(
            initial == Ok(0),
            "free-rider up to debt cap redeems zero credits",
        );
    }

    let rejected = ledger.request_compute_consumption(peer_id, extra);
    kani::assert(
        rejected == Err(TitForTatError::DebtCapExceeded),
        "free-rider request above debt cap must be rejected",
    );

    let acct = match ledger.account(peer_id) {
        Ok(a) => a,
        Err(_) => {
            kani::assert(false, "registered peer account must exist");
            return;
        }
    };
    kani::assert(
        acct.throttled_requests == 1,
        "throttled_requests increments on debt cap rejection",
    );
    kani::assert(
        acct.debt_balance == max_debt_cap,
        "debt balance remains capped at max_debt_cap",
    );

    let bps = match ledger.throttle_bps(peer_id) {
        Ok(b) => b,
        Err(_) => {
            kani::assert(false, "throttle_bps must succeed for registered peer");
            return;
        }
    };
    kani::assert(
        bps >= floor_bps && bps <= BPS_SCALE,
        "throttle_bps stays within [throttle_floor_bps, BPS_SCALE]",
    );
    kani::assert(
        ledger.check_conservation_invariant(),
        "conservation invariant holds after debt cap rejection",
    );
}

#[kani::proof]
#[kani::unwind(66)]
fn proof_tft_monotonic_credit_redemption() {
    let peer_id: u64 = kani::any();
    let contrib: u64 = kani::any();
    if !(contrib >= 1 && contrib <= 1_000) {
        return;
    }
    let redeem: u64 = kani::any();
    if !(redeem >= 1 && redeem <= contrib) {
        return;
    }

    let cfg = TitForTatConfig {
        max_credit_window: 1_000,
        max_debt_cap: 200,
        decay_bps: 1_000,
        min_reciprocity_bps: 8_000,
        throttle_floor_bps: 1_000,
    };
    let mut ledger = match TitForTatLedger::new(cfg) {
        Ok(l) => l,
        Err(_) => {
            kani::assert(false, "valid config must construct ledger");
            return;
        }
    };
    if ledger.register_peer(peer_id).is_err() {
        kani::assert(false, "peer registration must succeed");
        return;
    }
    if ledger.record_verified_contribution(peer_id, contrib) != Ok(contrib) {
        kani::assert(false, "contribution within window must credit identically");
        return;
    }

    let before = match ledger.account(peer_id) {
        Ok(a) => a,
        Err(_) => {
            kani::assert(false, "peer account before redemption must exist");
            return;
        }
    };
    let before_total_redeemed = ledger.total_credits_redeemed;

    let res = ledger.request_compute_consumption(peer_id, redeem);
    kani::assert(res == Ok(redeem), "credit redemption returns exact redeemed amount");

    let after = match ledger.account(peer_id) {
        Ok(a) => a,
        Err(_) => {
            kani::assert(false, "peer account after redemption must exist");
            return;
        }
    };
    let after_total_redeemed = ledger.total_credits_redeemed;

    kani::assert(
        after.credit_balance < before.credit_balance,
        "credit balance strictly decreases on positive redemption",
    );
    kani::assert(
        before.credit_balance - after.credit_balance == redeem,
        "balance decrease equals redeemed amount",
    );
    kani::assert(
        after.consumed_work - before.consumed_work == redeem,
        "consumed_work increases identically to redeemed amount",
    );
    kani::assert(
        after_total_redeemed - before_total_redeemed == redeem,
        "total_credits_redeemed increases identically to redeemed amount",
    );
    kani::assert(
        after.debt_balance == 0,
        "pure credit redemption incurs zero debt",
    );
    kani::assert(
        ledger.check_conservation_invariant(),
        "conservation holds after monotonic credit redemption",
    );
}
