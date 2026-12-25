pub const ARC_MAX_ENTRIES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArcError {
    ZeroCapacity,
    EntryTooLargeForBudget { bytes: u64, budget: u64 },
    AllEntriesPinned,
    DirectoryFull,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArcListKind {
    Empty = 0,
    T1Recent = 1,
    T2Frequent = 2,
    B1GhostRecent = 3,
    B2GhostFrequent = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArcCacheEntry {
    pub chunk_id: u64,
    pub byte_len: u64,
    pub recompute_cost_us: u32,
    pub last_touch_tick: u64,
    pub access_count: u32,
    pub pinned: bool,
    pub list: ArcListKind,
}

impl ArcCacheEntry {
    const EMPTY: Self = Self {
        chunk_id: 0,
        byte_len: 0,
        recompute_cost_us: 0,
        last_touch_tick: 0,
        access_count: 0,
        pinned: false,
        list: ArcListKind::Empty,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArcStats {
    pub resident_bytes: u64,
    pub budget_bytes: u64,
    pub target_t1_bytes: u64,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub t1_count: usize,
    pub t2_count: usize,
}

pub struct ArcValueEvictor {
    entries: [ArcCacheEntry; ARC_MAX_ENTRIES],
    budget_bytes: u64,
    target_t1_bytes: u64,
    resident_t1_bytes: u64,
    resident_t2_bytes: u64,
    tick: u64,
    hits: u64,
    misses: u64,
    evictions: u64,
}

impl ArcValueEvictor {
    #[must_use]
    pub const fn try_new(budget_bytes: u64) -> Result<Self, ArcError> {
        if budget_bytes == 0 {
            return Err(ArcError::ZeroCapacity);
        }
        Ok(Self {
            entries: [ArcCacheEntry::EMPTY; ARC_MAX_ENTRIES],
            budget_bytes,
            target_t1_bytes: budget_bytes / 2,
            resident_t1_bytes: 0,
            resident_t2_bytes: 0,
            tick: 0,
            hits: 0,
            misses: 0,
            evictions: 0,
        })
    }

    #[must_use]
    pub fn stats(&self) -> ArcStats {
        let mut t1_count = 0usize;
        let mut t2_count = 0usize;
        let mut i = 0;
        while i < ARC_MAX_ENTRIES {
            match self.entries[i].list {
                ArcListKind::T1Recent => t1_count += 1,
                ArcListKind::T2Frequent => t2_count += 1,
                _ => {}
            }
            i += 1;
        }
        ArcStats {
            resident_bytes: self.resident_t1_bytes + self.resident_t2_bytes,
            budget_bytes: self.budget_bytes,
            target_t1_bytes: self.target_t1_bytes,
            hits: self.hits,
            misses: self.misses,
            evictions: self.evictions,
            t1_count,
            t2_count,
        }
    }

    fn find_slot(&self, chunk_id: u64) -> Option<usize> {
        let mut i = 0;
        while i < ARC_MAX_ENTRIES {
            if self.entries[i].list != ArcListKind::Empty && self.entries[i].chunk_id == chunk_id {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    fn find_free_or_oldest_ghost(&self) -> Option<usize> {
        let mut oldest_ghost: Option<(usize, u64)> = None;
        let mut i = 0;
        while i < ARC_MAX_ENTRIES {
            match self.entries[i].list {
                ArcListKind::Empty => return Some(i),
                ArcListKind::B1GhostRecent | ArcListKind::B2GhostFrequent => {
                    let t = self.entries[i].last_touch_tick;
                    match oldest_ghost {
                        Some((_, old_t)) if t >= old_t => {}
                        _ => oldest_ghost = Some((i, t)),
                    }
                }
                _ => {}
            }
            i += 1;
        }
        oldest_ghost.map(|(idx, _)| idx)
    }

    fn count_list(&self, kind: ArcListKind) -> u64 {
        let mut n = 0u64;
        let mut i = 0;
        while i < ARC_MAX_ENTRIES {
            if self.entries[i].list == kind {
                n += 1;
            }
            i += 1;
        }
        n
    }

    fn pick_victim_in_list(&self, preferred: ArcListKind) -> Option<usize> {
        let mut best: Option<(usize, u128)> = None;
        let mut i = 0;
        while i < ARC_MAX_ENTRIES {
            let e = self.entries[i];
            if e.list == preferred && !e.pinned {
                let age = self.tick.saturating_sub(e.last_touch_tick).saturating_add(1);
                let value_num = (e.recompute_cost_us as u128).saturating_add(1)
                    * (e.access_count as u128).saturating_add(1);
                let byte_den = (e.byte_len as u128).saturating_add(1);
                let score = (value_num.saturating_mul(1_000_000)) / (byte_den.saturating_mul(age as u128));
                match best {
                    Some((_, best_score)) if score >= best_score => {}
                    _ => best = Some((i, score)),
                }
            }
            i += 1;
        }
        best.map(|(idx, _)| idx)
    }

    #[must_use]
    pub fn evict_one(&mut self, incoming_from_b2: bool) -> Result<u64, ArcError> {
        let prefer_t1 = self.resident_t1_bytes > 0
            && (self.resident_t1_bytes > self.target_t1_bytes
                || (incoming_from_b2 && self.resident_t1_bytes == self.target_t1_bytes));

        let victim_idx = if prefer_t1 {
            match self.pick_victim_in_list(ArcListKind::T1Recent) {
                Some(idx) => idx,
                None => match self.pick_victim_in_list(ArcListKind::T2Frequent) {
                    Some(idx) => idx,
                    None => return Err(ArcError::AllEntriesPinned),
                },
            }
        } else {
            match self.pick_victim_in_list(ArcListKind::T2Frequent) {
                Some(idx) => idx,
                None => match self.pick_victim_in_list(ArcListKind::T1Recent) {
                    Some(idx) => idx,
                    None => return Err(ArcError::AllEntriesPinned),
                },
            }
        };

        let chunk_id = self.entries[victim_idx].chunk_id;
        let bytes = self.entries[victim_idx].byte_len;
        if self.entries[victim_idx].list == ArcListKind::T1Recent {
            self.resident_t1_bytes = self.resident_t1_bytes.saturating_sub(bytes);
            self.entries[victim_idx].list = ArcListKind::B1GhostRecent;
        } else {
            self.resident_t2_bytes = self.resident_t2_bytes.saturating_sub(bytes);
            self.entries[victim_idx].list = ArcListKind::B2GhostFrequent;
        }
        self.evictions += 1;
        Ok(chunk_id)
    }

    #[must_use]
    pub fn set_pinned(&mut self, chunk_id: u64, pinned: bool) -> bool {
        if let Some(idx) = self.find_slot(chunk_id) {
            self.entries[idx].pinned = pinned;
            return true;
        }
        false
    }

    #[must_use]
    pub fn access_or_insert(
        &mut self,
        chunk_id: u64,
        byte_len: u64,
        recompute_cost_us: u32,
        pinned: bool,
    ) -> Result<bool, ArcError> {
        if byte_len > self.budget_bytes {
            return Err(ArcError::EntryTooLargeForBudget {
                bytes: byte_len,
                budget: self.budget_bytes,
            });
        }
        self.tick += 1;

        if let Some(idx) = self.find_slot(chunk_id) {
            match self.entries[idx].list {
                ArcListKind::T1Recent => {
                    let b = self.entries[idx].byte_len;
                    self.resident_t1_bytes = self.resident_t1_bytes.saturating_sub(b);
                    self.resident_t2_bytes = self.resident_t2_bytes.saturating_add(b);
                    self.entries[idx].list = ArcListKind::T2Frequent;
                    self.entries[idx].last_touch_tick = self.tick;
                    self.entries[idx].access_count = self.entries[idx].access_count.saturating_add(1);
                    self.entries[idx].pinned = pinned;
                    self.hits += 1;
                    return Ok(true);
                }
                ArcListKind::T2Frequent => {
                    self.entries[idx].last_touch_tick = self.tick;
                    self.entries[idx].access_count = self.entries[idx].access_count.saturating_add(1);
                    self.entries[idx].pinned = pinned;
                    self.hits += 1;
                    return Ok(true);
                }
                ArcListKind::B1GhostRecent => {
                    self.misses += 1;
                    let b1 = self.count_list(ArcListKind::B1GhostRecent).max(1);
                    let b2 = self.count_list(ArcListKind::B2GhostFrequent);
                    let step = if b1 >= b2 {
                        byte_len
                    } else {
                        byte_len.saturating_mul(b2 / b1)
                    };
                    self.target_t1_bytes = self.target_t1_bytes.saturating_add(step).min(self.budget_bytes);
                    while (self.resident_t1_bytes as u128)
                        + (self.resident_t2_bytes as u128)
                        + (byte_len as u128)
                        > (self.budget_bytes as u128)
                    {
                        let _ = self.evict_one(false)?;
                    }
                    self.entries[idx] = ArcCacheEntry {
                        chunk_id,
                        byte_len,
                        recompute_cost_us,
                        last_touch_tick: self.tick,
                        access_count: self.entries[idx].access_count.saturating_add(1),
                        pinned,
                        list: ArcListKind::T2Frequent,
                    };
                    self.resident_t2_bytes = self.resident_t2_bytes.saturating_add(byte_len);
                    return Ok(false);
                }
                ArcListKind::B2GhostFrequent => {
                    self.misses += 1;
                    let b1 = self.count_list(ArcListKind::B1GhostRecent);
                    let b2 = self.count_list(ArcListKind::B2GhostFrequent).max(1);
                    let step = if b2 >= b1 {
                        byte_len
                    } else {
                        byte_len.saturating_mul(b1 / b2)
                    };
                    self.target_t1_bytes = self.target_t1_bytes.saturating_sub(step);
                    while (self.resident_t1_bytes as u128)
                        + (self.resident_t2_bytes as u128)
                        + (byte_len as u128)
                        > (self.budget_bytes as u128)
                    {
                        let _ = self.evict_one(true)?;
                    }
                    self.entries[idx] = ArcCacheEntry {
                        chunk_id,
                        byte_len,
                        recompute_cost_us,
                        last_touch_tick: self.tick,
                        access_count: self.entries[idx].access_count.saturating_add(1),
                        pinned,
                        list: ArcListKind::T2Frequent,
                    };
                    self.resident_t2_bytes = self.resident_t2_bytes.saturating_add(byte_len);
                    return Ok(false);
                }
                ArcListKind::Empty => {}
            }
        }

        self.misses += 1;
        while (self.resident_t1_bytes as u128)
            + (self.resident_t2_bytes as u128)
            + (byte_len as u128)
            > (self.budget_bytes as u128)
        {
            let _ = self.evict_one(false)?;
        }
        let Some(slot) = self.find_free_or_oldest_ghost() else {
            return Err(ArcError::DirectoryFull);
        };
        self.entries[slot] = ArcCacheEntry {
            chunk_id,
            byte_len,
            recompute_cost_us,
            last_touch_tick: self.tick,
            access_count: 1,
            pinned,
            list: ArcListKind::T1Recent,
        };
        self.resident_t1_bytes = self.resident_t1_bytes.saturating_add(byte_len);
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_evictor_protects_pinned_and_high_value_chunks() {
        let Ok(mut arc) = ArcValueEvictor::try_new(3 * 286_720) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(arc.access_or_insert(1, 286_720, 50_000, true), Ok(false));
        assert_eq!(arc.access_or_insert(2, 286_720, 100, false), Ok(false));
        assert_eq!(arc.access_or_insert(3, 286_720, 20_000, false), Ok(false));
        assert_eq!(arc.access_or_insert(3, 286_720, 20_000, false), Ok(true));
        assert_eq!(arc.access_or_insert(4, 286_720, 5_000, false), Ok(false));

        let st = arc.stats();
        assert_eq!(st.evictions, 1);
        assert_eq!(st.resident_bytes, 3 * 286_720);
        assert_eq!(st.hits, 1);
    }
}