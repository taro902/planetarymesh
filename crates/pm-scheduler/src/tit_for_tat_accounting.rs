pub const Q16_ONE: u64 = 65_536;
pub const BPS_SCALE: u32 = 10_000;
pub const TFT_MAX_PEERS: usize = 64;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TitForTatError {
    CapacityExceeded,
    DuplicatePeer,
    UnknownPeer,
    ZeroWorkUnits,
    DebtCapExceeded,
    InvalidConfig,
    VerificationFailed,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TitForTatConfig {
    pub max_credit_window: u64,
    pub max_debt_cap: u64,
    pub decay_bps: u32,
    pub min_reciprocity_bps: u32,
    pub throttle_floor_bps: u32,
}

impl TitForTatConfig {
    pub const fn validate(&self) -> Result<(), TitForTatError> {
        if self.decay_bps > BPS_SCALE
            || self.min_reciprocity_bps > BPS_SCALE
            || self.throttle_floor_bps > BPS_SCALE
            || self.max_credit_window == 0
        {
            return Err(TitForTatError::InvalidConfig);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PeerComputeAccount {
    pub peer_id: u64,
    pub active: bool,
    pub contributed_work: u64,
    pub consumed_work: u64,
    pub credit_balance: u64,
    pub debt_balance: u64,
    pub decayed_total: u64,
    pub throttled_requests: u64,
}

impl PeerComputeAccount {
    pub const fn empty() -> Self {
        Self {
            peer_id: 0,
            active: false,
            contributed_work: 0,
            consumed_work: 0,
            credit_balance: 0,
            debt_balance: 0,
            decayed_total: 0,
            throttled_requests: 0,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TitForTatLedger {
    pub config: TitForTatConfig,
    pub accounts: [PeerComputeAccount; TFT_MAX_PEERS],
    pub peer_count: usize,
    pub total_verified_work_units: u64,
    pub total_credits_issued: u64,
    pub total_credits_redeemed: u64,
    pub total_credits_decayed: u64,
    pub total_debt_repaid_from_work: u64,
    pub total_credits_capped: u64,
}

impl TitForTatLedger {
    pub const fn new(config: TitForTatConfig) -> Result<Self, TitForTatError> {
        match config.validate() {
            Ok(()) => {}
            Err(e) => return Err(e),
        }
        Ok(Self {
            config,
            accounts: [PeerComputeAccount::empty(); TFT_MAX_PEERS],
            peer_count: 0,
            total_verified_work_units: 0,
            total_credits_issued: 0,
            total_credits_redeemed: 0,
            total_credits_decayed: 0,
            total_debt_repaid_from_work: 0,
            total_credits_capped: 0,
        })
    }

    fn find_peer_index(&self, peer_id: u64) -> Option<usize> {
        let mut i = 0usize;
        while i < self.peer_count {
            if self.accounts[i].active && self.accounts[i].peer_id == peer_id {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    pub fn register_peer(&mut self, peer_id: u64) -> Result<(), TitForTatError> {
        if self.find_peer_index(peer_id).is_some() {
            return Err(TitForTatError::DuplicatePeer);
        }
        if self.peer_count >= TFT_MAX_PEERS {
            return Err(TitForTatError::CapacityExceeded);
        }
        let mut acct = PeerComputeAccount::empty();
        acct.peer_id = peer_id;
        acct.active = true;
        self.accounts[self.peer_count] = acct;
        self.peer_count += 1;
        Ok(())
    }

    pub fn record_verified_contribution(
        &mut self,
        peer_id: u64,
        verified_work_units: u64,
    ) -> Result<u64, TitForTatError> {
        if verified_work_units == 0 {
            return Err(TitForTatError::ZeroWorkUnits);
        }
        let idx = match self.find_peer_index(peer_id) {
            Some(i) => i,
            None => return Err(TitForTatError::UnknownPeer),
        };
        let acct = self.accounts[idx];
        let total_work_headroom = u64::MAX - self.total_verified_work_units;
        let total_issued_headroom = u64::MAX - self.total_credits_issued;
        let peer_contrib_headroom = u64::MAX - acct.contributed_work;
        let mut w = verified_work_units;
        if total_work_headroom < w {
            w = total_work_headroom;
        }
        if total_issued_headroom < w {
            w = total_issued_headroom;
        }
        if peer_contrib_headroom < w {
            w = peer_contrib_headroom;
        }
        if w == 0 {
            return Ok(0);
        }
        let debt_repaid = if acct.debt_balance < w {
            acct.debt_balance
        } else {
            w
        };
        let after_debt = w - debt_repaid;
        let credit_headroom = self.config.max_credit_window.saturating_sub(acct.credit_balance);
        let added_credit = if credit_headroom < after_debt {
            credit_headroom
        } else {
            after_debt
        };
        let capped = after_debt - added_credit;
        let issued = debt_repaid + added_credit + capped;
        let next_verified = match self.total_verified_work_units.checked_add(w) {
            Some(v) => v,
            None => return Err(TitForTatError::VerificationFailed),
        };
        let next_issued = match self.total_credits_issued.checked_add(issued) {
            Some(v) => v,
            None => return Err(TitForTatError::VerificationFailed),
        };
        let next_repaid = match self.total_debt_repaid_from_work.checked_add(debt_repaid) {
            Some(v) => v,
            None => return Err(TitForTatError::VerificationFailed),
        };
        let next_capped = match self.total_credits_capped.checked_add(capped) {
            Some(v) => v,
            None => return Err(TitForTatError::VerificationFailed),
        };
        let next_contrib = match acct.contributed_work.checked_add(w) {
            Some(v) => v,
            None => return Err(TitForTatError::VerificationFailed),
        };
        let next_credit = match acct.credit_balance.checked_add(added_credit) {
            Some(v) => v,
            None => return Err(TitForTatError::VerificationFailed),
        };
        self.accounts[idx].contributed_work = next_contrib;
        self.accounts[idx].debt_balance = acct.debt_balance - debt_repaid;
        self.accounts[idx].credit_balance = next_credit;
        self.total_verified_work_units = next_verified;
        self.total_credits_issued = next_issued;
        self.total_debt_repaid_from_work = next_repaid;
        self.total_credits_capped = next_capped;
        Ok(added_credit)
    }

    pub fn request_compute_consumption(
        &mut self,
        peer_id: u64,
        work_units: u64,
    ) -> Result<u64, TitForTatError> {
        if work_units == 0 {
            return Err(TitForTatError::ZeroWorkUnits);
        }
        let idx = match self.find_peer_index(peer_id) {
            Some(i) => i,
            None => return Err(TitForTatError::UnknownPeer),
        };
        let acct = self.accounts[idx];
        let from_credit = if acct.credit_balance < work_units {
            acct.credit_balance
        } else {
            work_units
        };
        let need_debt = work_units - from_credit;
        let next_debt = match acct.debt_balance.checked_add(need_debt) {
            Some(v) if v <= self.config.max_debt_cap => v,
            _ => {
                self.accounts[idx].throttled_requests =
                    acct.throttled_requests.saturating_add(1);
                return Err(TitForTatError::DebtCapExceeded);
            }
        };
        let next_redeemed = match self.total_credits_redeemed.checked_add(from_credit) {
            Some(v) => v,
            None => return Err(TitForTatError::VerificationFailed),
        };
        self.accounts[idx].credit_balance = acct.credit_balance - from_credit;
        self.accounts[idx].debt_balance = next_debt;
        self.accounts[idx].consumed_work = acct.consumed_work.saturating_add(work_units);
        self.total_credits_redeemed = next_redeemed;
        Ok(from_credit)
    }

    pub fn apply_epoch_decay(&mut self) -> Result<u64, TitForTatError> {
        let mut epoch_decayed = 0u64;
        let mut i = 0usize;
        while i < self.peer_count {
            if self.accounts[i].active {
                let bal = self.accounts[i].credit_balance;
                let decay =
                    ((bal as u128) * (self.config.decay_bps as u128) / (BPS_SCALE as u128)) as u64;
                epoch_decayed = match epoch_decayed.checked_add(decay) {
                    Some(v) => v,
                    None => return Err(TitForTatError::VerificationFailed),
                };
            }
            i += 1;
        }
        let next_total_decayed = match self.total_credits_decayed.checked_add(epoch_decayed) {
            Some(v) => v,
            None => return Err(TitForTatError::VerificationFailed),
        };
        let mut j = 0usize;
        while j < self.peer_count {
            if self.accounts[j].active {
                let bal = self.accounts[j].credit_balance;
                let decay =
                    ((bal as u128) * (self.config.decay_bps as u128) / (BPS_SCALE as u128)) as u64;
                self.accounts[j].credit_balance = bal - decay;
                self.accounts[j].decayed_total =
                    self.accounts[j].decayed_total.saturating_add(decay);
            }
            j += 1;
        }
        self.total_credits_decayed = next_total_decayed;
        Ok(epoch_decayed)
    }

    pub fn reciprocity_q16(&self, peer_id: u64) -> Result<u64, TitForTatError> {
        let idx = match self.find_peer_index(peer_id) {
            Some(i) => i,
            None => return Err(TitForTatError::UnknownPeer),
        };
        let acct = self.accounts[idx];
        if acct.consumed_work == 0 {
            return Ok(Q16_ONE);
        }
        let ratio = ((acct.contributed_work as u128) * (Q16_ONE as u128))
            / (acct.consumed_work as u128);
        let max_u64 = u64::MAX as u128;
        if ratio > max_u64 {
            Ok(u64::MAX)
        } else {
            Ok(ratio as u64)
        }
    }

    pub fn throttle_bps(&self, peer_id: u64) -> Result<u32, TitForTatError> {
        let recip_q16 = self.reciprocity_q16(peer_id)?;
        let raw_bps = ((recip_q16 as u128) * (BPS_SCALE as u128)) / (Q16_ONE as u128);
        let scale = BPS_SCALE as u128;
        let recip_bps = if raw_bps > scale {
            BPS_SCALE
        } else {
            raw_bps as u32
        };
        if recip_bps >= self.config.min_reciprocity_bps {
            return Ok(BPS_SCALE);
        }
        let span = (BPS_SCALE - self.config.throttle_floor_bps) as u128;
        let scaled = (span * (recip_bps as u128)) / (self.config.min_reciprocity_bps as u128);
        Ok(self.config.throttle_floor_bps + (scaled as u32))
    }

    pub fn account(&self, peer_id: u64) -> Result<PeerComputeAccount, TitForTatError> {
        let idx = match self.find_peer_index(peer_id) {
            Some(i) => i,
            None => return Err(TitForTatError::UnknownPeer),
        };
        Ok(self.accounts[idx])
    }

    pub fn check_conservation_invariant(&self) -> bool {
        if self.peer_count > TFT_MAX_PEERS {
            return false;
        }
        if self.total_verified_work_units != self.total_credits_issued {
            return false;
        }
        let mut active_credits = 0u128;
        let mut i = 0usize;
        while i < self.peer_count {
            if self.accounts[i].active {
                active_credits += self.accounts[i].credit_balance as u128;
            }
            i += 1;
        }
        let accounted = active_credits
            + (self.total_credits_redeemed as u128)
            + (self.total_credits_decayed as u128)
            + (self.total_debt_repaid_from_work as u128)
            + (self.total_credits_capped as u128);
        accounted == (self.total_credits_issued as u128)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ensure(cond: bool) -> Result<(), TitForTatError> {
        if cond {
            Ok(())
        } else {
            Err(TitForTatError::VerificationFailed)
        }
    }

    fn default_config() -> TitForTatConfig {
        TitForTatConfig {
            max_credit_window: 1_000,
            max_debt_cap: 200,
            decay_bps: 1_000,
            min_reciprocity_bps: 8_000,
            throttle_floor_bps: 1_000,
        }
    }

    #[test]
    fn test_conservation_invariant_across_lifecycle() -> Result<(), TitForTatError> {
        let mut ledger = TitForTatLedger::new(default_config())?;
        ledger.register_peer(1)?;
        ledger.register_peer(2)?;
        ensure(ledger.check_conservation_invariant())?;

        let redeemed_debt = ledger.request_compute_consumption(1, 150)?;
        ensure(redeemed_debt == 0)?;
        ensure(ledger.account(1)?.debt_balance == 150)?;
        ensure(ledger.check_conservation_invariant())?;

        let added = ledger.record_verified_contribution(1, 1_400)?;
        ensure(added == 1_000)?;
        let p1 = ledger.account(1)?;
        ensure(p1.debt_balance == 0)?;
        ensure(p1.credit_balance == 1_000)?;
        ensure(ledger.total_debt_repaid_from_work == 150)?;
        ensure(ledger.total_credits_capped == 250)?;
        ensure(ledger.check_conservation_invariant())?;

        let redeemed = ledger.request_compute_consumption(1, 400)?;
        ensure(redeemed == 400)?;
        ensure(ledger.account(1)?.credit_balance == 600)?;
        ensure(ledger.check_conservation_invariant())?;

        let decayed = ledger.apply_epoch_decay()?;
        ensure(decayed == 60)?;
        ensure(ledger.account(1)?.credit_balance == 540)?;
        ensure(ledger.account(1)?.decayed_total == 60)?;
        ensure(ledger.check_conservation_invariant())?;

        let added_p2 = ledger.record_verified_contribution(2, 500)?;
        ensure(added_p2 == 500)?;
        let redeemed_p2 = ledger.request_compute_consumption(2, 650)?;
        ensure(redeemed_p2 == 500)?;
        ensure(ledger.account(2)?.debt_balance == 150)?;
        ensure(ledger.check_conservation_invariant())
    }

    #[test]
    fn test_free_rider_throttling_and_sybil_debt_cap() -> Result<(), TitForTatError> {
        let mut ledger = TitForTatLedger::new(default_config())?;
        ledger.register_peer(10)?;
        ledger.register_peer(20)?;

        ensure(ledger.reciprocity_q16(10)? == Q16_ONE)?;
        ensure(ledger.throttle_bps(10)? == BPS_SCALE)?;

        let _ = ledger.request_compute_consumption(10, 200)?;
        ensure(ledger.reciprocity_q16(10)? == 0)?;
        ensure(ledger.throttle_bps(10)? == 1_000)?;

        ensure(ledger.request_compute_consumption(10, 1) == Err(TitForTatError::DebtCapExceeded))?;
        ensure(ledger.account(10)?.throttled_requests == 1)?;
        ensure(ledger.account(10)?.debt_balance == 200)?;
        ensure(ledger.check_conservation_invariant())?;

        let _ = ledger.record_verified_contribution(20, 400)?;
        let _ = ledger.request_compute_consumption(20, 400)?;
        ensure(ledger.reciprocity_q16(20)? == Q16_ONE)?;
        ensure(ledger.throttle_bps(20)? == BPS_SCALE)?;

        let _ = ledger.record_verified_contribution(10, 100)?;
        ensure(ledger.reciprocity_q16(10)? == Q16_ONE / 2)?;
        let mid_bps = ledger.throttle_bps(10)?;
        ensure(mid_bps == 6_625)?;
        ensure(ledger.check_conservation_invariant())
    }

    #[test]
    fn test_epoch_decay_rounds_with_zero_loss() -> Result<(), TitForTatError> {
        let cfg = TitForTatConfig {
            max_credit_window: 10_000,
            max_debt_cap: 100,
            decay_bps: 333,
            min_reciprocity_bps: 5_000,
            throttle_floor_bps: 500,
        };
        let mut ledger = TitForTatLedger::new(cfg)?;
        ledger.register_peer(1)?;
        ledger.register_peer(2)?;
        let _ = ledger.record_verified_contribution(1, 999)?;
        let _ = ledger.record_verified_contribution(2, 1)?;

        let mut step = 0usize;
        while step < 25 {
            let _ = ledger.apply_epoch_decay()?;
            ensure(ledger.check_conservation_invariant())?;
            step += 1;
        }
        ensure(ledger.account(2)?.credit_balance == 1)?;
        ensure(ledger.total_credits_decayed + ledger.account(1)?.credit_balance + 1 == 1_000)
    }

    #[test]
    fn test_u64_max_saturation_safety() -> Result<(), TitForTatError> {
        let cfg = TitForTatConfig {
            max_credit_window: 1_000,
            max_debt_cap: 500,
            decay_bps: 5_000,
            min_reciprocity_bps: 5_000,
            throttle_floor_bps: 1_000,
        };
        let mut ledger = TitForTatLedger::new(cfg)?;
        ledger.register_peer(7)?;
        ledger.register_peer(8)?;

        let added = ledger.record_verified_contribution(7, u64::MAX)?;
        ensure(added == 1_000)?;
        ensure(ledger.total_verified_work_units == u64::MAX)?;
        ensure(ledger.total_credits_issued == u64::MAX)?;
        ensure(ledger.total_credits_capped == u64::MAX - 1_000)?;
        ensure(ledger.check_conservation_invariant())?;

        let added_after_max = ledger.record_verified_contribution(8, 500)?;
        ensure(added_after_max == 0)?;
        ensure(ledger.total_verified_work_units == u64::MAX)?;
        ensure(ledger.check_conservation_invariant())?;

        let _ = ledger.request_compute_consumption(7, 1_500)?;
        ensure(ledger.account(7)?.credit_balance == 0)?;
        ensure(ledger.account(7)?.debt_balance == 500)?;
        ensure(ledger.reciprocity_q16(7)? == u64::MAX)?;
        ensure(ledger.throttle_bps(7)? == BPS_SCALE)?;
        ensure(ledger.check_conservation_invariant())
    }

    #[test]
    fn test_validation_and_capacity_errors() -> Result<(), TitForTatError> {
        let bad_decay = TitForTatConfig {
            decay_bps: 10_001,
            ..default_config()
        };
        ensure(TitForTatLedger::new(bad_decay) == Err(TitForTatError::InvalidConfig))?;
        let zero_window = TitForTatConfig {
            max_credit_window: 0,
            ..default_config()
        };
        ensure(TitForTatLedger::new(zero_window) == Err(TitForTatError::InvalidConfig))?;

        let mut ledger = TitForTatLedger::new(default_config())?;
        let mut i = 0u64;
        while i < TFT_MAX_PEERS as u64 {
            ledger.register_peer(i)?;
            i += 1;
        }
        ensure(ledger.register_peer(0) == Err(TitForTatError::DuplicatePeer))?;
        ensure(ledger.register_peer(999) == Err(TitForTatError::CapacityExceeded))?;
        ensure(
            ledger.record_verified_contribution(0, 0) == Err(TitForTatError::ZeroWorkUnits),
        )?;
        ensure(
            ledger.request_compute_consumption(0, 0) == Err(TitForTatError::ZeroWorkUnits),
        )?;
        ensure(
            ledger.record_verified_contribution(999, 10) == Err(TitForTatError::UnknownPeer),
        )?;
        ensure(ledger.request_compute_consumption(999, 10) == Err(TitForTatError::UnknownPeer))?;
        ensure(ledger.account(999) == Err(TitForTatError::UnknownPeer))?;
        ensure(ledger.reciprocity_q16(999) == Err(TitForTatError::UnknownPeer))?;
        ensure(ledger.throttle_bps(999) == Err(TitForTatError::UnknownPeer))
    }

    #[test]
    fn prop_tft_1000_adversarial_epochs_conservation_and_sybil_debt_cap() -> Result<(), TitForTatError> {
        let cfg = TitForTatConfig {
            max_credit_window: 5_000,
            max_debt_cap: 300,
            decay_bps: 750,
            min_reciprocity_bps: 7_500,
            throttle_floor_bps: 1_000,
        };
        let mut ledger = TitForTatLedger::new(cfg)?;
        for peer in 0..TFT_MAX_PEERS as u64 {
            ledger.register_peer(peer)?;
        }
        let mut rng = 0x7F70_1000_ABCD_EF01u64;
        let mut sybil_throttles = 0u64;
        for _epoch in 0..1_000usize {
            rng = rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = rng;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            let r = z ^ (z >> 31);

            let honest = r % 32;
            let sybil = 32 + ((r >> 8) % 32);
            let work = ((r >> 16) % 2_000) + 1;
            let consume = ((r >> 28) % 1_500) + 1;

            let _ = ledger.record_verified_contribution(honest, work)?;
            let _ = ledger.request_compute_consumption(honest, consume);
            if ledger.request_compute_consumption(sybil, cfg.max_debt_cap + 1)
                == Err(TitForTatError::DebtCapExceeded)
            {
                sybil_throttles += 1;
            }
            let _ = ledger.apply_epoch_decay()?;

            ensure(ledger.check_conservation_invariant())?;
            for p in [honest, sybil] {
                let acct = ledger.account(p)?;
                ensure(acct.credit_balance <= cfg.max_credit_window)?;
                ensure(acct.debt_balance <= cfg.max_debt_cap)?;
                let th = ledger.throttle_bps(p)?;
                ensure((cfg.throttle_floor_bps..=BPS_SCALE).contains(&th))?;
            }
        }
        ensure(sybil_throttles == 1_000)
    }

    #[test]
    fn prop_tft_decay_and_reciprocity_monotonicity() -> Result<(), TitForTatError> {
        let cfg_zero = TitForTatConfig {
            decay_bps: 0,
            ..default_config()
        };
        let mut l0 = TitForTatLedger::new(cfg_zero)?;
        l0.register_peer(1)?;
        let _ = l0.record_verified_contribution(1, 500)?;
        ensure(l0.apply_epoch_decay()? == 0)?;
        ensure(l0.account(1)?.credit_balance == 500)?;

        let cfg_full = TitForTatConfig {
            decay_bps: BPS_SCALE,
            ..default_config()
        };
        let mut lf = TitForTatLedger::new(cfg_full)?;
        lf.register_peer(1)?;
        let _ = lf.record_verified_contribution(1, 777)?;
        ensure(lf.apply_epoch_decay()? == 777)?;
        ensure(lf.account(1)?.credit_balance == 0)?;
        ensure(lf.check_conservation_invariant())?;

        let mut lm = TitForTatLedger::new(default_config())?;
        lm.register_peer(1)?;
        let _ = lm.request_compute_consumption(1, 200)?;
        let mut prev_bps = lm.throttle_bps(1)?;
        for _ in 0..8 {
            let _ = lm.record_verified_contribution(1, 25)?;
            let cur_bps = lm.throttle_bps(1)?;
            ensure(cur_bps >= prev_bps)?;
            prev_bps = cur_bps;
        }
        ensure(prev_bps == BPS_SCALE)
    }

    #[test]
    fn prop_tft_min_reciprocity_zero_no_div_by_zero() -> Result<(), TitForTatError> {
        let cfg = TitForTatConfig {
            max_credit_window: 100,
            max_debt_cap: 100,
            decay_bps: 0,
            min_reciprocity_bps: 0,
            throttle_floor_bps: 0,
        };
        let mut ledger = TitForTatLedger::new(cfg)?;
        ledger.register_peer(42)?;
        let _ = ledger.request_compute_consumption(42, 50)?;
        ensure(ledger.throttle_bps(42)? == BPS_SCALE)
    }
}
