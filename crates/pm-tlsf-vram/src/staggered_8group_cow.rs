use crate::tlsf_allocator::TLSF_MIN_BLOCK_BYTES;

pub const COW_GROUP_COUNT: usize = 8;
pub const COW_GROUP_ALIGN_BYTES: usize = TLSF_MIN_BLOCK_BYTES;
pub const COW_PEAK_RATIO_NUM: usize = 1;
pub const COW_PEAK_RATIO_DENOM: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CowError {
    InvalidTotalBytes(usize),
    InvalidGroupIndex(usize),
    ConcurrentGroupActive { active_group: usize, requested_group: usize },
    GroupNotActive(usize),
    GroupAlreadyCommittedInEpoch(usize),
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CowGroupState {
    Clean = 0,
    ShadowActive = 1,
    Committed = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Staggered8GroupCow {
    total_param_bytes: usize,
    group_sizes: [usize; COW_GROUP_COUNT],
    group_states: [CowGroupState; COW_GROUP_COUNT],
    active_shadow_group: Option<usize>,
    active_shadow_bytes: usize,
    peak_shadow_bytes: usize,
    epoch_counter: u64,
}

impl Staggered8GroupCow {
    #[must_use]
    pub const fn try_new(total_param_bytes: usize) -> Result<Self, CowError> {
        let min_aligned_shard = COW_GROUP_COUNT * COW_GROUP_ALIGN_BYTES;
        if total_param_bytes < min_aligned_shard || !total_param_bytes.is_multiple_of(min_aligned_shard) {
            return Err(CowError::InvalidTotalBytes(total_param_bytes));
        }
        let per_group = total_param_bytes / COW_GROUP_COUNT;
        Ok(Self {
            total_param_bytes,
            group_sizes: [per_group; COW_GROUP_COUNT],
            group_states: [CowGroupState::Clean; COW_GROUP_COUNT],
            active_shadow_group: None,
            active_shadow_bytes: 0,
            peak_shadow_bytes: 0,
            epoch_counter: 0,
        })
    }

    #[must_use]
    pub const fn total_param_bytes(&self) -> usize {
        self.total_param_bytes
    }

    #[must_use]
    pub const fn group_size(&self, group_idx: usize) -> Option<usize> {
        if group_idx >= COW_GROUP_COUNT {
            return None;
        }
        Some(self.group_sizes[group_idx])
    }

    #[must_use]
    pub const fn group_state(&self, group_idx: usize) -> Option<CowGroupState> {
        if group_idx >= COW_GROUP_COUNT {
            return None;
        }
        Some(self.group_states[group_idx])
    }

    #[must_use]
    pub const fn active_shadow_group(&self) -> Option<usize> {
        self.active_shadow_group
    }

    #[must_use]
    pub const fn active_shadow_bytes(&self) -> usize {
        self.active_shadow_bytes
    }

    #[must_use]
    pub const fn peak_shadow_bytes(&self) -> usize {
        self.peak_shadow_bytes
    }

    #[must_use]
    pub const fn epoch_counter(&self) -> u64 {
        self.epoch_counter
    }

    #[must_use]
    pub const fn within_12_5_percent_ceiling(&self) -> bool {
        self.active_shadow_bytes.saturating_mul(COW_PEAK_RATIO_DENOM)
            <= self.total_param_bytes.saturating_mul(COW_PEAK_RATIO_NUM)
            && self.peak_shadow_bytes.saturating_mul(COW_PEAK_RATIO_DENOM)
                <= self.total_param_bytes.saturating_mul(COW_PEAK_RATIO_NUM)
    }

    #[must_use]
    pub fn begin_group_shadow(&mut self, group_idx: usize) -> Result<usize, CowError> {
        if group_idx >= COW_GROUP_COUNT {
            return Err(CowError::InvalidGroupIndex(group_idx));
        }
        if let Some(active) = self.active_shadow_group {
            return Err(CowError::ConcurrentGroupActive {
                active_group: active,
                requested_group: group_idx,
            });
        }
        if self.group_states[group_idx] == CowGroupState::Committed {
            return Err(CowError::GroupAlreadyCommittedInEpoch(group_idx));
        }

        let bytes = self.group_sizes[group_idx];
        self.group_states[group_idx] = CowGroupState::ShadowActive;
        self.active_shadow_group = Some(group_idx);
        self.active_shadow_bytes = bytes;
        if bytes > self.peak_shadow_bytes {
            self.peak_shadow_bytes = bytes;
        }
        Ok(bytes)
    }

    #[must_use]
    pub fn commit_active_group(&mut self, group_idx: usize) -> Result<bool, CowError> {
        if group_idx >= COW_GROUP_COUNT {
            return Err(CowError::InvalidGroupIndex(group_idx));
        }
        if self.active_shadow_group != Some(group_idx) {
            return Err(CowError::GroupNotActive(group_idx));
        }

        self.group_states[group_idx] = CowGroupState::Committed;
        self.active_shadow_group = None;
        self.active_shadow_bytes = 0;

        let mut all_committed = true;
        let mut i = 0;
        while i < COW_GROUP_COUNT {
            if self.group_states[i] != CowGroupState::Committed {
                all_committed = false;
                break;
            }
            i += 1;
        }

        if all_committed {
            self.group_states = [CowGroupState::Clean; COW_GROUP_COUNT];
            self.epoch_counter += 1;
            return Ok(true);
        }
        Ok(false)
    }

    #[must_use]
    pub fn abort_active_group(&mut self, group_idx: usize) -> Result<(), CowError> {
        if group_idx >= COW_GROUP_COUNT {
            return Err(CowError::InvalidGroupIndex(group_idx));
        }
        if self.active_shadow_group != Some(group_idx) {
            return Err(CowError::GroupNotActive(group_idx));
        }
        self.group_states[group_idx] = CowGroupState::Clean;
        self.active_shadow_group = None;
        self.active_shadow_bytes = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eight_group_staggered_cycle_never_exceeds_12_5_percent() {
        let total = 64 * 1024 * 1024;
        let Ok(mut cow) = Staggered8GroupCow::try_new(total) else {
            assert_eq!(0, 1);
            return;
        };

        for g in 0..COW_GROUP_COUNT {
            let Ok(shadow_bytes) = cow.begin_group_shadow(g) else {
                assert_eq!(0, 1);
                return;
            };
            assert_eq!(shadow_bytes, 8 * 1024 * 1024);
            assert!(cow.within_12_5_percent_ceiling());
            assert_eq!(
                cow.begin_group_shadow((g + 1) % COW_GROUP_COUNT),
                Err(CowError::ConcurrentGroupActive {
                    active_group: g,
                    requested_group: (g + 1) % COW_GROUP_COUNT,
                })
            );
            let Ok(epoch_done) = cow.commit_active_group(g) else {
                assert_eq!(0, 1);
                return;
            };
            assert_eq!(epoch_done, g + 1 == COW_GROUP_COUNT);
            assert_eq!(cow.active_shadow_bytes(), 0);
        }
        assert_eq!(cow.epoch_counter(), 1);
        assert!(cow.within_12_5_percent_ceiling());
    }
}