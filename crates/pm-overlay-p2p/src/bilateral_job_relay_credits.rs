use crate::skademlia_256bit_dht::NodeId256;

pub const LEDGER_MAX_PEERS: usize = 128;
pub const DEFAULT_MAX_DEBT_BYTES: i64 = 16 * 1024 * 1024;
pub const SOFT_THROTTLE_DEBT_BYTES: i64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BilateralCreditError {
    LedgerFull,
    PeerNotFound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreditDecision {
    AllowFullRate,
    AllowThrottled,
    DenyDebtCapExceeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeerCreditAccount {
    pub peer_id: NodeId256,
    pub balance_bytes: i64,
    pub relayed_for_peer_bytes: u64,
    pub consumed_from_peer_bytes: u64,
}

impl PeerCreditAccount {
    const EMPTY: Self = Self {
        peer_id: NodeId256::ZERO,
        balance_bytes: 0,
        relayed_for_peer_bytes: 0,
        consumed_from_peer_bytes: 0,
    };
}

pub struct BilateralCreditLedger {
    accounts: [PeerCreditAccount; LEDGER_MAX_PEERS],
    occupied: [bool; LEDGER_MAX_PEERS],
    max_debt_bytes: i64,
}

impl BilateralCreditLedger {
    #[must_use]
    pub const fn new(max_debt_bytes: i64) -> Self {
        let cap = if max_debt_bytes <= 0 {
            DEFAULT_MAX_DEBT_BYTES
        } else {
            max_debt_bytes
        };
        Self {
            accounts: [PeerCreditAccount::EMPTY; LEDGER_MAX_PEERS],
            occupied: [false; LEDGER_MAX_PEERS],
            max_debt_bytes: cap,
        }
    }

    fn find_or_insert(&mut self, peer_id: NodeId256) -> Result<usize, BilateralCreditError> {
        let mut free_slot: Option<usize> = None;
        let mut i = 0;
        while i < LEDGER_MAX_PEERS {
            if self.occupied[i] {
                if self.accounts[i].peer_id == peer_id {
                    return Ok(i);
                }
            } else if free_slot.is_none() {
                free_slot = Some(i);
            }
            i += 1;
        }
        let Some(slot) = free_slot else {
            return Err(BilateralCreditError::LedgerFull);
        };
        self.occupied[slot] = true;
        self.accounts[slot] = PeerCreditAccount {
            peer_id,
            balance_bytes: 0,
            relayed_for_peer_bytes: 0,
            consumed_from_peer_bytes: 0,
        };
        Ok(slot)
    }

    #[must_use]
    pub fn record_service_provided(
        &mut self,
        peer_id: NodeId256,
        bytes: u64,
    ) -> Result<i64, BilateralCreditError> {
        let idx = self.find_or_insert(peer_id)?;
        self.accounts[idx].relayed_for_peer_bytes =
            self.accounts[idx].relayed_for_peer_bytes.saturating_add(bytes);
        self.accounts[idx].balance_bytes = self.accounts[idx]
            .balance_bytes
            .saturating_add(bytes.min(i64::MAX as u64) as i64);
        Ok(self.accounts[idx].balance_bytes)
    }

    #[must_use]
    pub fn evaluate_and_charge_relay_request(
        &mut self,
        peer_id: NodeId256,
        requested_bytes: u64,
    ) -> Result<CreditDecision, BilateralCreditError> {
        let idx = self.find_or_insert(peer_id)?;
        let delta = requested_bytes.min(i64::MAX as u64) as i64;
        let projected = self.accounts[idx].balance_bytes.saturating_sub(delta);

        if projected < -self.max_debt_bytes {
            return Ok(CreditDecision::DenyDebtCapExceeded);
        }

        self.accounts[idx].consumed_from_peer_bytes =
            self.accounts[idx].consumed_from_peer_bytes.saturating_add(requested_bytes);
        self.accounts[idx].balance_bytes = projected;

        if projected < -SOFT_THROTTLE_DEBT_BYTES {
            Ok(CreditDecision::AllowThrottled)
        } else {
            Ok(CreditDecision::AllowFullRate)
        }
    }

    #[must_use]
    pub fn balance_of(&self, peer_id: NodeId256) -> Option<i64> {
        let mut i = 0;
        while i < LEDGER_MAX_PEERS {
            if self.occupied[i] && self.accounts[i].peer_id == peer_id {
                return Some(self.accounts[i].balance_bytes);
            }
            i += 1;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bilateral_credits_prevent_free_riding_beyond_debt_cap() {
        let mut ledger = BilateralCreditLedger::new(DEFAULT_MAX_DEBT_BYTES);
        let peer = NodeId256([5u8; 32]);

        assert_eq!(
            ledger.evaluate_and_charge_relay_request(peer, 6 * 1024 * 1024),
            Ok(CreditDecision::AllowFullRate)
        );
        assert_eq!(
            ledger.evaluate_and_charge_relay_request(peer, 6 * 1024 * 1024),
            Ok(CreditDecision::AllowThrottled)
        );
        assert_eq!(
            ledger.evaluate_and_charge_relay_request(peer, 8 * 1024 * 1024),
            Ok(CreditDecision::DenyDebtCapExceeded)
        );
        assert!(ledger.record_service_provided(peer, 16 * 1024 * 1024).is_ok());
        assert_eq!(
            ledger.evaluate_and_charge_relay_request(peer, 4 * 1024 * 1024),
            Ok(CreditDecision::AllowFullRate)
        );
    }
}