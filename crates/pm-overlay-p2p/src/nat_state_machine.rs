use crate::nat_classifier_dual_stun::{NatBehaviorClass, TraversalStrategy, recommended_strategy};

pub const MAX_STUN_RETRIES: u8 = 3;
pub const MAX_PUNCH_RETRIES: u8 = 4;
pub const MAX_RELAY_RETRIES: u8 = 2;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NatFsmState {
    Idle = 0,
    DualStunProbing = 1,
    LanHairpinCheck = 2,
    DirectIcePunching = 3,
    SymmetricBirthdayPunching = 4,
    MeshTurnRelaying = 5,
    WebTransportFallback = 6,
    ConnectedDirect = 7,
    ConnectedRelayed = 8,
    FailedUnreachable = 9,
}

impl NatFsmState {
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::ConnectedDirect | Self::ConnectedRelayed | Self::FailedUnreachable
        )
    }

    #[must_use]
    pub const fn phase_rank(self) -> u32 {
        match self {
            Self::Idle => 7,
            Self::DualStunProbing => 6,
            Self::LanHairpinCheck => 5,
            Self::DirectIcePunching => 4,
            Self::SymmetricBirthdayPunching => 3,
            Self::MeshTurnRelaying => 2,
            Self::WebTransportFallback => 1,
            Self::ConnectedDirect | Self::ConnectedRelayed | Self::FailedUnreachable => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NatFsmConfig {
    pub stun_retries: u8,
    pub punch_retries: u8,
    pub relay_retries: u8,
    pub allow_webtransport_fallback: bool,
}

impl NatFsmConfig {
    pub const DEFAULT: Self = Self {
        stun_retries: MAX_STUN_RETRIES,
        punch_retries: MAX_PUNCH_RETRIES,
        relay_retries: MAX_RELAY_RETRIES,
        allow_webtransport_fallback: true,
    };
}

impl Default for NatFsmConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NatFsmEvent {
    StartTraversal,
    StunClassified {
        local: NatBehaviorClass,
        remote: NatBehaviorClass,
        same_lan_candidate: bool,
    },
    StunTimeout,
    LanHairpinSucceeded,
    LanHairpinFailed,
    IceDirectSucceeded,
    IcePunchTimeout,
    BirthdayPunchSucceeded,
    BirthdayPunchTimeout,
    RelayConnected,
    RelayTimeout,
    WebTransportConnected,
    WebTransportFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NatStateMachine {
    state: NatFsmState,
    retries_left: u8,
    strategy: TraversalStrategy,
    cfg: NatFsmConfig,
    transitions: u32,
}

impl NatStateMachine {
    #[must_use]
    pub const fn new(cfg: NatFsmConfig) -> Self {
        Self {
            state: NatFsmState::Idle,
            retries_left: 0,
            strategy: TraversalStrategy::StandardIceHolePunch,
            cfg,
            transitions: 0,
        }
    }

    #[must_use]
    pub const fn state(&self) -> NatFsmState {
        self.state
    }

    #[must_use]
    pub const fn retries_left(&self) -> u8 {
        self.retries_left
    }

    #[must_use]
    pub const fn transitions(&self) -> u32 {
        self.transitions
    }

    #[must_use]
    pub const fn progress_rank(&self) -> u32 {
        self.state.phase_rank() * 256 + (self.retries_left as u32)
    }

    pub fn step(&mut self, event: NatFsmEvent) -> NatFsmState {
        if self.state.is_terminal() {
            return self.state;
        }
        self.transitions = self.transitions.saturating_add(1);

        match (self.state, event) {
            (NatFsmState::Idle, NatFsmEvent::StartTraversal) => {
                self.state = NatFsmState::DualStunProbing;
                self.retries_left = self.cfg.stun_retries;
            }
            (
                NatFsmState::DualStunProbing,
                NatFsmEvent::StunClassified {
                    local,
                    remote,
                    same_lan_candidate,
                },
            ) => {
                self.strategy = recommended_strategy(local, remote);
                if same_lan_candidate {
                    self.state = NatFsmState::LanHairpinCheck;
                    self.retries_left = 1;
                } else {
                    self.enter_strategy_phase(self.strategy);
                }
            }
            (NatFsmState::DualStunProbing, NatFsmEvent::StunTimeout) => {
                if self.retries_left > 0 {
                    self.retries_left -= 1;
                } else {
                    self.escalate_to_webtransport_or_fail();
                }
            }
            (NatFsmState::LanHairpinCheck, NatFsmEvent::LanHairpinSucceeded) => {
                self.state = NatFsmState::ConnectedDirect;
                self.retries_left = 0;
            }
            (NatFsmState::LanHairpinCheck, NatFsmEvent::LanHairpinFailed) => {
                self.enter_strategy_phase(self.strategy);
            }
            (NatFsmState::DirectIcePunching, NatFsmEvent::IceDirectSucceeded) => {
                self.state = NatFsmState::ConnectedDirect;
                self.retries_left = 0;
            }
            (NatFsmState::DirectIcePunching, NatFsmEvent::IcePunchTimeout) => {
                if self.retries_left > 0 {
                    self.retries_left -= 1;
                } else {
                    self.state = NatFsmState::SymmetricBirthdayPunching;
                    self.retries_left = self.cfg.punch_retries;
                }
            }
            (NatFsmState::SymmetricBirthdayPunching, NatFsmEvent::BirthdayPunchSucceeded) => {
                self.state = NatFsmState::ConnectedDirect;
                self.retries_left = 0;
            }
            (NatFsmState::SymmetricBirthdayPunching, NatFsmEvent::BirthdayPunchTimeout) => {
                if self.retries_left > 0 {
                    self.retries_left -= 1;
                } else {
                    self.state = NatFsmState::MeshTurnRelaying;
                    self.retries_left = self.cfg.relay_retries;
                }
            }
            (NatFsmState::MeshTurnRelaying, NatFsmEvent::RelayConnected) => {
                self.state = NatFsmState::ConnectedRelayed;
                self.retries_left = 0;
            }
            (NatFsmState::MeshTurnRelaying, NatFsmEvent::RelayTimeout) => {
                if self.retries_left > 0 {
                    self.retries_left -= 1;
                } else {
                    self.escalate_to_webtransport_or_fail();
                }
            }
            (NatFsmState::WebTransportFallback, NatFsmEvent::WebTransportConnected) => {
                self.state = NatFsmState::ConnectedRelayed;
                self.retries_left = 0;
            }
            (NatFsmState::WebTransportFallback, NatFsmEvent::WebTransportFailed) => {
                self.state = NatFsmState::FailedUnreachable;
                self.retries_left = 0;
            }
            _ => {
                if self.retries_left > 0 {
                    self.retries_left -= 1;
                } else {
                    self.advance_on_unexpected();
                }
            }
        }
        self.state
    }

    fn enter_strategy_phase(&mut self, strategy: TraversalStrategy) {
        match strategy {
            TraversalStrategy::DirectConnect | TraversalStrategy::StandardIceHolePunch => {
                self.state = NatFsmState::DirectIcePunching;
                self.retries_left = self.cfg.punch_retries;
            }
            TraversalStrategy::BirthdayPortPrediction => {
                self.state = NatFsmState::SymmetricBirthdayPunching;
                self.retries_left = self.cfg.punch_retries;
            }
            TraversalStrategy::MeshTurnRelay => {
                self.state = NatFsmState::MeshTurnRelaying;
                self.retries_left = self.cfg.relay_retries;
            }
            TraversalStrategy::WebTransportHttpFallback => {
                self.escalate_to_webtransport_or_fail();
            }
        }
    }

    fn escalate_to_webtransport_or_fail(&mut self) {
        if self.cfg.allow_webtransport_fallback {
            self.state = NatFsmState::WebTransportFallback;
            self.retries_left = 0;
        } else {
            self.state = NatFsmState::FailedUnreachable;
            self.retries_left = 0;
        }
    }

    fn advance_on_unexpected(&mut self) {
        match self.state {
            NatFsmState::Idle => {
                self.state = NatFsmState::DualStunProbing;
                self.retries_left = self.cfg.stun_retries;
            }
            NatFsmState::DualStunProbing => {
                self.state = NatFsmState::LanHairpinCheck;
                self.retries_left = 0;
            }
            NatFsmState::LanHairpinCheck => {
                self.state = NatFsmState::DirectIcePunching;
                self.retries_left = self.cfg.punch_retries;
            }
            NatFsmState::DirectIcePunching => {
                self.state = NatFsmState::SymmetricBirthdayPunching;
                self.retries_left = self.cfg.punch_retries;
            }
            NatFsmState::SymmetricBirthdayPunching => {
                self.state = NatFsmState::MeshTurnRelaying;
                self.retries_left = self.cfg.relay_retries;
            }
            NatFsmState::MeshTurnRelaying => self.escalate_to_webtransport_or_fail(),
            NatFsmState::WebTransportFallback => {
                self.state = NatFsmState::FailedUnreachable;
                self.retries_left = 0;
            }
            NatFsmState::ConnectedDirect
            | NatFsmState::ConnectedRelayed
            | NatFsmState::FailedUnreachable => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nat_fsm_strictly_descends_rank_and_terminates_without_deadlock() {
        let mut fsm = NatStateMachine::new(NatFsmConfig::DEFAULT);
        let mut prev_rank = fsm.progress_rank();
        let events = [
            NatFsmEvent::StartTraversal,
            NatFsmEvent::StunClassified {
                local: NatBehaviorClass::PortRestrictedCone,
                remote: NatBehaviorClass::PortRestrictedCone,
                same_lan_candidate: true,
            },
            NatFsmEvent::LanHairpinFailed,
            NatFsmEvent::IcePunchTimeout,
            NatFsmEvent::IcePunchTimeout,
            NatFsmEvent::IcePunchTimeout,
            NatFsmEvent::IcePunchTimeout,
            NatFsmEvent::IcePunchTimeout,
            NatFsmEvent::BirthdayPunchTimeout,
            NatFsmEvent::BirthdayPunchTimeout,
            NatFsmEvent::BirthdayPunchTimeout,
            NatFsmEvent::BirthdayPunchTimeout,
            NatFsmEvent::BirthdayPunchTimeout,
            NatFsmEvent::RelayConnected,
        ];
        for ev in events {
            let _ = fsm.step(ev);
            let cur_rank = fsm.progress_rank();
            assert!(cur_rank < prev_rank || fsm.state().is_terminal());
            prev_rank = cur_rank;
        }
        assert_eq!(fsm.state(), NatFsmState::ConnectedRelayed);
    }
}