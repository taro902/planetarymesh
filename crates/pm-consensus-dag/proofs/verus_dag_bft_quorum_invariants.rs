use vstd::prelude::*;

verus! {

pub open spec fn popcount(bm: Seq<bool>) -> nat
    decreases bm.len(),
{
    if bm.len() == 0 {
        0nat
    } else {
        let last = if bm[bm.len() - 1] { 1nat } else { 0nat };
        popcount(bm.drop_last()) + last
    }
}

pub open spec fn overlap_count(q1: Seq<bool>, q2: Seq<bool>) -> nat
    decreases q1.len(),
{
    if q1.len() == 0 || q2.len() == 0 {
        0nat
    } else {
        let last = if q1[q1.len() - 1] && q2[q2.len() - 1] { 1nat } else { 0nat };
        overlap_count(q1.drop_last(), q2.drop_last()) + last
    }
}

pub open spec fn honest_overlap_count(q1: Seq<bool>, q2: Seq<bool>, byz: Seq<bool>) -> nat
    decreases q1.len(),
{
    if q1.len() == 0 || q2.len() == 0 || byz.len() == 0 {
        0nat
    } else {
        let last = if q1[q1.len() - 1] && q2[q2.len() - 1] && !byz[byz.len() - 1] {
            1nat
        } else {
            0nat
        };
        honest_overlap_count(q1.drop_last(), q2.drop_last(), byz.drop_last()) + last
    }
}

pub proof fn lemma_overlap_pigeonhole(q1: Seq<bool>, q2: Seq<bool>)
    requires
        q1.len() == q2.len(),
    ensures
        popcount(q1) + popcount(q2) <= q1.len() + overlap_count(q1, q2),
    decreases q1.len(),
{
    if q1.len() > 0 {
        lemma_overlap_pigeonhole(q1.drop_last(), q2.drop_last());
    }
}

pub proof fn lemma_honest_overlap_lower_bound(q1: Seq<bool>, q2: Seq<bool>, byz: Seq<bool>)
    requires
        q1.len() == q2.len(),
        q2.len() == byz.len(),
    ensures
        overlap_count(q1, q2) <= popcount(byz) + honest_overlap_count(q1, q2, byz),
    decreases q1.len(),
{
    if q1.len() > 0 {
        lemma_honest_overlap_lower_bound(q1.drop_last(), q2.drop_last(), byz.drop_last());
    }
}

pub proof fn lemma_quorum_intersection_has_honest_member(
    q1: Seq<bool>,
    q2: Seq<bool>,
    byz: Seq<bool>,
    f: nat,
)
    requires
        q1.len() == q2.len(),
        q2.len() == byz.len(),
        q1.len() <= 3 * f + 1,
        popcount(q1) >= 2 * f + 1,
        popcount(q2) >= 2 * f + 1,
        popcount(byz) <= f,
    ensures
        overlap_count(q1, q2) >= f + 1,
        honest_overlap_count(q1, q2, byz) >= 1,
{
    lemma_overlap_pigeonhole(q1, q2);
    lemma_honest_overlap_lower_bound(q1, q2, byz);
}

pub proof fn lemma_committed_wave_strictly_monotonic(prev_wave: nat, next_wave: nat)
    requires
        next_wave == prev_wave + 1,
    ensures
        prev_wave < next_wave,
        next_wave * 2 > prev_wave * 2,
{
}

}