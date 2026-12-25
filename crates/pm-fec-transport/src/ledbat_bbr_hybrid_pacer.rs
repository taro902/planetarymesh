use pm_abi::WIRE_MAX_PACKET_BYTES;

pub const LEDBAT_TARGET_QUEUE_US: u64 = 60_000;
pub const BBR_STARTUP_GAIN_Q8: u32 = 709;
pub const BBR_DRAIN_GAIN_Q8: u32 = 192;
pub const BBR_STEADY_GAIN_Q8: u32 = 256;
pub const PACER_MIN_RATE_BPS: u64 = 64_000;
pub const PACER_MAX_RATE_BPS: u64 = 1_250_000_000;
pub const PACER_MIN_CWND_BYTES: usize = 16_384;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PacerMode {
    Startup = 0,
    Drain = 1,
    LedbatScavenger = 2,
    ProbeRtt = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacingSnapshot {
    pub mode: PacerMode,
    pub pacing_rate_bytes_per_sec: u64,
    pub cwnd_bytes: usize,
    pub bdp_bytes: usize,
    pub min_rtt_us: u64,
    pub pacing_interval_us: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedbatBbrHybridPacer {
    mode: PacerMode,
    btl_bw_bytes_per_sec: u64,
    min_rtt_us: u64,
    cwnd_bytes: usize,
    startup_stalled_rounds: u32,
    prev_bw_bytes_per_sec: u64,
    last_probe_rtt_us: u64,
}

impl LedbatBbrHybridPacer {
    #[must_use]
    pub const fn new(initial_rate_bytes_per_sec: u64, initial_rtt_us: u64) -> Self {
        let rate = clamp_rate(initial_rate_bytes_per_sec);
        let rtt = if initial_rtt_us == 0 { 20_000 } else { initial_rtt_us };
        let bdp = compute_bdp_bytes(rate, rtt);
        let cwnd = if bdp < PACER_MIN_CWND_BYTES {
            PACER_MIN_CWND_BYTES
        } else {
            bdp
        };
        Self {
            mode: PacerMode::Startup,
            btl_bw_bytes_per_sec: rate,
            min_rtt_us: rtt,
            cwnd_bytes: cwnd,
            startup_stalled_rounds: 0,
            prev_bw_bytes_per_sec: rate,
            last_probe_rtt_us: 0,
        }
    }

    pub fn on_ack_sample(
        &mut self,
        now_us: u64,
        delivered_bytes: u64,
        interval_us: u64,
        rtt_us: u64,
        queuing_delay_us: i64,
    ) {
        if rtt_us > 0 && rtt_us < self.min_rtt_us {
            self.min_rtt_us = rtt_us;
            self.last_probe_rtt_us = now_us;
        }

        if interval_us > 0 && delivered_bytes > 0 {
            let sample_bw = clamp_rate((delivered_bytes.saturating_mul(1_000_000)) / interval_us);
            if sample_bw >= self.btl_bw_bytes_per_sec {
                self.btl_bw_bytes_per_sec = sample_bw;
            } else {
                self.btl_bw_bytes_per_sec =
                    clamp_rate((self.btl_bw_bytes_per_sec * 7 + sample_bw) / 8);
            }
        }

        let bdp = compute_bdp_bytes(self.btl_bw_bytes_per_sec, self.min_rtt_us);

        match self.mode {
            PacerMode::Startup => {
                if self.btl_bw_bytes_per_sec * 4 < self.prev_bw_bytes_per_sec * 5 {
                    self.startup_stalled_rounds += 1;
                } else {
                    self.startup_stalled_rounds = 0;
                    self.prev_bw_bytes_per_sec = self.btl_bw_bytes_per_sec;
                }
                self.cwnd_bytes = (bdp.saturating_mul(2)).max(PACER_MIN_CWND_BYTES);
                if self.startup_stalled_rounds >= 3 || queuing_delay_us > (LEDBAT_TARGET_QUEUE_US as i64) {
                    self.mode = PacerMode::Drain;
                }
            }
            PacerMode::Drain => {
                self.cwnd_bytes = bdp.max(PACER_MIN_CWND_BYTES);
                if queuing_delay_us <= (LEDBAT_TARGET_QUEUE_US as i64) / 2 {
                    self.mode = PacerMode::LedbatScavenger;
                }
            }
            PacerMode::LedbatScavenger => {
                let off_target = (LEDBAT_TARGET_QUEUE_US as i64).saturating_sub(queuing_delay_us);
                if off_target >= 0 {
                    let gain_bytes = ((WIRE_MAX_PACKET_BYTES as i128) * (off_target as i128))
                        / (LEDBAT_TARGET_QUEUE_US as i128);
                    let gain_usize = gain_bytes.clamp(0, usize::MAX as i128) as usize;
                    self.cwnd_bytes = self
                        .cwnd_bytes
                        .saturating_add(gain_usize)
                        .min(bdp.saturating_mul(2).max(PACER_MIN_CWND_BYTES));
                } else {
                    let excess = off_target.unsigned_abs();
                    let dec = ((self.cwnd_bytes as u64).saturating_mul(excess)
                        / LEDBAT_TARGET_QUEUE_US.saturating_mul(2)) as usize;
                    self.cwnd_bytes = self.cwnd_bytes.saturating_sub(dec).max(PACER_MIN_CWND_BYTES);
                }
                if now_us.saturating_sub(self.last_probe_rtt_us) >= 10_000_000 {
                    self.mode = PacerMode::ProbeRtt;
                    self.last_probe_rtt_us = now_us;
                }
            }
            PacerMode::ProbeRtt => {
                self.cwnd_bytes = PACER_MIN_CWND_BYTES;
                if now_us.saturating_sub(self.last_probe_rtt_us) >= 200_000 {
                    self.mode = PacerMode::LedbatScavenger;
                }
            }
        }
    }

    pub fn on_loss_event(&mut self) {
        self.cwnd_bytes = (self.cwnd_bytes / 2).max(PACER_MIN_CWND_BYTES);
        self.btl_bw_bytes_per_sec = clamp_rate((self.btl_bw_bytes_per_sec * 7) / 10);
        if self.mode == PacerMode::Startup {
            self.mode = PacerMode::Drain;
        }
    }

    #[must_use]
    pub const fn snapshot(&self, packet_bytes: usize) -> PacingSnapshot {
        let gain_q8 = match self.mode {
            PacerMode::Startup => BBR_STARTUP_GAIN_Q8,
            PacerMode::Drain => BBR_DRAIN_GAIN_Q8,
            PacerMode::LedbatScavenger => BBR_STEADY_GAIN_Q8,
            PacerMode::ProbeRtt => BBR_DRAIN_GAIN_Q8,
        };
        let pacing_rate = clamp_rate(
            (self.btl_bw_bytes_per_sec.saturating_mul(gain_q8 as u64)) >> 8,
        );
        let bdp = compute_bdp_bytes(self.btl_bw_bytes_per_sec, self.min_rtt_us);
        let pkt = if packet_bytes == 0 {
            WIRE_MAX_PACKET_BYTES
        } else {
            packet_bytes
        };
        let interval_us = ((pkt as u64).saturating_mul(1_000_000)) / pacing_rate;

        PacingSnapshot {
            mode: self.mode,
            pacing_rate_bytes_per_sec: pacing_rate,
            cwnd_bytes: self.cwnd_bytes,
            bdp_bytes: bdp,
            min_rtt_us: self.min_rtt_us,
            pacing_interval_us: if interval_us == 0 { 1 } else { interval_us },
        }
    }
}

#[must_use]
const fn clamp_rate(rate: u64) -> u64 {
    if rate < PACER_MIN_RATE_BPS {
        PACER_MIN_RATE_BPS
    } else if rate > PACER_MAX_RATE_BPS {
        PACER_MAX_RATE_BPS
    } else {
        rate
    }
}

#[must_use]
const fn compute_bdp_bytes(rate_bps: u64, rtt_us: u64) -> usize {
    let prod = (rate_bps as u128).saturating_mul(rtt_us as u128) / 1_000_000u128;
    if prod > (usize::MAX as u128) {
        usize::MAX
    } else {
        prod as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ledbat_bbr_backs_off_on_queuing_delay_and_loss() {
        let mut pacer = LedbatBbrHybridPacer::new(5_000_000, 30_000);
        pacer.on_ack_sample(100_000, 100_000, 20_000, 30_000, 90_000);
        assert_eq!(pacer.snapshot(WIRE_MAX_PACKET_BYTES).mode, PacerMode::Drain);

        pacer.on_ack_sample(200_000, 100_000, 20_000, 30_000, 10_000);
        assert_eq!(
            pacer.snapshot(WIRE_MAX_PACKET_BYTES).mode,
            PacerMode::LedbatScavenger
        );

        let before_cwnd = pacer.snapshot(WIRE_MAX_PACKET_BYTES).cwnd_bytes;
        pacer.on_loss_event();
        assert!(pacer.snapshot(WIRE_MAX_PACKET_BYTES).cwnd_bytes <= before_cwnd);
    }

    #[test]
    fn ledbat_handles_extreme_queuing_delay_bounds() {
        let mut pacer = LedbatBbrHybridPacer::new(5_000_000, 30_000);
        pacer.on_ack_sample(100_000, 100_000, 20_000, 30_000, 90_000);
        pacer.on_ack_sample(200_000, 100_000, 20_000, 30_000, 10_000);
        pacer.on_ack_sample(300_000, 100_000, 20_000, 30_000, i64::MIN);
        assert!(pacer.snapshot(WIRE_MAX_PACKET_BYTES).cwnd_bytes >= PACER_MIN_CWND_BYTES);
        pacer.on_ack_sample(400_000, 100_000, 20_000, 30_000, i64::MAX);
        assert_eq!(pacer.snapshot(WIRE_MAX_PACKET_BYTES).cwnd_bytes, PACER_MIN_CWND_BYTES);
    }
}