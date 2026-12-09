pub const MULTIPATH_MAX_PATHS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StriperError {
    NoHealthyPaths,
    PathTableFull,
    InvalidPathId(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathMetrics {
    pub path_id: u8,
    pub bandwidth_kbps: u32,
    pub rtt_us: u32,
    pub loss_bps: u16,
    pub healthy: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StripedEsiAssignment {
    pub path_id: u8,
    pub esi: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PathSlot {
    active: bool,
    metrics: PathMetrics,
    deficit: u64,
    assigned_count: u64,
}

impl PathSlot {
    const EMPTY: Self = Self {
        active: false,
        metrics: PathMetrics {
            path_id: 0,
            bandwidth_kbps: 0,
            rtt_us: 1,
            loss_bps: 0,
            healthy: false,
        },
        deficit: 0,
        assigned_count: 0,
    };
}

pub struct MultipathEsiStriper {
    paths: [PathSlot; MULTIPATH_MAX_PATHS],
    next_esi: u32,
}

impl MultipathEsiStriper {
    #[must_use]
    pub const fn new(initial_esi: u32) -> Self {
        Self {
            paths: [PathSlot::EMPTY; MULTIPATH_MAX_PATHS],
            next_esi: initial_esi,
        }
    }

    #[must_use]
    pub const fn next_esi(&self) -> u32 {
        self.next_esi
    }

    #[must_use]
    pub fn upsert_path(&mut self, metrics: PathMetrics) -> Result<(), StriperError> {
        let mut i = 0;
        while i < MULTIPATH_MAX_PATHS {
            if self.paths[i].active && self.paths[i].metrics.path_id == metrics.path_id {
                self.paths[i].metrics = metrics;
                return Ok(());
            }
            i += 1;
        }
        let mut j = 0;
        while j < MULTIPATH_MAX_PATHS {
            if !self.paths[j].active {
                self.paths[j] = PathSlot {
                    active: true,
                    metrics,
                    deficit: 0,
                    assigned_count: 0,
                };
                return Ok(());
            }
            j += 1;
        }
        Err(StriperError::PathTableFull)
    }

    pub fn mark_path_health(&mut self, path_id: u8, healthy: bool) -> Result<(), StriperError> {
        let mut i = 0;
        while i < MULTIPATH_MAX_PATHS {
            if self.paths[i].active && self.paths[i].metrics.path_id == path_id {
                self.paths[i].metrics.healthy = healthy;
                return Ok(());
            }
            i += 1;
        }
        Err(StriperError::InvalidPathId(path_id))
    }

    #[must_use]
    fn path_weight(m: PathMetrics) -> u64 {
        let bw = (m.bandwidth_kbps as u64).max(1);
        let survive_bps = 10_000u64.saturating_sub((m.loss_bps as u64).min(9_900));
        let rtt_ms = ((m.rtt_us as u64) / 1_000).max(1);
        ((bw * survive_bps) / (rtt_ms * 100)).max(1)
    }

    #[must_use]
    pub fn assign_next_esi(&mut self) -> Result<StripedEsiAssignment, StriperError> {
        let mut total_weight = 0u64;
        let mut best_idx: Option<usize> = None;

        let mut i = 0;
        while i < MULTIPATH_MAX_PATHS {
            if self.paths[i].active && self.paths[i].metrics.healthy {
                let w = Self::path_weight(self.paths[i].metrics);
                self.paths[i].deficit = self.paths[i].deficit.saturating_add(w);
                total_weight = total_weight.saturating_add(w);
                match best_idx {
                    Some(bi) if self.paths[i].deficit <= self.paths[bi].deficit => {}
                    _ => best_idx = Some(i),
                }
            }
            i += 1;
        }

        let Some(chosen) = best_idx else {
            return Err(StriperError::NoHealthyPaths);
        };

        self.paths[chosen].deficit = self.paths[chosen].deficit.saturating_sub(total_weight);
        self.paths[chosen].assigned_count += 1;
        let esi = self.next_esi;
        self.next_esi = self.next_esi.wrapping_add(1);

        Ok(StripedEsiAssignment {
            path_id: self.paths[chosen].metrics.path_id,
            esi,
        })
    }

    #[must_use]
    pub fn assigned_count_for(&self, path_id: u8) -> u64 {
        let mut i = 0;
        while i < MULTIPATH_MAX_PATHS {
            if self.paths[i].active && self.paths[i].metrics.path_id == path_id {
                return self.paths[i].assigned_count;
            }
            i += 1;
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multipath_striper_assigns_unique_esis_proportionally() {
        let mut striper = MultipathEsiStriper::new(0);
        assert_eq!(
            striper.upsert_path(PathMetrics {
                path_id: 1,
                bandwidth_kbps: 100_000,
                rtt_us: 20_000,
                loss_bps: 10,
                healthy: true,
            }),
            Ok(())
        );
        assert_eq!(
            striper.upsert_path(PathMetrics {
                path_id: 2,
                bandwidth_kbps: 25_000,
                rtt_us: 20_000,
                loss_bps: 10,
                healthy: true,
            }),
            Ok(())
        );

        for expected_esi in 0..100u32 {
            let Ok(assign) = striper.assign_next_esi() else {
                assert_eq!(0, 1);
                return;
            };
            assert_eq!(assign.esi, expected_esi);
        }
        assert!(striper.assigned_count_for(1) > striper.assigned_count_for(2) * 3);
    }
}