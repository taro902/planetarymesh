use vstd::prelude::*;

verus! {

pub const EPOCH_MASK: u32 = 0x01FF_FFFF;

pub struct TripleState {
    pub read: u32,
    pub ready: u32,
    pub write: u32,
    pub dirty: bool,
    pub epoch: u32,
}

pub open spec fn triple_valid(s: TripleState) -> bool {
    s.read < 3u32
        && s.ready < 3u32
        && s.write < 3u32
        && s.read != s.ready
        && s.read != s.write
        && s.ready != s.write
        && s.epoch <= EPOCH_MASK
}

pub open spec fn next_ep(ep: u32) -> u32 {
    if ep == EPOCH_MASK { 0u32 } else { (ep + 1) as u32 }
}

pub open spec fn producer_publish(s: TripleState) -> TripleState {
    TripleState {
        read: s.read,
        ready: s.write,
        write: s.ready,
        dirty: true,
        epoch: next_ep(s.epoch),
    }
}

pub open spec fn consumer_acquire(s: TripleState) -> TripleState {
    if !s.dirty {
        s
    } else {
        TripleState {
            read: s.ready,
            ready: s.read,
            write: s.write,
            dirty: false,
            epoch: s.epoch,
        }
    }
}

pub open spec fn consumer_modifies(s: TripleState) -> bool {
    s.dirty
}

pub open spec fn pack_word(s: TripleState) -> u32 {
    let d: u32 = if s.dirty { 1u32 << 6u32 } else { 0u32 };
    s.read | (s.ready << 2u32) | (s.write << 4u32) | d | (s.epoch << 7u32)
}

pub open spec fn unpack_word(raw: u32) -> TripleState {
    TripleState {
        read: raw & 3u32,
        ready: (raw >> 2u32) & 3u32,
        write: (raw >> 4u32) & 3u32,
        dirty: ((raw >> 6u32) & 1u32) != 0u32,
        epoch: (raw >> 7u32) & EPOCH_MASK,
    }
}

pub proof fn lemma_cas_transitions_preserve_disjoint_ownership(s: TripleState)
    requires
        triple_valid(s),
    ensures
        triple_valid(producer_publish(s)),
        triple_valid(consumer_acquire(s)),
        producer_publish(s).read == s.read,
        producer_publish(s).write != s.read,
        consumer_acquire(s).write == s.write,
        consumer_acquire(s).read != s.write,
{
}

pub proof fn lemma_producer_waitfree_bound_at_most_2_cas_attempts(
    s0: TripleState,
    consumer_interfered_attempt1: bool,
)
    requires
        triple_valid(s0),
    ensures
        ({
            let s_after_1 = if consumer_interfered_attempt1 && consumer_modifies(s0) {
                consumer_acquire(s0)
            } else {
                s0
            };
            triple_valid(s_after_1)
                && (consumer_interfered_attempt1 && consumer_modifies(s0)
                    ==> !consumer_modifies(s_after_1))
                && (consumer_interfered_attempt1 && consumer_modifies(s0)
                    ==> consumer_acquire(s_after_1) == s_after_1)
                && triple_valid(producer_publish(s_after_1))
                && producer_publish(s_after_1).dirty
        }),
{
}

pub proof fn lemma_pack_unpack_bijection(s: TripleState)
    requires
        triple_valid(s),
    ensures
        unpack_word(pack_word(s)) == s,
{
    let r: u32 = s.read;
    let m: u32 = s.ready;
    let w: u32 = s.write;
    let ep: u32 = s.epoch;
    let is_dirty: bool = s.dirty;
    let d: u32 = if s.dirty { 1u32 << 6u32 } else { 0u32 };
    let raw: u32 = r | (m << 2u32) | (w << 4u32) | d | (ep << 7u32);
    assert(
        (raw & 3u32) == r
            && ((raw >> 2u32) & 3u32) == m
            && ((raw >> 4u32) & 3u32) == w
            && (((raw >> 6u32) & 1u32) == (if is_dirty { 1u32 } else { 0u32 }))
            && ((raw >> 7u32) & 0x01FF_FFFFu32) == ep
    ) by (bit_vector)
        requires
            r < 3u32,
            m < 3u32,
            w < 3u32,
            ep <= 0x01FF_FFFFu32,
            d == (if is_dirty { 1u32 << 6u32 } else { 0u32 }),
            raw == (r | (m << 2u32) | (w << 4u32) | d | (ep << 7u32)),
    ;
}

pub fn exec_cas_next_publish(cur_raw: u32) -> (next_raw: u32)
    requires
        triple_valid(unpack_word(cur_raw)),
    ensures
        unpack_word(next_raw) == producer_publish(unpack_word(cur_raw)),
        triple_valid(unpack_word(next_raw)),
{
    let r: u32 = cur_raw & 3u32;
    let m: u32 = (cur_raw >> 2u32) & 3u32;
    let w: u32 = (cur_raw >> 4u32) & 3u32;
    let ep: u32 = (cur_raw >> 7u32) & EPOCH_MASK;
    let next_epoch: u32 = (ep + 1u32) & EPOCH_MASK;
    let out: u32 = r | (w << 2u32) | (m << 4u32) | (1u32 << 6u32) | (next_epoch << 7u32);
    proof {
        assert(
            (((ep + 1u32) as u32) & 0x01FF_FFFFu32)
                == (if ep == 0x01FF_FFFFu32 { 0u32 } else { (ep + 1u32) as u32 })
        ) by (bit_vector)
            requires
                ep <= 0x01FF_FFFFu32,
        ;
        lemma_pack_unpack_bijection(TripleState {
            read: r,
            ready: w,
            write: m,
            dirty: true,
            epoch: next_epoch,
        });
    }
    out
}

}