pub const COHORT_BUCKET_COUNT: usize = 32;
pub const COHORT_MAX_SHARE_DENOM: usize = 4;
pub const COMMITTEE_MAX_SIZE: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CohortSelectionError {
    InvalidCommitteeSize(usize),
    InsufficientDiverseCandidates { selected: usize, required: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CohortCandidate {
    pub peer_id: u64,
    pub cohort_id: u8,
    pub asn: u32,
    pub reputation_q8: u8,
    pub vrf_ticket_score: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CohortSelectionResult {
    pub selected_peer_ids: [u64; COMMITTEE_MAX_SIZE],
    pub selected_count: usize,
    pub cohort_seat_counts: [u8; COHORT_BUCKET_COUNT],
}

#[must_use]
pub const fn max_seats_per_cohort(committee_size: usize) -> usize {
    if committee_size < COHORT_MAX_SHARE_DENOM {
        1
    } else {
        committee_size / COHORT_MAX_SHARE_DENOM
    }
}

#[must_use]
pub fn select_cohort_bounded_committee(
    candidates: &[CohortCandidate],
    committee_size: usize,
    enforce_unique_asn: bool,
    min_reputation_q8: u8,
) -> Result<CohortSelectionResult, CohortSelectionError> {
    if committee_size == 0 || committee_size > COMMITTEE_MAX_SIZE {
        return Err(CohortSelectionError::InvalidCommitteeSize(committee_size));
    }

    let cap_per_cohort = max_seats_per_cohort(committee_size);
    let mut selected_ids = [0u64; COMMITTEE_MAX_SIZE];
    let mut selected_asns = [0u32; COMMITTEE_MAX_SIZE];
    let mut cohort_counts = [0u8; COHORT_BUCKET_COUNT];
    let mut used_cand = [false; 256];
    let cand_limit = candidates.len().min(256);
    let mut selected = 0usize;

    while selected < committee_size {
        let mut best_idx: Option<usize> = None;
        let mut best_score = u64::MAX;

        let mut i = 0;
        while i < cand_limit {
            if !used_cand[i] {
                let c = candidates[i];
                let cohort = (c.cohort_id as usize) % COHORT_BUCKET_COUNT;
                let rep_ok = c.reputation_q8 >= min_reputation_q8;
                let cohort_ok = (cohort_counts[cohort] as usize) < cap_per_cohort;
                let dup_peer = contains_u64(&selected_ids[..selected], c.peer_id);
                let dup_asn = enforce_unique_asn
                    && c.asn != 0
                    && contains_u32(&selected_asns[..selected], c.asn);

                if rep_ok && cohort_ok && !dup_peer && !dup_asn && c.vrf_ticket_score < best_score {
                    best_score = c.vrf_ticket_score;
                    best_idx = Some(i);
                }
            }
            i += 1;
        }

        let Some(chosen) = best_idx else {
            return Err(CohortSelectionError::InsufficientDiverseCandidates {
                selected,
                required: committee_size,
            });
        };

        let c = candidates[chosen];
        let cohort = (c.cohort_id as usize) % COHORT_BUCKET_COUNT;
        used_cand[chosen] = true;
        selected_ids[selected] = c.peer_id;
        selected_asns[selected] = c.asn;
        cohort_counts[cohort] += 1;
        selected += 1;
    }

    Ok(CohortSelectionResult {
        selected_peer_ids: selected_ids,
        selected_count: selected,
        cohort_seat_counts: cohort_counts,
    })
}

#[must_use]
fn contains_u64(slice: &[u64], needle: u64) -> bool {
    let mut i = 0;
    while i < slice.len() {
        if slice[i] == needle {
            return true;
        }
        i += 1;
    }
    false
}

#[must_use]
fn contains_u32(slice: &[u32], needle: u32) -> bool {
    let mut i = 0;
    while i < slice.len() {
        if slice[i] == needle {
            return true;
        }
        i += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sleeper_cell_cohort_strictly_capped_at_25_percent() {
        let mut cands = [CohortCandidate {
            peer_id: 0,
            cohort_id: 0,
            asn: 1,
            reputation_q8: 200,
            vrf_ticket_score: 0,
        }; 24];
        for i in 0..12usize {
            cands[i] = CohortCandidate {
                peer_id: (i + 1) as u64,
                cohort_id: 0,
                asn: (i + 100) as u32,
                reputation_q8: 210,
                vrf_ticket_score: i as u64,
            };
        }
        for i in 12..24usize {
            cands[i] = CohortCandidate {
                peer_id: (i + 1) as u64,
                cohort_id: ((i - 12) % 3 + 1) as u8,
                asn: (i + 200) as u32,
                reputation_q8: 200,
                vrf_ticket_score: (i + 100) as u64,
            };
        }

        let Ok(res) = select_cohort_bounded_committee(&cands, 12, true, 179) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(res.selected_count, 12);
        for &cnt in &res.cohort_seat_counts {
            assert!((cnt as usize) * 4 <= 12);
        }
        assert_eq!(res.cohort_seat_counts[0], 3);
    }
}