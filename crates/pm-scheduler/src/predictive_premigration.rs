use alloc::vec::Vec;

pub const EWMA_ALPHA_SHIFT: u32 = 2;
pub const PRESSURE_SCALE: u32 = 1_000;
pub const DEFAULT_WARN_THRESHOLD: u32 = 700;
pub const DEFAULT_SHUTDOWN_THRESHOLD: u32 = 900;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PreMigrationError {
    InvalidThreshold,
    InvalidBandwidth,
    NoHealthyDestination,
    MigrationExceedsWarnWindow,
    VerificationFailed,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct NodeHealthSample {
    pub thermal_permille: u32,
    pub battery_drain_permille: u32,
    pub rtt_jitter_permille: u32,
    pub timestamp_ms: u64,
}

impl NodeHealthSample {
    #[inline]
    pub const fn composite_pressure(&self) -> u32 {
        let t = if self.thermal_permille > PRESSURE_SCALE {
            PRESSURE_SCALE
        } else {
            self.thermal_permille
        };
        let b = if self.battery_drain_permille > PRESSURE_SCALE {
            PRESSURE_SCALE
        } else {
            self.battery_drain_permille
        };
        let r = if self.rtt_jitter_permille > PRESSURE_SCALE {
            PRESSURE_SCALE
        } else {
            self.rtt_jitter_permille
        };
        (5 * t + 3 * b + 2 * r) / 10
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct EwmaPressureTracker {
    pub node_id: u32,
    pub ewma_pressure: u32,
    pub ewma_slope_per_sec: u32,
    pub last_timestamp_ms: u64,
    pub warn_threshold: u32,
    pub shutdown_threshold: u32,
    pub initialized: bool,
}

impl EwmaPressureTracker {
    pub fn new(
        node_id: u32,
        warn_threshold: u32,
        shutdown_threshold: u32,
    ) -> Result<Self, PreMigrationError> {
        if warn_threshold == 0
            || shutdown_threshold <= warn_threshold
            || shutdown_threshold > PRESSURE_SCALE
        {
            return Err(PreMigrationError::InvalidThreshold);
        }
        Ok(Self {
            node_id,
            ewma_pressure: 0,
            ewma_slope_per_sec: 0,
            last_timestamp_ms: 0,
            warn_threshold,
            shutdown_threshold,
            initialized: false,
        })
    }

    pub fn update(&mut self, sample: NodeHealthSample) -> u32 {
        let p = sample.composite_pressure();
        if !self.initialized {
            self.ewma_pressure = p;
            self.ewma_slope_per_sec = 0;
            self.last_timestamp_ms = sample.timestamp_ms;
            self.initialized = true;
            return self.ewma_pressure;
        }
        let prev = self.ewma_pressure;
        let next = ((prev * 3) + p) >> EWMA_ALPHA_SHIFT;
        let dt_ms = sample.timestamp_ms.saturating_sub(self.last_timestamp_ms);
        if dt_ms > 0 && next > prev {
            let delta = (next - prev) as u64;
            let inst_slope = ((delta * 1_000u64) / dt_ms) as u32;
            self.ewma_slope_per_sec = ((self.ewma_slope_per_sec * 3) + inst_slope) >> 2;
        } else if next <= prev {
            self.ewma_slope_per_sec = (self.ewma_slope_per_sec * 3) >> 2;
        }
        self.ewma_pressure = next;
        self.last_timestamp_ms = sample.timestamp_ms;
        self.ewma_pressure
    }

    pub const fn estimated_time_to_shutdown_ms(&self) -> u64 {
        if self.ewma_pressure >= self.shutdown_threshold {
            return 0;
        }
        let gap = (self.shutdown_threshold - self.ewma_pressure) as u64;
        let slope = if self.ewma_slope_per_sec == 0 {
            1u64
        } else {
            self.ewma_slope_per_sec as u64
        };
        (gap * 1_000u64) / slope
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PreMigrationPlan {
    pub src_node: u32,
    pub dst_node: u32,
    pub moe_expert_shard_id: u32,
    pub kv_page_count: u32,
    pub total_transfer_bytes: u64,
    pub t_migrate_ms: u64,
    pub t_warn_ms: u64,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CandidatePeer {
    pub node_id: u32,
    pub ewma_pressure: u32,
    pub free_kv_blocks: u32,
    pub uplink_bps: u64,
    pub rtt_ms: u64,
}

pub const fn estimate_migration_time_ms(
    total_bytes: u64,
    uplink_bps: u64,
    rtt_ms: u64,
) -> Result<u64, PreMigrationError> {
    if uplink_bps == 0 {
        return Err(PreMigrationError::InvalidBandwidth);
    }
    let xfer_ms_u128 = (total_bytes as u128) * 8u128 * 1_000u128 / (uplink_bps as u128);
    let xfer_ms = if xfer_ms_u128 > (u64::MAX as u128) {
        u64::MAX
    } else {
        xfer_ms_u128 as u64
    };
    Ok(rtt_ms.saturating_add(xfer_ms))
}

pub fn evaluate_predictive_premigration(
    tracker: &EwmaPressureTracker,
    moe_expert_shard_id: u32,
    moe_shard_bytes: u64,
    kv_page_count: u32,
    bytes_per_kv_page: u64,
    peers: &[CandidatePeer],
) -> Result<Option<PreMigrationPlan>, PreMigrationError> {
    if tracker.ewma_pressure < tracker.warn_threshold {
        return Ok(None);
    }
    let t_warn_ms = tracker.estimated_time_to_shutdown_ms();
    let total_bytes =
        moe_shard_bytes.saturating_add((kv_page_count as u64).saturating_mul(bytes_per_kv_page));

    let mut best_peer: Option<(CandidatePeer, u64)> = None;
    let mut i = 0usize;
    while i < peers.len() {
        let p = peers[i];
        if p.node_id != tracker.node_id
            && p.ewma_pressure < tracker.warn_threshold
            && p.free_kv_blocks >= kv_page_count
            && p.uplink_bps > 0
        {
            let t_mig = estimate_migration_time_ms(total_bytes, p.uplink_bps, p.rtt_ms)?;
            if t_mig < t_warn_ms {
                let replace = match best_peer {
                    None => true,
                    Some((cur, cur_t)) => {
                        p.ewma_pressure < cur.ewma_pressure
                            || (p.ewma_pressure == cur.ewma_pressure && t_mig < cur_t)
                    }
                };
                if replace {
                    best_peer = Some((p, t_mig));
                }
            }
        }
        i += 1;
    }

    match best_peer {
        Some((dst, t_migrate_ms)) => Ok(Some(PreMigrationPlan {
            src_node: tracker.node_id,
            dst_node: dst.node_id,
            moe_expert_shard_id,
            kv_page_count,
            total_transfer_bytes: total_bytes,
            t_migrate_ms,
            t_warn_ms,
        })),
        None => Err(PreMigrationError::MigrationExceedsWarnWindow),
    }
}

pub fn collect_evacuated_pages(kv_page_ids: &[u32], plan: &PreMigrationPlan) -> Vec<(u32, u32)> {
    let limit = if (plan.kv_page_count as usize) < kv_page_ids.len() {
        plan.kv_page_count as usize
    } else {
        kv_page_ids.len()
    };
    let mut out = Vec::with_capacity(limit);
    let mut i = 0usize;
    while i < limit {
        out.push((kv_page_ids[i], plan.dst_node));
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ensure(cond: bool) -> Result<(), PreMigrationError> {
        if cond {
            Ok(())
        } else {
            Err(PreMigrationError::VerificationFailed)
        }
    }

    #[test]
    fn test_ewma_triggers_premigration_strictly_before_shutdown() -> Result<(), PreMigrationError> {
        let mut tracker =
            EwmaPressureTracker::new(2, DEFAULT_WARN_THRESHOLD, DEFAULT_SHUTDOWN_THRESHOLD)?;
        let _ = tracker.update(NodeHealthSample {
            thermal_permille: 450,
            battery_drain_permille: 300,
            rtt_jitter_permille: 200,
            timestamp_ms: 0,
        });
        let peers = [
            CandidatePeer {
                node_id: 2,
                ewma_pressure: 750,
                free_kv_blocks: 64,
                uplink_bps: 100_000_000,
                rtt_ms: 15,
            },
            CandidatePeer {
                node_id: 5,
                ewma_pressure: 240,
                free_kv_blocks: 128,
                uplink_bps: 100_000_000,
                rtt_ms: 15,
            },
            CandidatePeer {
                node_id: 9,
                ewma_pressure: 310,
                free_kv_blocks: 128,
                uplink_bps: 200_000_000,
                rtt_ms: 12,
            },
        ];

        let none_yet =
            evaluate_predictive_premigration(&tracker, 3, 4_000_000, 32, 65_536, &peers)?;
        ensure(none_yet.is_none())?;

        let steps = [
            (720u32, 680u32, 600u32, 1_000u64),
            (820, 760, 700, 2_000),
            (860, 820, 760, 3_000),
            (880, 840, 790, 4_000),
            (900, 860, 820, 5_000),
            (920, 880, 840, 6_000),
        ];
        let mut s = 0usize;
        while s < steps.len() {
            let (th, bt, rt, ts) = steps[s];
            let _ = tracker.update(NodeHealthSample {
                thermal_permille: th,
                battery_drain_permille: bt,
                rtt_jitter_permille: rt,
                timestamp_ms: ts,
            });
            s += 1;
        }
        ensure(tracker.ewma_pressure >= DEFAULT_WARN_THRESHOLD)?;
        ensure(tracker.ewma_pressure < DEFAULT_SHUTDOWN_THRESHOLD)?;

        let plan_opt =
            evaluate_predictive_premigration(&tracker, 3, 4_000_000, 32, 65_536, &peers)?;
        let plan = match plan_opt {
            Some(p) => p,
            None => return Err(PreMigrationError::VerificationFailed),
        };
        ensure(plan.src_node == 2)?;
        ensure(plan.dst_node == 5)?;
        ensure(plan.t_migrate_ms < plan.t_warn_ms)?;

        let pages = [10u32, 11, 12, 13];
        let moved = collect_evacuated_pages(&pages, &plan);
        ensure(moved.len() == 4 && moved[0] == (10, 5))?;
        let huge_t = estimate_migration_time_ms(1u64 << 61, 1_000, 15)?;
        ensure(huge_t == u64::MAX)
    }
}