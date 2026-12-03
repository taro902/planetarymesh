use vstd::prelude::*;

verus! {

pub const SAB_TOTAL_BYTES: usize = 5_115_904;
pub const SAB_CONTROL_PAGE_BYTES: usize = 4_096;
pub const SAB_CACHE_LINE_BYTES: usize = 128;
pub const SAB_CL0_CL8_END: usize = 1_152;
pub const SAB_CL9_START: usize = 1_152;
pub const SAB_CL10_START: usize = 1_280;
pub const SAB_CL11_START: usize = 1_408;
pub const SAB_CL12_START: usize = 1_536;
pub const SAB_CL13_START: usize = 1_664;
pub const SAB_SPSC_START: usize = 4_096;
pub const SAB_SPSC_END: usize = 135_168;

pub const INDIRECT_QUEUE_CAP: u32 = 256;
pub const INDIRECT_QUEUE_MASK: u32 = 255;
pub const MAX_WG_PER_DIM: u32 = 65_535;

pub open spec fn ranges_disjoint(a_start: int, a_end: int, b_start: int, b_end: int) -> bool {
    a_start <= a_end && b_start <= b_end && (a_end <= b_start || b_end <= a_start)
}

pub open spec fn cache_line_aligned(offset: int) -> bool {
    offset >= 0 && (offset % 128) == 0
}

pub open spec fn word_in_cache_line(word_idx: int, cl_index: int) -> bool {
    let base = cl_index * 32;
    base <= word_idx && word_idx < base + 32
}

pub open spec fn queue_wf(head: u32, tail: u32) -> bool {
    head <= tail && (tail - head) <= INDIRECT_QUEUE_CAP
}

proof fn proof_sab_cl9_cl12_exact_layout_and_disjoint()
    ensures
        cache_line_aligned(SAB_CL9_START as int),
        cache_line_aligned(SAB_CL10_START as int),
        cache_line_aligned(SAB_CL11_START as int),
        cache_line_aligned(SAB_CL12_START as int),
        cache_line_aligned(SAB_CL13_START as int),
        ranges_disjoint(0, SAB_CL0_CL8_END as int, SAB_CL9_START as int, SAB_CL13_START as int),
        ranges_disjoint(SAB_CL9_START as int, SAB_CL10_START as int, SAB_CL10_START as int, SAB_CL11_START as int),
        ranges_disjoint(SAB_CL10_START as int, SAB_CL11_START as int, SAB_CL11_START as int, SAB_CL12_START as int),
        ranges_disjoint(SAB_CL11_START as int, SAB_CL12_START as int, SAB_CL12_START as int, SAB_CL13_START as int),
        ranges_disjoint(SAB_CL9_START as int, SAB_CL13_START as int, SAB_CL13_START as int, SAB_CONTROL_PAGE_BYTES as int),
        ranges_disjoint(0, SAB_CONTROL_PAGE_BYTES as int, SAB_SPSC_START as int, SAB_SPSC_END as int),
        (SAB_CONTROL_PAGE_BYTES as int) - (SAB_CL13_START as int) == 2_432,
        (SAB_SPSC_END as int) <= (SAB_TOTAL_BYTES as int),
{
}

proof fn proof_sab_cl9_cl12_no_false_sharing()
    ensures
        word_in_cache_line(288, 9) && word_in_cache_line(298, 9),
        word_in_cache_line(320, 10) && word_in_cache_line(327, 10),
        word_in_cache_line(352, 11) && word_in_cache_line(360, 11),
        word_in_cache_line(384, 12) && word_in_cache_line(395, 12),
        298 < 320 && 327 < 352 && 360 < 384 && 395 < 416,
{
}

proof fn lemma_mask_255_lt_256(x: u32)
    ensures
        (x & INDIRECT_QUEUE_MASK) < INDIRECT_QUEUE_CAP,
{
    assert((x & 255u32) < 256u32) by (bit_vector);
}

pub fn enqueue_indirect_verified(head: u32, tail: u32) -> (res: Option<(u32, u32)>)
    requires
        queue_wf(head, tail),
        tail < u32::MAX,
    ensures
        match res {
            Some((slot, new_tail)) =>
                slot < INDIRECT_QUEUE_CAP
                && queue_wf(head, new_tail)
                && (new_tail - head) == (tail - head) + 1,
            None => (tail - head) == INDIRECT_QUEUE_CAP,
        },
{
    if tail - head >= INDIRECT_QUEUE_CAP {
        None
    } else {
        proof {
            lemma_mask_255_lt_256(tail);
        }
        let slot = tail & INDIRECT_QUEUE_MASK;
        let new_tail = tail + 1;
        Some((slot, new_tail))
    }
}

pub fn gpu_claim_indirect_verified(head: u32, tail: u32) -> (res: Option<(u32, u32)>)
    requires
        queue_wf(head, tail),
    ensures
        match res {
            Some((slot, new_head)) =>
                slot < INDIRECT_QUEUE_CAP
                && queue_wf(new_head, tail)
                && (tail - new_head) + 1 == (tail - head),
            None => head == tail,
        },
{
    if head == tail {
        None
    } else {
        proof {
            lemma_mask_255_lt_256(head);
        }
        let slot = head & INDIRECT_QUEUE_MASK;
        let new_head = head + 1;
        Some((slot, new_head))
    }
}

pub fn compute_indirect_dispatch_x(head: u32, tail: u32) -> (wg_x: u32)
    requires
        queue_wf(head, tail),
    ensures
        wg_x <= MAX_WG_PER_DIM,
        wg_x <= INDIRECT_QUEUE_CAP,
        wg_x == tail - head,
{
    let pending = tail - head;
    if pending > MAX_WG_PER_DIM {
        MAX_WG_PER_DIM
    } else {
        pending
    }
}

pub fn validate_vram_slice_u32(offset: u32, len: u32, arena_len: u32) -> (ok: bool)
    ensures
        ok <==> ((offset as nat) + (len as nat) <= (arena_len as nat) && (offset & 3u32) == 0u32),
{
    if (offset & 3u32) != 0u32 {
        return false;
    }
    if offset > arena_len {
        return false;
    }
    len <= arena_len - offset
}

}

fn main() {}