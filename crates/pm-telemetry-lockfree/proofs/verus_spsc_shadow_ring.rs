use vstd::prelude::*;

verus! {

pub spec const SPSC_CAPACITY: int = 4_096;
pub spec const U32_MOD: int = 0x1_0000_0000;

pub struct SpecShadowRing {
    pub head: u32,
    pub tail: u32,
    pub shadow_tail: u32,
    pub shadow_head: u32,
}

pub enum ShadowAction {
    ProducerPush,
    ProducerRefreshShadowTail,
    ConsumerPop,
    ConsumerRefreshShadowHead,
}

pub open spec fn wrap_sub(a: u32, b: u32) -> int {
    if a >= b {
        (a as int) - (b as int)
    } else {
        (a as int) + U32_MOD - (b as int)
    }
}

pub open spec fn wrap_inc(x: u32) -> u32 {
    if x == u32::MAX {
        0u32
    } else {
        (x + 1) as u32
    }
}

pub open spec fn real_occ(s: SpecShadowRing) -> int {
    wrap_sub(s.head, s.tail)
}

pub open spec fn producer_view_occ(s: SpecShadowRing) -> int {
    wrap_sub(s.head, s.shadow_tail)
}

pub open spec fn consumer_view_occ(s: SpecShadowRing) -> int {
    wrap_sub(s.shadow_head, s.tail)
}

pub open spec fn shadow_ring_inv(s: SpecShadowRing) -> bool {
    0 <= real_occ(s) <= SPSC_CAPACITY
        && 0 <= wrap_sub(s.tail, s.shadow_tail) <= SPSC_CAPACITY
        && producer_view_occ(s) == real_occ(s) + wrap_sub(s.tail, s.shadow_tail)
        && producer_view_occ(s) <= SPSC_CAPACITY
        && 0 <= wrap_sub(s.head, s.shadow_head) <= SPSC_CAPACITY
        && real_occ(s) == wrap_sub(s.head, s.shadow_head) + consumer_view_occ(s)
        && consumer_view_occ(s) >= 0
}

pub open spec fn init_shadow_ring() -> SpecShadowRing {
    SpecShadowRing {
        head: 0u32,
        tail: 0u32,
        shadow_tail: 0u32,
        shadow_head: 0u32,
    }
}

pub open spec fn step_shadow_ring(s: SpecShadowRing, act: ShadowAction) -> SpecShadowRing {
    match act {
        ShadowAction::ProducerPush => {
            if producer_view_occ(s) < SPSC_CAPACITY {
                SpecShadowRing {
                    head: wrap_inc(s.head),
                    tail: s.tail,
                    shadow_tail: s.shadow_tail,
                    shadow_head: s.shadow_head,
                }
            } else {
                s
            }
        }
        ShadowAction::ProducerRefreshShadowTail => {
            SpecShadowRing {
                head: s.head,
                tail: s.tail,
                shadow_tail: s.tail,
                shadow_head: s.shadow_head,
            }
        }
        ShadowAction::ConsumerPop => {
            if consumer_view_occ(s) > 0 {
                SpecShadowRing {
                    head: s.head,
                    tail: wrap_inc(s.tail),
                    shadow_tail: s.shadow_tail,
                    shadow_head: s.shadow_head,
                }
            } else {
                s
            }
        }
        ShadowAction::ConsumerRefreshShadowHead => {
            SpecShadowRing {
                head: s.head,
                tail: s.tail,
                shadow_tail: s.shadow_tail,
                shadow_head: s.head,
            }
        }
    }
}

pub open spec fn run_shadow_trace(trace: Seq<ShadowAction>) -> SpecShadowRing
    decreases trace.len()
{
    if trace.len() == 0 {
        init_shadow_ring()
    } else {
        step_shadow_ring(run_shadow_trace(trace.drop_last()), trace.last())
    }
}

pub proof fn lemma_shadow_views_are_conservative(s: SpecShadowRing)
    requires
        shadow_ring_inv(s),
    ensures
        producer_view_occ(s) >= real_occ(s),
        consumer_view_occ(s) <= real_occ(s),
        producer_view_occ(s) < SPSC_CAPACITY ==> real_occ(s) < SPSC_CAPACITY,
        consumer_view_occ(s) > 0 ==> real_occ(s) > 0,
{
}

pub proof fn lemma_push_slot_disjoint_from_unread_tail(s: SpecShadowRing)
    requires
        shadow_ring_inv(s),
        producer_view_occ(s) < SPSC_CAPACITY,
        real_occ(s) > 0,
    ensures
        ((s.head as int) % SPSC_CAPACITY) != ((s.tail as int) % SPSC_CAPACITY),
{
    let d = real_occ(s);
    assert(0 < d < SPSC_CAPACITY);
    assert(U32_MOD % SPSC_CAPACITY == 0);
    if s.head >= s.tail {
        assert((s.head as int) == (s.tail as int) + d);
        assert(((s.head as int) - (s.tail as int)) % SPSC_CAPACITY == d);
    } else {
        assert((s.head as int) + U32_MOD == (s.tail as int) + d);
        assert(((s.head as int) + U32_MOD - (s.tail as int)) % SPSC_CAPACITY == d);
    }
}

pub proof fn lemma_step_preserves_shadow_inv(s: SpecShadowRing, act: ShadowAction)
    requires
        shadow_ring_inv(s),
    ensures
        shadow_ring_inv(step_shadow_ring(s, act)),
{
    match act {
        ShadowAction::ProducerPush => {
            if producer_view_occ(s) < SPSC_CAPACITY {
                let n = step_shadow_ring(s, act);
                assert(real_occ(n) == real_occ(s) + 1);
                assert(producer_view_occ(n) == producer_view_occ(s) + 1);
                assert(wrap_sub(n.head, n.shadow_head) == wrap_sub(s.head, s.shadow_head) + 1);
                assert(shadow_ring_inv(n));
            }
        }
        ShadowAction::ProducerRefreshShadowTail => {
            let n = step_shadow_ring(s, act);
            assert(wrap_sub(n.tail, n.shadow_tail) == 0);
            assert(producer_view_occ(n) == real_occ(n));
        }
        ShadowAction::ConsumerPop => {
            if consumer_view_occ(s) > 0 {
                let n = step_shadow_ring(s, act);
                assert(real_occ(n) == real_occ(s) - 1);
                assert(consumer_view_occ(n) == consumer_view_occ(s) - 1);
                assert(wrap_sub(n.tail, n.shadow_tail) == wrap_sub(s.tail, s.shadow_tail) + 1);
                assert(producer_view_occ(n) == producer_view_occ(s));
                assert(shadow_ring_inv(n));
            }
        }
        ShadowAction::ConsumerRefreshShadowHead => {
            let n = step_shadow_ring(s, act);
            assert(wrap_sub(n.head, n.shadow_head) == 0);
            assert(consumer_view_occ(n) == real_occ(n));
        }
    }
}

pub proof fn lemma_shadow_ring_trace_always_safe(trace: Seq<ShadowAction>)
    ensures
        shadow_ring_inv(run_shadow_trace(trace)),
        ({
            let st = run_shadow_trace(trace);
            (producer_view_occ(st) < SPSC_CAPACITY && real_occ(st) > 0)
                ==> ((st.head as int) % SPSC_CAPACITY != (st.tail as int) % SPSC_CAPACITY)
        }),
    decreases trace.len()
{
    if trace.len() > 0 {
        lemma_shadow_ring_trace_always_safe(trace.drop_last());
        let prev = run_shadow_trace(trace.drop_last());
        lemma_step_preserves_shadow_inv(prev, trace.last());
        let cur = run_shadow_trace(trace);
        if producer_view_occ(cur) < SPSC_CAPACITY && real_occ(cur) > 0 {
            lemma_push_slot_disjoint_from_unread_tail(cur);
        }
    }
}

}