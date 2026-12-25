pub const BASE_POW_BITS: u8 = 8;
pub const MAX_POW_BITS: u8 = 22;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowEscalationSnapshot {
    pub required_bits: u8,
    pub window_arrivals: u32,
    pub target_capacity_per_window: u32,
    pub overload_factor_x100: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlashCrowdPowDampener {
    target_capacity_per_window: u32,
    window_duration_ms: u64,
    window_start_ms: u64,
    window_arrivals: u32,
    current_bits: u8,
}

impl FlashCrowdPowDampener {
    #[must_use]
    pub const fn new(target_capacity_per_window: u32, window_duration_ms: u64) -> Self {
        let cap = if target_capacity_per_window == 0 {
            1
        } else {
            target_capacity_per_window
        };
        let dur = if window_duration_ms == 0 {
            1_000
        } else {
            window_duration_ms
        };
        Self {
            target_capacity_per_window: cap,
            window_duration_ms: dur,
            window_start_ms: 0,
            window_arrivals: 0,
            current_bits: BASE_POW_BITS,
        }
    }

    #[must_use]
    pub const fn current_bits(&self) -> u8 {
        self.current_bits
    }

    pub fn record_arrivals(&mut self, now_ms: u64, count: u32) -> PowEscalationSnapshot {
        if now_ms.saturating_sub(self.window_start_ms) >= self.window_duration_ms {
            self.window_start_ms = now_ms;
            self.window_arrivals = 0;
        }
        self.window_arrivals = self.window_arrivals.saturating_add(count);

        let overload_x100 = ((self.window_arrivals as u64).saturating_mul(100)
            / (self.target_capacity_per_window as u64))
            .min(u64::from(u32::MAX)) as u32;

        let target_bits = if self.window_arrivals <= self.target_capacity_per_window {
            BASE_POW_BITS
        } else {
            let ratio = self.window_arrivals / self.target_capacity_per_window;
            let extra = (31u32 - ratio.leading_zeros()) as u8;
            let sum = BASE_POW_BITS.saturating_add(extra.saturating_mul(2));
            if sum > MAX_POW_BITS {
                MAX_POW_BITS
            } else {
                sum
            }
        };

        if target_bits > self.current_bits {
            self.current_bits = target_bits;
        } else if target_bits < self.current_bits && self.window_arrivals == count {
            self.current_bits = self.current_bits.saturating_sub(1).max(BASE_POW_BITS);
        }

        PowEscalationSnapshot {
            required_bits: self.current_bits,
            window_arrivals: self.window_arrivals,
            target_capacity_per_window: self.target_capacity_per_window,
            overload_factor_x100: overload_x100,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flash_crowd_100k_escalates_pow_logarithmically_and_decays() {
        let mut dampener = FlashCrowdPowDampener::new(500, 1_000);
        let calm = dampener.record_arrivals(0, 200);
        assert_eq!(calm.required_bits, BASE_POW_BITS);

        let surge = dampener.record_arrivals(500, 100_000);
        assert!(surge.required_bits >= 20 && surge.required_bits <= MAX_POW_BITS);

        let cool = dampener.record_arrivals(2_000, 100);
        assert!(cool.required_bits < surge.required_bits);
    }
}