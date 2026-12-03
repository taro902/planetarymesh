use crate::staggered_8group_cow::{
    COW_GROUP_ALIGN_BYTES, COW_GROUP_COUNT, COW_PEAK_RATIO_DENOM, CowError, CowGroupState,
    Staggered8GroupCow,
};

#[kani::proof]
fn proof_staggered_8group_cow_strictly_bounded_by_12_5_percent() {
    let units_per_group: usize = kani::any();
    if !(units_per_group >= 1 && units_per_group <= 65_536) { return; }
    let total_bytes = units_per_group * COW_GROUP_COUNT * COW_GROUP_ALIGN_BYTES;

    let mut cow = match Staggered8GroupCow::try_new(total_bytes) {
        Ok(c) => c,
        Err(_) => {
            kani::assert(false, "8-group aligned total bytes must construct");
            return;
        }
    };

    let g1: usize = kani::any();
    if !(g1 < COW_GROUP_COUNT) { return; }
    let g2: usize = kani::any();
    if !(g2 < COW_GROUP_COUNT) { return; }

    let shadow_bytes = match cow.begin_group_shadow(g1) {
        Ok(b) => b,
        Err(_) => {
            kani::assert(false, "first group shadow copy must succeed");
            return;
        }
    };

    kani::assert(
        shadow_bytes * COW_PEAK_RATIO_DENOM == total_bytes,
        "single active group equals exact 1/8 = 12.5% of parameter bytes",
    );
    kani::assert(
        cow.within_12_5_percent_ceiling(),
        "active and peak CoW memory strictly <= 12.5%",
    );

    let second = cow.begin_group_shadow(g2);
    kani::assert(
        second
            == Err(CowError::ConcurrentGroupActive {
                active_group: g1,
                requested_group: g2,
            }),
        "concurrent second shadow group must always be rejected",
    );
    kani::assert(
        cow.within_12_5_percent_ceiling(),
        "rejected concurrent shadow preserves <= 12.5% ceiling",
    );

    let mut active_count = 0usize;
    let mut i = 0;
    while i < COW_GROUP_COUNT {
        if cow.group_state(i) == Some(CowGroupState::ShadowActive) {
            active_count += 1;
        }
        i += 1;
    }
    kani::assert(active_count == 1, "at most one group holds shadow copy");
}

#[kani::proof]
fn proof_arbitrary_transition_sequence_never_exceeds_12_5_percent() {
    let units_per_group: usize = kani::any();
    if !(units_per_group >= 1 && units_per_group <= 4_096) { return; }
    let total_bytes = units_per_group * COW_GROUP_COUNT * COW_GROUP_ALIGN_BYTES;

    let mut cow = match Staggered8GroupCow::try_new(total_bytes) {
        Ok(c) => c,
        Err(_) => {
            kani::assert(false, "valid shard size");
            return;
        }
    };

    let mut step = 0usize;
    while step < 6 {
        let action: u8 = kani::any();
        if !(action < 3) { return; }
        let g: usize = kani::any();
        if !(g < COW_GROUP_COUNT) { return; }

        match action {
            0 => {
                let _ = cow.begin_group_shadow(g);
            }
            1 => {
                let _ = cow.commit_active_group(g);
            }
            _ => {
                let _ = cow.abort_active_group(g);
            }
        }

        kani::assert(
            cow.active_shadow_bytes() * COW_PEAK_RATIO_DENOM <= total_bytes,
            "active CoW bytes <= 12.5% after every transition",
        );
        kani::assert(
            cow.peak_shadow_bytes() * COW_PEAK_RATIO_DENOM <= total_bytes,
            "peak CoW bytes <= 12.5% after every transition",
        );
        kani::assert(cow.within_12_5_percent_ceiling(), "ceiling invariant holds");
        step += 1;
    }
}

#[kani::proof]
fn proof_full_8group_epoch_commits_cleanly_to_zero_overhead() {
    let units_per_group: usize = kani::any();
    if !(units_per_group >= 1 && units_per_group <= 1_024) { return; }
    let total_bytes = units_per_group * COW_GROUP_COUNT * COW_GROUP_ALIGN_BYTES;

    let mut cow = match Staggered8GroupCow::try_new(total_bytes) {
        Ok(c) => c,
        Err(_) => {
            kani::assert(false, "valid shard size");
            return;
        }
    };

    let mut g = 0usize;
    while g < COW_GROUP_COUNT {
        kani::assert(cow.begin_group_shadow(g).is_ok(), "group shadow opens");
        kani::assert(cow.within_12_5_percent_ceiling(), "peak <= 12.5%");
        let done = match cow.commit_active_group(g) {
            Ok(d) => d,
            Err(_) => {
                kani::assert(false, "active group commits");
                return;
            }
        };
        kani::assert(done == (g + 1 == COW_GROUP_COUNT), "epoch closes on group 7");
        kani::assert(cow.active_shadow_bytes() == 0, "shadow freed immediately on commit");
        g += 1;
    }
    kani::assert(cow.epoch_counter() == 1, "epoch incremented once");
}