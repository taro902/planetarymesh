pub const MAX_MULTIPATH_COUNT: usize = 4;
pub const DCSCTP_HARD_CAP_BYTES: u32 = 65_536;
pub const DCSCTP_BUFFERED_LOW_BYTES: u32 = 16_384;
pub const LEDBAT_TARGET_QUEUE_US: u32 = 25_000;
pub const MSS_PAYLOAD_BYTES: u32 = 1120;
pub const MIN_CWND_BYTES: u32 = MSS_PAYLOAD_BYTES * 2;
pub const MAX_CWND_BYTES: u32 = 4 * 1024 * 1024;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PathTransport {
    WebRtcDataChannel,
    WebTransportDatagram,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MultipathLeg {
    pub active: bool,
    pub transport: PathTransport,
    pub cwnd_bytes: u32,
    pub min_owd_us: u32,
    pub current_owd_us: u32,
    pub rtt_us: u32,
    pub bytes_acked_since_loss: u64,
    pub prev_bytes_since_loss: u64,
    pub inflight_bytes: u32,
}

impl MultipathLeg {
    pub const fn new(transport: PathTransport, initial_rtt_us: u32) -> Self {
        let rtt = if initial_rtt_us < 1_000 {
            1_000
        } else {
            initial_rtt_us
        };
        Self {
            active: true,
            transport,
            cwnd_bytes: MSS_PAYLOAD_BYTES * 8,
            min_owd_us: rtt / 2,
            current_owd_us: rtt / 2,
            rtt_us: rtt,
            bytes_acked_since_loss: MSS_PAYLOAD_BYTES as u64 * 8,
            prev_bytes_since_loss: MSS_PAYLOAD_BYTES as u64 * 8,
            inflight_bytes: 0,
        }
    }

    pub const fn queuing_delay_us(&self) -> u32 {
        self.current_owd_us.saturating_sub(self.min_owd_us)
    }

    pub const fn rate_score_bps(&self) -> u64 {
        let rtt = if self.rtt_us == 0 { 1 } else { self.rtt_us as u64 };
        ((self.cwnd_bytes as u64) * 1_000_000) / rtt
    }

    pub const fn dcsctp_send_ceiling(&self, bdp_bytes: u32) -> u32 {
        let half_bdp = bdp_bytes / 2;
        if half_bdp < DCSCTP_HARD_CAP_BYTES {
            half_bdp
        } else {
            DCSCTP_HARD_CAP_BYTES
        }
    }

    pub const fn can_enqueue_dcsctp(&self, buffered_amount: u32, bdp_bytes: u32) -> bool {
        let ceiling = self.dcsctp_send_ceiling(bdp_bytes);
        buffered_amount <= ceiling
    }
}

#[derive(Clone, Debug)]
pub struct CoupledOliaController {
    pub legs: [MultipathLeg; MAX_MULTIPATH_COUNT],
    pub num_legs: usize,
}

impl CoupledOliaController {
    pub const fn new_dual_path(webrtc_rtt_us: u32, webtransport_rtt_us: u32) -> Self {
        let inactive = MultipathLeg {
            active: false,
            transport: PathTransport::WebRtcDataChannel,
            cwnd_bytes: MIN_CWND_BYTES,
            min_owd_us: 1_000,
            current_owd_us: 1_000,
            rtt_us: 2_000,
            bytes_acked_since_loss: 1,
            prev_bytes_since_loss: 1,
            inflight_bytes: 0,
        };
        Self {
            legs: [
                MultipathLeg::new(PathTransport::WebRtcDataChannel, webrtc_rtt_us),
                MultipathLeg::new(PathTransport::WebTransportDatagram, webtransport_rtt_us),
                inactive,
                inactive,
            ],
            num_legs: 2,
        }
    }

    pub fn on_ack(&mut self, leg_idx: usize, acked_bytes: u32, owd_us: u32, rtt_us: u32) {
        if leg_idx >= self.num_legs || !self.legs[leg_idx].active {
            return;
        }
        let rtt_clamped = if rtt_us < 1_000 { 1_000 } else { rtt_us };
        self.legs[leg_idx].rtt_us = rtt_clamped;
        self.legs[leg_idx].current_owd_us = owd_us;
        if owd_us < self.legs[leg_idx].min_owd_us {
            self.legs[leg_idx].min_owd_us = owd_us;
        }
        self.legs[leg_idx].bytes_acked_since_loss = self.legs[leg_idx]
            .bytes_acked_since_loss
            .saturating_add(acked_bytes as u64);

        let qdelay = self.legs[leg_idx].queuing_delay_us();
        if qdelay > LEDBAT_TARGET_QUEUE_US {
            let excess = qdelay - LEDBAT_TARGET_QUEUE_US;
            let backoff = ((MSS_PAYLOAD_BYTES as u64) * (excess as u64))
                / (LEDBAT_TARGET_QUEUE_US as u64 * 4);
            let dec = if backoff > (MSS_PAYLOAD_BYTES as u64) {
                MSS_PAYLOAD_BYTES
            } else if backoff == 0 {
                1
            } else {
                backoff as u32
            };
            let next_cwnd = self.legs[leg_idx].cwnd_bytes.saturating_sub(dec);
            self.legs[leg_idx].cwnd_bytes = if next_cwnd < MIN_CWND_BYTES {
                MIN_CWND_BYTES
            } else {
                next_cwnd
            };
            return;
        }

        let mut best_rate = 0u64;
        let mut best_leg = leg_idx;
        let mut sum_rate = 0u64;
        for i in 0..self.num_legs {
            if self.legs[i].active {
                let r = self.legs[i].rate_score_bps();
                sum_rate = sum_rate.saturating_add(r);
                if r > best_rate {
                    best_rate = r;
                    best_leg = i;
                }
            }
        }
        if sum_rate == 0 {
            return;
        }

        let leg_rate = self.legs[leg_idx].rate_score_bps() as u128;
        let denom = (sum_rate as u128)
            .saturating_mul(self.legs[leg_idx].cwnd_bytes as u128)
            .max(1);
        let coupled_inc = ((acked_bytes as u128) * (MSS_PAYLOAD_BYTES as u128) * leg_rate) / denom;
        let alpha_bonus: u128 = if leg_idx == best_leg {
            ((acked_bytes as u128) * (MSS_PAYLOAD_BYTES as u128))
                / ((self.legs[leg_idx].cwnd_bytes as u128).max(1) * 4)
        } else {
            0
        };
        let total_inc = coupled_inc
            .saturating_add(alpha_bonus)
            .min(MSS_PAYLOAD_BYTES as u128) as u32;
        let next_cwnd = self.legs[leg_idx].cwnd_bytes.saturating_add(total_inc);
        self.legs[leg_idx].cwnd_bytes = if next_cwnd > MAX_CWND_BYTES {
            MAX_CWND_BYTES
        } else {
            next_cwnd
        };
    }

    pub fn on_loss(&mut self, leg_idx: usize) {
        if leg_idx >= self.num_legs || !self.legs[leg_idx].active {
            return;
        }
        self.legs[leg_idx].prev_bytes_since_loss = self.legs[leg_idx].bytes_acked_since_loss;
        self.legs[leg_idx].bytes_acked_since_loss = 0;
        let halved = self.legs[leg_idx].cwnd_bytes / 2;
        self.legs[leg_idx].cwnd_bytes = if halved < MIN_CWND_BYTES {
            MIN_CWND_BYTES
        } else {
            halved
        };
    }

    pub fn select_best_path_for_packet(&self) -> Option<usize> {
        let mut best_idx: Option<usize> = None;
        let mut best_score = 0u64;
        for i in 0..self.num_legs {
            let leg = &self.legs[i];
            if !leg.active || leg.inflight_bytes >= leg.cwnd_bytes {
                continue;
            }
            let penalty = 1u64 + (leg.queuing_delay_us() as u64 / 5_000);
            let score = leg.rate_score_bps() / penalty;
            if best_idx.is_none() || score > best_score {
                best_score = score;
                best_idx = Some(i);
            }
        }
        best_idx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coupled_olia_shifts_traffic_away_from_bufferbloated_path() {
        let mut ctrl = CoupledOliaController::new_dual_path(40_000, 40_000);
        for _ in 0..32 {
            ctrl.on_ack(0, MSS_PAYLOAD_BYTES, 85_000, 120_000);
            ctrl.on_ack(1, MSS_PAYLOAD_BYTES, 20_000, 40_000);
        }
        assert!(ctrl.legs[1].cwnd_bytes > ctrl.legs[0].cwnd_bytes);
        assert_eq!(ctrl.select_best_path_for_packet(), Some(1));
        assert!(ctrl.legs[0].can_enqueue_dcsctp(DCSCTP_BUFFERED_LOW_BYTES, 200_000));
        assert!(!ctrl.legs[0].can_enqueue_dcsctp(DCSCTP_HARD_CAP_BYTES + 1, 200_000));
    }

    #[test]
    fn olia_large_acked_bytes_does_not_overflow() {
        let mut ctrl = CoupledOliaController::new_dual_path(1_000, 1_000);
        ctrl.legs[0].cwnd_bytes = MAX_CWND_BYTES;
        ctrl.legs[1].cwnd_bytes = MAX_CWND_BYTES;
        ctrl.on_ack(0, u32::MAX, 500, 1_000);
        assert!(ctrl.legs[0].cwnd_bytes <= MAX_CWND_BYTES);
    }

    #[test]
    fn prop_wire_header_1120_accepted_1121_rejected_and_olia_bounds() {
        use pm_abi::{PacketKind, QosClass, WIRE_MAX_PACKET_BYTES, WireHeader256, WireHeaderError};

        let ok_hdr = WireHeader256::try_new(
            PacketKind::RaptorQSource,
            0,
            QosClass::Standard,
            1,
            1,
            0,
            0,
            1,
            1_120,
            0,
            0,
        );
        assert!(ok_hdr.is_ok());
        if let Ok(h) = ok_hdr {
            assert_eq!(h.total_packet_bytes(), WIRE_MAX_PACKET_BYTES);
            assert_eq!(WIRE_MAX_PACKET_BYTES, 1_152);
        }
        assert_eq!(
            WireHeader256::try_new(
                PacketKind::RaptorQSource,
                0,
                QosClass::Standard,
                1,
                1,
                0,
                0,
                1,
                1_121,
                0,
                0,
            ),
            Err(WireHeaderError::PayloadLenExceeded(1_121))
        );

        let mut ctrl = CoupledOliaController::new_dual_path(10_000, 50_000);
        for step in 0..500u32 {
            let leg = (step & 1) as usize;
            if step % 7 == 0 {
                ctrl.on_loss(leg);
            } else {
                let owd = if step % 3 == 0 { 100_000 } else { 5_000 };
                ctrl.on_ack(leg, MSS_PAYLOAD_BYTES, owd, 20_000 + (step % 50) * 1_000);
            }
            for i in 0..2 {
                assert!(ctrl.legs[i].cwnd_bytes >= MIN_CWND_BYTES);
                assert!(ctrl.legs[i].cwnd_bytes <= MAX_CWND_BYTES);
            }
        }
    }
}