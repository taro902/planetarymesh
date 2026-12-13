use crate::temporal_cohort_25pct_selector::{
    COHORT_BUCKET_COUNT, COHORT_MAX_SHARE_DENOM, CohortCandidate, max_seats_per_cohort,
    select_cohort_bounded_committee,
};

#[kani::proof]
#[kani::unwind(10)]
fn proof_no_temporal_cohort_exceeds_25_percent_of_committee() {
    let committee_size: usize = kani::any();
    if !(committee_size >= 4 && committee_size <= 6) { return; }

    let mut candidates = [CohortCandidate {
        peer_id: 0,
        cohort_id: 0,
        asn: 1,
        reputation_q8: 200,
        vrf_ticket_score: 0,
    }; 8];

    let mut i = 0usize;
    while i < 8 {
        let cohort: u8 = kani::any();
        if !((cohort as usize) < 8) { return; }
        candidates[i] = CohortCandidate {
            peer_id: (i + 1) as u64,
            cohort_id: cohort,
            asn: (i + 100) as u32,
            reputation_q8: 200,
            vrf_ticket_score: i as u64,
        };
        i += 1;
    }

    if let Ok(res) = select_cohort_bounded_committee(&candidates, committee_size, true, 179) {
        kani::assert(res.selected_count == committee_size, "exact committee size selected");

        let mut total_seats = 0usize;
        let mut c = 0usize;
        while c < 8 {
            let seats = res.cohort_seat_counts[c] as usize;
            kani::assert(
                seats * COHORT_MAX_SHARE_DENOM <= committee_size,
                "every single temporal cohort strictly <= 25% of committee",
            );
            total_seats += seats;
            c += 1;
        }
        kani::assert(total_seats == committee_size, "seat counts sum to committee_size");
    }
}

#[kani::proof]
#[kani::unwind(12)]
fn proof_100pct_sleeper_cell_cohort_cannot_fill_committee() {
    let committee_size: usize = kani::any();
    if !(committee_size >= 4 && committee_size <= 8) { return; }
    let sleeper_cohort: u8 = kani::any();
    if !((sleeper_cohort as usize) < COHORT_BUCKET_COUNT) { return; }

    let mut sleepers = [CohortCandidate {
        peer_id: 0,
        cohort_id: sleeper_cohort,
        asn: 0,
        reputation_q8: 255,
        vrf_ticket_score: 0,
    }; 10];
    let mut i = 0;
    while i < 10 {
        sleepers[i].peer_id = (i + 1) as u64;
        sleepers[i].asn = (i + 1000) as u32;
        sleepers[i].vrf_ticket_score = i as u64;
        i += 1;
    }

    let result = select_cohort_bounded_committee(&sleepers, committee_size, true, 179);
    kani::assert(
        result.is_err(),
        "single-cohort sleeper cell can never seize a committee of size >= 4",
    );
}

#[kani::proof]
fn proof_max_seats_helper_strictly_obeys_25pct_bound() {
    let q: usize = kani::any();
    if !(q >= 4 && q <= 64) { return; }
    let cap = max_seats_per_cohort(q);
    kani::assert(cap * 4 <= q, "cap <= floor(Q / 4) = 25%");
    kani::assert((cap + 1) * 4 > q, "cap is exact maximum integer <= 25%");
}