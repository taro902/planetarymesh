#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockProfile {
    pub timer_granularity_us: u64,
    pub quartz_skew_ppm: f64,
}

impl ClockProfile {
    pub const CHROME_5US: Self = Self {
        timer_granularity_us: 5,
        quartz_skew_ppm: 15.0,
    };
    pub const SAFARI_100US: Self = Self {
        timer_granularity_us: 100,
        quartz_skew_ppm: -40.0,
    };
    pub const FIREFOX_RFP_1000US: Self = Self {
        timer_granularity_us: 1_000,
        quartz_skew_ppm: 75.0,
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeterministicClockInjector {
    true_time_us: u64,
    ntp_offset_us: i64,
    profile: ClockProfile,
}

impl DeterministicClockInjector {
    #[must_use]
    pub const fn new(profile: ClockProfile) -> Self {
        let gran = if profile.timer_granularity_us == 0 {
            1
        } else {
            profile.timer_granularity_us
        };
        Self {
            true_time_us: 0,
            ntp_offset_us: 0,
            profile: ClockProfile {
                timer_granularity_us: gran,
                quartz_skew_ppm: profile.quartz_skew_ppm,
            },
        }
    }

    pub const fn advance_true_us(&mut self, delta_us: u64) {
        self.true_time_us = self.true_time_us.saturating_add(delta_us);
    }

    pub const fn inject_ntp_jump_us(&mut self, step_us: i64) {
        self.ntp_offset_us = self.ntp_offset_us.saturating_add(step_us);
    }

    #[must_use]
    pub const fn true_time_us(&self) -> u64 {
        self.true_time_us
    }

    #[must_use]
    pub fn local_drifted_time_us(&self) -> i64 {
        let elapsed_s = (self.true_time_us as f64) * 1.0e-6;
        let drift = (self.profile.quartz_skew_ppm * elapsed_s) as i64;
        (self.true_time_us as i64)
            .saturating_add(drift)
            .saturating_add(self.ntp_offset_us)
    }

    #[must_use]
    pub fn coarsened_perf_now_us(&self) -> f64 {
        let raw = self.local_drifted_time_us().max(0) as u64;
        let g = self.profile.timer_granularity_us;
        ((raw / g) * g) as f64
    }

    #[must_use]
    pub fn synthetic_one_way_delay_us(&self, true_propagation_us: i64, queue_us: i64) -> i64 {
        let drift_delta = self
            .local_drifted_time_us()
            .saturating_sub(self.true_time_us as i64);
        true_propagation_us
            .saturating_add(queue_us)
            .saturating_add(drift_delta)
    }
}