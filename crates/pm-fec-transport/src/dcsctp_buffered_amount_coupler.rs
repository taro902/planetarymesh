pub const DCSCTP_MAX_BUFFER_BYTES: usize = 65_536;
pub const DCSCTP_LOW_THRESHOLD_BYTES: usize = 16_384;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DcsctpBackpressureDecision {
    SendNow {
        effective_cap_bytes: usize,
        headroom_bytes: usize,
    },
    WaitForBufferedAmountLow {
        effective_cap_bytes: usize,
        low_threshold_bytes: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DcsctpBufferedAmountCoupler {
    effective_cap_bytes: usize,
    low_threshold_bytes: usize,
    paused_for_drain: bool,
    paused_events: u64,
}

impl DcsctpBufferedAmountCoupler {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            effective_cap_bytes: DCSCTP_MAX_BUFFER_BYTES,
            low_threshold_bytes: DCSCTP_LOW_THRESHOLD_BYTES,
            paused_for_drain: false,
            paused_events: 0,
        }
    }

    #[must_use]
    pub const fn effective_cap_bytes(&self) -> usize {
        self.effective_cap_bytes
    }

    #[must_use]
    pub const fn low_threshold_bytes(&self) -> usize {
        self.low_threshold_bytes
    }

    #[must_use]
    pub const fn is_paused(&self) -> bool {
        self.paused_for_drain
    }

    #[must_use]
    pub const fn paused_events(&self) -> u64 {
        self.paused_events
    }

    pub const fn update_bdp_bytes(&mut self, bdp_bytes: usize) {
        let half_bdp = bdp_bytes / 2;
        let capped = if half_bdp < DCSCTP_MAX_BUFFER_BYTES {
            half_bdp
        } else {
            DCSCTP_MAX_BUFFER_BYTES
        };
        self.effective_cap_bytes = if capped < DCSCTP_LOW_THRESHOLD_BYTES {
            DCSCTP_LOW_THRESHOLD_BYTES
        } else {
            capped
        };
        let low = self.effective_cap_bytes / 4;
        self.low_threshold_bytes = if low < DCSCTP_LOW_THRESHOLD_BYTES {
            if DCSCTP_LOW_THRESHOLD_BYTES < self.effective_cap_bytes { DCSCTP_LOW_THRESHOLD_BYTES } else { self.effective_cap_bytes }
        } else {
            DCSCTP_LOW_THRESHOLD_BYTES
        };
    }

    pub const fn on_buffered_amount_low_event(&mut self, current_buffered_bytes: usize) {
        if current_buffered_bytes <= self.low_threshold_bytes {
            self.paused_for_drain = false;
        }
    }

    #[must_use]
    pub fn evaluate_send(
        &mut self,
        current_buffered_bytes: usize,
        next_packet_bytes: usize,
    ) -> DcsctpBackpressureDecision {
        if self.paused_for_drain {
            if current_buffered_bytes <= self.low_threshold_bytes {
                self.paused_for_drain = false;
            } else {
                return DcsctpBackpressureDecision::WaitForBufferedAmountLow {
                    effective_cap_bytes: self.effective_cap_bytes,
                    low_threshold_bytes: self.low_threshold_bytes,
                };
            }
        }

        let projected = current_buffered_bytes.saturating_add(next_packet_bytes);
        if projected > self.effective_cap_bytes {
            self.paused_for_drain = true;
            self.paused_events += 1;
            return DcsctpBackpressureDecision::WaitForBufferedAmountLow {
                effective_cap_bytes: self.effective_cap_bytes,
                low_threshold_bytes: self.low_threshold_bytes,
            };
        }

        DcsctpBackpressureDecision::SendNow {
            effective_cap_bytes: self.effective_cap_bytes,
            headroom_bytes: self.effective_cap_bytes - projected,
        }
    }
}

impl Default for DcsctpBufferedAmountCoupler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dcsctp_coupler_bounds_buffer_and_hysteresis_drains_to_16kib() {
        let mut coupler = DcsctpBufferedAmountCoupler::new();
        coupler.update_bdp_bytes(80_000);
        assert_eq!(coupler.effective_cap_bytes(), 40_000);
        assert_eq!(coupler.low_threshold_bytes(), DCSCTP_LOW_THRESHOLD_BYTES);

        assert!(matches!(
            coupler.evaluate_send(30_000, 1_152),
            DcsctpBackpressureDecision::SendNow { .. }
        ));
        assert!(matches!(
            coupler.evaluate_send(39_500, 1_152),
            DcsctpBackpressureDecision::WaitForBufferedAmountLow { .. }
        ));
        assert!(coupler.is_paused());

        assert!(matches!(
            coupler.evaluate_send(25_000, 1_152),
            DcsctpBackpressureDecision::WaitForBufferedAmountLow { .. }
        ));
        coupler.on_buffered_amount_low_event(16_384);
        assert!(!coupler.is_paused());
    }
}