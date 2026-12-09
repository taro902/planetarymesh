use crate::reed_solomon_4_2_parity::{RS_DATA_SHARDS, RS_TOTAL_SHARDS};

pub const ITP_SAFARI_TTL_SECS: u64 = 7 * 24 * 3_600;
pub const ITP_PROACTIVE_AUDIT_SECS: u64 = 5 * 24 * 3_600;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItpHealthState {
    Healthy = 0,
    AuditDue = 1,
    HealingFromRsPeers = 2,
    DegradedFullResyncRequired = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItpHealPlan {
    pub stripe_id: u64,
    pub missing_local_shards: u8,
    pub fetch_peer_mask: u8,
    pub recoverable_via_rs42: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItpHealStatus {
    pub state: ItpHealthState,
    pub seconds_until_itp_expiry: u64,
    pub stripes_healed: u64,
    pub stripes_unrecoverable: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafariItpHealClient {
    last_interaction_epoch_secs: u64,
    state: ItpHealthState,
    stripes_healed: u64,
    stripes_unrecoverable: u64,
}

impl SafariItpHealClient {
    #[must_use]
    pub const fn new(initial_epoch_secs: u64) -> Self {
        Self {
            last_interaction_epoch_secs: initial_epoch_secs,
            state: ItpHealthState::Healthy,
            stripes_healed: 0,
            stripes_unrecoverable: 0,
        }
    }

    pub const fn record_user_interaction(&mut self, now_secs: u64) {
        if now_secs >= self.last_interaction_epoch_secs {
            self.last_interaction_epoch_secs = now_secs;
        }
    }

    #[must_use]
    pub const fn evaluate_ttl(&mut self, now_secs: u64) -> ItpHealStatus {
        let elapsed = now_secs.saturating_sub(self.last_interaction_epoch_secs);
        let remaining = ITP_SAFARI_TTL_SECS.saturating_sub(elapsed);
        if elapsed >= ITP_SAFARI_TTL_SECS {
            self.state = ItpHealthState::DegradedFullResyncRequired;
        } else if elapsed >= ITP_PROACTIVE_AUDIT_SECS && matches!(self.state, ItpHealthState::Healthy) {
            self.state = ItpHealthState::AuditDue;
        }
        ItpHealStatus {
            state: self.state,
            seconds_until_itp_expiry: remaining,
            stripes_healed: self.stripes_healed,
            stripes_unrecoverable: self.stripes_unrecoverable,
        }
    }

    #[must_use]
    pub fn plan_stripe_heal(
        &mut self,
        stripe_id: u64,
        local_valid_mask: u8,
        remote_peer_available_mask: u8,
    ) -> ItpHealPlan {
        let valid_local = (local_valid_mask & 0x3F).count_ones() as usize;
        let combined_mask = (local_valid_mask | remote_peer_available_mask) & 0x3F;
        let combined_count = combined_mask.count_ones() as usize;

        if valid_local >= RS_DATA_SHARDS {
            self.state = ItpHealthState::Healthy;
            return ItpHealPlan {
                stripe_id,
                missing_local_shards: (RS_TOTAL_SHARDS as u8).saturating_sub(valid_local as u8),
                fetch_peer_mask: 0,
                recoverable_via_rs42: true,
            };
        }

        if combined_count < RS_DATA_SHARDS {
            self.state = ItpHealthState::DegradedFullResyncRequired;
            self.stripes_unrecoverable += 1;
            return ItpHealPlan {
                stripe_id,
                missing_local_shards: (RS_DATA_SHARDS - valid_local) as u8,
                fetch_peer_mask: 0,
                recoverable_via_rs42: false,
            };
        }

        let needed = RS_DATA_SHARDS - valid_local;
        let candidates = remote_peer_available_mask & !local_valid_mask & 0x3F;
        let mut fetch_mask = 0u8;
        let mut picked = 0usize;
        let mut bit = 0usize;
        while bit < RS_TOTAL_SHARDS && picked < needed {
            let m = 1u8 << bit;
            if (candidates & m) != 0 {
                fetch_mask |= m;
                picked += 1;
            }
            bit += 1;
        }

        self.state = ItpHealthState::HealingFromRsPeers;
        ItpHealPlan {
            stripe_id,
            missing_local_shards: needed as u8,
            fetch_peer_mask: fetch_mask,
            recoverable_via_rs42: true,
        }
    }

    pub const fn confirm_stripe_healed(&mut self, now_secs: u64) {
        self.stripes_healed += 1;
        self.state = ItpHealthState::Healthy;
        self.record_user_interaction(now_secs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safari_itp_7day_purge_triggers_rs42_peer_healing() {
        let mut client = SafariItpHealClient::new(1_000);
        let st_warn = client.evaluate_ttl(1_000 + ITP_PROACTIVE_AUDIT_SECS);
        assert_eq!(st_warn.state, ItpHealthState::AuditDue);

        let plan = client.plan_stripe_heal(42, 0b00_0011, 0b11_1100);
        assert!(plan.recoverable_via_rs42);
        assert_eq!(plan.missing_local_shards, 2);
        assert_eq!(plan.fetch_peer_mask.count_ones(), 2);

        client.confirm_stripe_healed(1_000 + ITP_PROACTIVE_AUDIT_SECS + 10);
        let st_ok = client.evaluate_ttl(1_000 + ITP_PROACTIVE_AUDIT_SECS + 20);
        assert_eq!(st_ok.state, ItpHealthState::Healthy);
        assert_eq!(st_ok.stripes_healed, 1);

        let unrec = client.plan_stripe_heal(43, 0b00_0001, 0b00_0110);
        assert!(!unrec.recoverable_via_rs42);
    }
}