use pm_abi::WIRE_MAX_PACKET_BYTES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaultInjectionConfig {
    pub partition_50pct_active: bool,
    pub drop_rate_bps: u16,
    pub pollute_relay_payload: bool,
    pub inject_replay_duplicate: bool,
    pub base_rtt_us: u64,
    pub jitter_us: u64,
}

impl FaultInjectionConfig {
    pub const CLEAN: Self = Self {
        partition_50pct_active: false,
        drop_rate_bps: 0,
        pollute_relay_payload: false,
        inject_replay_duplicate: false,
        base_rtt_us: 30_000,
        jitter_us: 2_000,
    };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkPacket {
    pub src_node: u64,
    pub dst_node: u64,
    pub seq_id: u64,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InjectedPacketOutcome {
    DeliveredClean { delivery_latency_us: u64 },
    DeliveredPolluted { bit_flipped_offset: usize },
    DeliveredWithReplayDuplicate,
    DroppedPartition,
    DroppedLoss,
    RejectedOversizedMtu,
}

pub struct AdversarialNetworkEmulator {
    cfg: FaultInjectionConfig,
    rng_state: u64,
    delivered_count: u64,
    dropped_count: u64,
    polluted_count: u64,
    replayed_count: u64,
}

impl AdversarialNetworkEmulator {
    #[must_use]
    pub const fn new(cfg: FaultInjectionConfig, seed: u64) -> Self {
        Self {
            cfg,
            rng_state: if seed == 0 { 0x504D_C4A0 } else { seed },
            delivered_count: 0,
            dropped_count: 0,
            polluted_count: 0,
            replayed_count: 0,
        }
    }

    pub fn set_config(&mut self, cfg: FaultInjectionConfig) {
        self.cfg = cfg;
    }

    #[must_use]
    pub const fn delivered_count(&self) -> u64 {
        self.delivered_count
    }

    #[must_use]
    pub const fn dropped_count(&self) -> u64 {
        self.dropped_count
    }

    #[must_use]
    pub const fn polluted_count(&self) -> u64 {
        self.polluted_count
    }

    #[must_use]
    pub const fn replayed_count(&self) -> u64 {
        self.replayed_count
    }

    fn next_rand(&mut self) -> u64 {
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[must_use]
    pub fn transmit(&mut self, pkt: &mut NetworkPacket) -> InjectedPacketOutcome {
        if pkt.bytes.len() > WIRE_MAX_PACKET_BYTES {
            self.dropped_count += 1;
            return InjectedPacketOutcome::RejectedOversizedMtu;
        }

        if self.cfg.partition_50pct_active && ((pkt.src_node & 1) != (pkt.dst_node & 1)) {
            self.dropped_count += 1;
            return InjectedPacketOutcome::DroppedPartition;
        }

        let roll_bps = (self.next_rand() % 10_000) as u16;
        if roll_bps < self.cfg.drop_rate_bps {
            self.dropped_count += 1;
            return InjectedPacketOutcome::DroppedLoss;
        }

        if self.cfg.pollute_relay_payload && !pkt.bytes.is_empty() {
            let flip_off = (self.next_rand() as usize) % pkt.bytes.len();
            pkt.bytes[flip_off] ^= 0x01;
            self.polluted_count += 1;
            return InjectedPacketOutcome::DeliveredPolluted {
                bit_flipped_offset: flip_off,
            };
        }

        self.delivered_count += 1;
        if self.cfg.inject_replay_duplicate {
            self.replayed_count += 1;
            return InjectedPacketOutcome::DeliveredWithReplayDuplicate;
        }

        let jitter = if self.cfg.jitter_us == 0 {
            0
        } else {
            self.next_rand() % self.cfg.jitter_us
        };
        InjectedPacketOutcome::DeliveredClean {
            delivery_latency_us: (self.cfg.base_rtt_us / 2).saturating_add(jitter),
        }
    }
}