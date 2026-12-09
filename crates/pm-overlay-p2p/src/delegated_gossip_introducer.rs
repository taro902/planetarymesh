use crate::skademlia_256bit_dht::NodeId256;

pub const MAX_INTRO_HOPS: u8 = 3;
pub const MAX_PENDING_INTRODUCTIONS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GossipIntroError {
    TtlExhausted,
    SelfIntroduction,
    DuplicateTicket,
    QueueFull,
    TicketExpired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntroductionTicket {
    pub ticket_id: u64,
    pub requester: NodeId256,
    pub target: NodeId256,
    pub hops_remaining: u8,
    pub expires_at_secs: u64,
    pub offer_digest: [u8; 32],
}

pub struct IntroducerState {
    local_id: NodeId256,
    pending: [IntroductionTicket; MAX_PENDING_INTRODUCTIONS],
    occupied: [bool; MAX_PENDING_INTRODUCTIONS],
    forwarded_count: u64,
}

impl IntroducerState {
    #[must_use]
    pub const fn new(local_id: NodeId256) -> Self {
        let empty = IntroductionTicket {
            ticket_id: 0,
            requester: NodeId256::ZERO,
            target: NodeId256::ZERO,
            hops_remaining: 0,
            expires_at_secs: 0,
            offer_digest: [0; 32],
        };
        Self {
            local_id,
            pending: [empty; MAX_PENDING_INTRODUCTIONS],
            occupied: [false; MAX_PENDING_INTRODUCTIONS],
            forwarded_count: 0,
        }
    }

    #[must_use]
    pub const fn forwarded_count(&self) -> u64 {
        self.forwarded_count
    }

    pub fn gc_expired(&mut self, now_secs: u64) -> usize {
        let mut removed = 0usize;
        let mut i = 0;
        while i < MAX_PENDING_INTRODUCTIONS {
            if self.occupied[i] && self.pending[i].expires_at_secs <= now_secs {
                self.occupied[i] = false;
                removed += 1;
            }
            i += 1;
        }
        removed
    }

    #[must_use]
    pub fn accept_and_decrement(
        &mut self,
        mut ticket: IntroductionTicket,
        now_secs: u64,
    ) -> Result<IntroductionTicket, GossipIntroError> {
        if ticket.requester == ticket.target || ticket.requester == self.local_id {
            return Err(GossipIntroError::SelfIntroduction);
        }
        if ticket.expires_at_secs <= now_secs {
            return Err(GossipIntroError::TicketExpired);
        }
        if ticket.hops_remaining == 0 || ticket.hops_remaining > MAX_INTRO_HOPS {
            return Err(GossipIntroError::TtlExhausted);
        }

        let _ = self.gc_expired(now_secs);

        let mut i = 0;
        while i < MAX_PENDING_INTRODUCTIONS {
            if self.occupied[i] && self.pending[i].ticket_id == ticket.ticket_id {
                return Err(GossipIntroError::DuplicateTicket);
            }
            i += 1;
        }

        ticket.hops_remaining -= 1;

        let mut slot = 0;
        while slot < MAX_PENDING_INTRODUCTIONS {
            if !self.occupied[slot] {
                self.pending[slot] = ticket;
                self.occupied[slot] = true;
                self.forwarded_count += 1;
                return Ok(ticket);
            }
            slot += 1;
        }
        Err(GossipIntroError::QueueFull)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delegated_introducer_decrements_hops_and_blocks_replay() {
        let mut intro = IntroducerState::new(NodeId256([9u8; 32]));
        let t = IntroductionTicket {
            ticket_id: 77,
            requester: NodeId256([1u8; 32]),
            target: NodeId256([2u8; 32]),
            hops_remaining: 3,
            expires_at_secs: 500,
            offer_digest: [0xAB; 32],
        };
        let Ok(fwd) = intro.accept_and_decrement(t, 100) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(fwd.hops_remaining, 2);
        assert_eq!(
            intro.accept_and_decrement(t, 100),
            Err(GossipIntroError::DuplicateTicket)
        );
    }
}