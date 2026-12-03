use vstd::prelude::*;

verus! {

pub const CACHE_LINE_BYTES: u32 = 128;
pub const SAB_PAGE_SIZE: u32 = 4_096;
pub const SAB_TOTAL_PAGES: u32 = 1_249;
pub const SAB_TOTAL_BYTES: u32 = 5_115_904;

pub const SAB_CONTROL_OFFSET: u32 = 0;
pub const SAB_CONTROL_SIZE: u32 = 4_096;

pub const CTRL_CL0_OFFSET: u32 = 0;
pub const CTRL_CL1_OFFSET: u32 = 128;
pub const CTRL_CL2_OFFSET: u32 = 256;
pub const CTRL_CL3_OFFSET: u32 = 384;
pub const CTRL_CL4_OFFSET: u32 = 512;

pub const SAB_SPSC_RING_OFFSET: u32 = 4_096;
pub const SAB_SPSC_CAPACITY: u32 = 4_096;
pub const SAB_SPSC_MASK: u32 = 4_095;
pub const SAB_SPSC_RECORD_SIZE: u32 = 32;
pub const SAB_SPSC_RING_SIZE: u32 = 131_072;

pub const SAB_FLIGHT_RECORDER_OFFSET: u32 = 135_168;
pub const SAB_FLIGHT_RECORDER_SIZE: u32 = 1_048_576;

pub const SAB_PLANE_MAX_NODES: u32 = 65_536;
pub const SAB_PLANE_NODE_RECORD_SIZE: u32 = 16;
pub const SAB_PLANE_NODES_SIZE: u32 = 1_048_576;
pub const SAB_PLANE_MAX_ARCS: u32 = 16_384;
pub const SAB_PLANE_ARC_RECORD_SIZE: u32 = 16;
pub const SAB_PLANE_ARCS_OFFSET_IN_PLANE: u32 = 1_048_576;
pub const SAB_PLANE_ARCS_SIZE: u32 = 262_144;
pub const SAB_PLANE_SIZE: u32 = 1_310_720;

pub const SAB_PLANE0_OFFSET: u32 = 1_183_744;
pub const SAB_PLANE1_OFFSET: u32 = 2_494_464;
pub const SAB_PLANE2_OFFSET: u32 = 3_805_184;

pub const PLANE_EPOCH_MASK: u32 = 0x01FF_FFFF;

pub struct ByteRange {
    pub start: int,
    pub len: int,
}

pub open spec fn range_end(r: ByteRange) -> int {
    r.start + r.len
}

pub open spec fn range_valid(r: ByteRange) -> bool {
    r.start >= 0 && r.len > 0 && range_end(r) <= SAB_TOTAL_BYTES as int
}

pub open spec fn ranges_disjoint(a: ByteRange, b: ByteRange) -> bool {
    range_end(a) <= b.start || range_end(b) <= a.start
}

pub open spec fn range_contains(outer: ByteRange, inner: ByteRange) -> bool {
    outer.start <= inner.start && range_end(inner) <= range_end(outer)
}

pub open spec fn region_control() -> ByteRange {
    ByteRange { start: SAB_CONTROL_OFFSET as int, len: SAB_CONTROL_SIZE as int }
}

pub open spec fn region_spsc() -> ByteRange {
    ByteRange { start: SAB_SPSC_RING_OFFSET as int, len: SAB_SPSC_RING_SIZE as int }
}

pub open spec fn region_flight_recorder() -> ByteRange {
    ByteRange { start: SAB_FLIGHT_RECORDER_OFFSET as int, len: SAB_FLIGHT_RECORDER_SIZE as int }
}

pub open spec fn plane_byte_offset(plane: u32) -> int {
    if plane == 0 {
        SAB_PLANE0_OFFSET as int
    } else if plane == 1 {
        SAB_PLANE1_OFFSET as int
    } else {
        SAB_PLANE2_OFFSET as int
    }
}

pub open spec fn region_plane(plane: u32) -> ByteRange {
    ByteRange { start: plane_byte_offset(plane), len: SAB_PLANE_SIZE as int }
}

pub open spec fn region_plane_node(plane: u32, node_idx: int) -> ByteRange {
    ByteRange {
        start: plane_byte_offset(plane) + node_idx * (SAB_PLANE_NODE_RECORD_SIZE as int),
        len: SAB_PLANE_NODE_RECORD_SIZE as int,
    }
}

pub open spec fn region_plane_arc(plane: u32, arc_idx: int) -> ByteRange {
    ByteRange {
        start: plane_byte_offset(plane)
            + (SAB_PLANE_ARCS_OFFSET_IN_PLANE as int)
            + arc_idx * (SAB_PLANE_ARC_RECORD_SIZE as int),
        len: SAB_PLANE_ARC_RECORD_SIZE as int,
    }
}

pub open spec fn cache_line_of(offset: int) -> int {
    offset / (CACHE_LINE_BYTES as int)
}

pub struct SpecPlaneState {
    pub read: u32,
    pub ready: u32,
    pub write: u32,
    pub dirty: bool,
    pub epoch: u32,
}

pub enum PlaneAction {
    Publish,
    Acquire,
}

pub open spec fn plane_state_valid(s: SpecPlaneState) -> bool {
    s.read < 3
        && s.ready < 3
        && s.write < 3
        && s.read != s.ready
        && s.read != s.write
        && s.ready != s.write
        && s.epoch <= PLANE_EPOCH_MASK
}

pub open spec fn init_plane_state() -> SpecPlaneState {
    SpecPlaneState {
        read: 0,
        ready: 1,
        write: 2,
        dirty: false,
        epoch: 0,
    }
}

pub open spec fn next_epoch_spec(ep: u32) -> u32 {
    if ep == PLANE_EPOCH_MASK {
        0u32
    } else {
        (ep + 1) as u32
    }
}

pub open spec fn publish_step(s: SpecPlaneState) -> SpecPlaneState {
    SpecPlaneState {
        read: s.read,
        ready: s.write,
        write: s.ready,
        dirty: true,
        epoch: next_epoch_spec(s.epoch),
    }
}

pub open spec fn acquire_step(s: SpecPlaneState) -> SpecPlaneState {
    if !s.dirty {
        s
    } else {
        SpecPlaneState {
            read: s.ready,
            ready: s.read,
            write: s.write,
            dirty: false,
            epoch: s.epoch,
        }
    }
}

pub open spec fn apply_plane_action(s: SpecPlaneState, act: PlaneAction) -> SpecPlaneState {
    match act {
        PlaneAction::Publish => publish_step(s),
        PlaneAction::Acquire => acquire_step(s),
    }
}

pub open spec fn run_plane_trace(init: SpecPlaneState, trace: Seq<PlaneAction>) -> SpecPlaneState
    decreases trace.len()
{
    if trace.len() == 0 {
        init
    } else {
        apply_plane_action(run_plane_trace(init, trace.drop_last()), trace.last())
    }
}

pub open spec fn pack_plane_word(s: SpecPlaneState) -> u32 {
    let dirty_bit: u32 = if s.dirty { 1u32 << 6u32 } else { 0u32 };
    s.read | (s.ready << 2u32) | (s.write << 4u32) | dirty_bit | (s.epoch << 7u32)
}

pub open spec fn unpack_plane_word(raw: u32) -> SpecPlaneState {
    SpecPlaneState {
        read: raw & 3u32,
        ready: (raw >> 2u32) & 3u32,
        write: (raw >> 4u32) & 3u32,
        dirty: ((raw >> 6u32) & 1u32) != 0u32,
        epoch: (raw >> 7u32) & PLANE_EPOCH_MASK,
    }
}

pub proof fn lemma_sab_layout_partition_and_alignment()
    ensures
        (SAB_TOTAL_PAGES as int) * (SAB_PAGE_SIZE as int) == SAB_TOTAL_BYTES as int,
        range_valid(region_control()),
        range_valid(region_spsc()),
        range_valid(region_flight_recorder()),
        range_valid(region_plane(0)),
        range_valid(region_plane(1)),
        range_valid(region_plane(2)),
        range_end(region_control()) == region_spsc().start,
        range_end(region_spsc()) == region_flight_recorder().start,
        range_end(region_flight_recorder()) == region_plane(0).start,
        range_end(region_plane(0)) == region_plane(1).start,
        range_end(region_plane(1)) == region_plane(2).start,
        range_end(region_plane(2)) == SAB_TOTAL_BYTES as int,
        ranges_disjoint(region_control(), region_spsc()),
        ranges_disjoint(region_control(), region_flight_recorder()),
        ranges_disjoint(region_spsc(), region_flight_recorder()),
        ranges_disjoint(region_plane(0), region_plane(1)),
        ranges_disjoint(region_plane(0), region_plane(2)),
        ranges_disjoint(region_plane(1), region_plane(2)),
        cache_line_of(CTRL_CL0_OFFSET as int) != cache_line_of(CTRL_CL1_OFFSET as int),
        cache_line_of(CTRL_CL1_OFFSET as int) != cache_line_of(CTRL_CL2_OFFSET as int),
        cache_line_of(CTRL_CL2_OFFSET as int) != cache_line_of(CTRL_CL3_OFFSET as int),
        cache_line_of(CTRL_CL3_OFFSET as int) != cache_line_of(CTRL_CL4_OFFSET as int),
        cache_line_of(CTRL_CL0_OFFSET as int) != cache_line_of(CTRL_CL2_OFFSET as int),
        cache_line_of(CTRL_CL0_OFFSET as int) != cache_line_of(CTRL_CL3_OFFSET as int),
        cache_line_of(CTRL_CL0_OFFSET as int) != cache_line_of(CTRL_CL4_OFFSET as int),
        cache_line_of(CTRL_CL1_OFFSET as int) != cache_line_of(CTRL_CL3_OFFSET as int),
        cache_line_of(CTRL_CL1_OFFSET as int) != cache_line_of(CTRL_CL4_OFFSET as int),
        cache_line_of(CTRL_CL2_OFFSET as int) != cache_line_of(CTRL_CL4_OFFSET as int),
{
}

pub proof fn lemma_distinct_planes_disjoint(p: u32, q: u32)
    requires
        p < 3,
        q < 3,
        p != q,
    ensures
        ranges_disjoint(region_plane(p), region_plane(q)),
{
}

pub proof fn lemma_plane_node_and_arc_disjoint(plane: u32, node_idx: int, arc_idx: int)
    requires
        plane < 3,
        0 <= node_idx < SAB_PLANE_MAX_NODES as int,
        0 <= arc_idx < SAB_PLANE_MAX_ARCS as int,
    ensures
        range_contains(region_plane(plane), region_plane_node(plane, node_idx)),
        range_contains(region_plane(plane), region_plane_arc(plane, arc_idx)),
        ranges_disjoint(region_plane_node(plane, node_idx), region_plane_arc(plane, arc_idx)),
{
}

pub proof fn lemma_plane_word_bit_roundtrip(
    r: u32,
    m: u32,
    w: u32,
    dirty: bool,
    ep: u32,
)
    requires
        r < 3,
        m < 3,
        w < 3,
        ep <= PLANE_EPOCH_MASK,
    ensures
        ({
            let s = SpecPlaneState { read: r, ready: m, write: w, dirty, epoch: ep };
            unpack_plane_word(pack_plane_word(s)) == s
        }),
{
    let dirty_bit: u32 = if dirty { 1u32 << 6u32 } else { 0u32 };
    let raw: u32 = r | (m << 2u32) | (w << 4u32) | dirty_bit | (ep << 7u32);
    assert(
        (raw & 3u32) == r
            && ((raw >> 2u32) & 3u32) == m
            && ((raw >> 4u32) & 3u32) == w
            && (((raw >> 6u32) & 1u32) == (if dirty { 1u32 } else { 0u32 }))
            && ((raw >> 7u32) & 0x01FF_FFFFu32) == ep
    ) by (bit_vector)
        requires
            r < 3u32,
            m < 3u32,
            w < 3u32,
            ep <= 0x01FF_FFFFu32,
            dirty_bit == (if dirty { 1u32 << 6u32 } else { 0u32 }),
            raw == (r | (m << 2u32) | (w << 4u32) | dirty_bit | (ep << 7u32)),
    ;
}

pub proof fn lemma_epoch_wrap_mask_exact(ep: u32)
    requires
        ep <= PLANE_EPOCH_MASK,
    ensures
        (((ep + 1u32) as u32) & PLANE_EPOCH_MASK) == next_epoch_spec(ep),
{
    assert(
        (((ep + 1u32) as u32) & 0x01FF_FFFFu32)
            == (if ep == 0x01FF_FFFFu32 { 0u32 } else { (ep + 1u32) as u32 })
    ) by (bit_vector)
        requires
            ep <= 0x01FF_FFFFu32,
    ;
}

pub proof fn lemma_publish_preserves_valid_and_reader_isolation(s: SpecPlaneState)
    requires
        plane_state_valid(s),
    ensures
        plane_state_valid(publish_step(s)),
        publish_step(s).read == s.read,
        ranges_disjoint(region_plane(publish_step(s).write), region_plane(publish_step(s).read)),
        ranges_disjoint(region_plane(publish_step(s).write), region_plane(s.read)),
{
    lemma_distinct_planes_disjoint(publish_step(s).write, publish_step(s).read);
}

pub proof fn lemma_acquire_preserves_valid_and_writer_isolation(s: SpecPlaneState)
    requires
        plane_state_valid(s),
    ensures
        plane_state_valid(acquire_step(s)),
        acquire_step(s).write == s.write,
        ranges_disjoint(region_plane(acquire_step(s).write), region_plane(acquire_step(s).read)),
        ranges_disjoint(region_plane(s.write), region_plane(acquire_step(s).read)),
{
    lemma_distinct_planes_disjoint(acquire_step(s).write, acquire_step(s).read);
}

pub proof fn lemma_plane_trace_race_free(trace: Seq<PlaneAction>)
    ensures
        plane_state_valid(run_plane_trace(init_plane_state(), trace)),
        ranges_disjoint(
            region_plane(run_plane_trace(init_plane_state(), trace).write),
            region_plane(run_plane_trace(init_plane_state(), trace).read),
        ),
    decreases trace.len()
{
    if trace.len() == 0 {
        lemma_distinct_planes_disjoint(2u32, 0u32);
    } else {
        lemma_plane_trace_race_free(trace.drop_last());
        let prev = run_plane_trace(init_plane_state(), trace.drop_last());
        match trace.last() {
            PlaneAction::Publish => lemma_publish_preserves_valid_and_reader_isolation(prev),
            PlaneAction::Acquire => lemma_acquire_preserves_valid_and_writer_isolation(prev),
        }
    }
}

pub struct SpecSpscState {
    pub head: u32,
    pub tail: u32,
}

pub enum SpscAction {
    Produce,
    Consume,
}

pub open spec fn u32_wrap_sub(a: u32, b: u32) -> int {
    if a >= b {
        (a as int) - (b as int)
    } else {
        (a as int) + 0x1_0000_0000 - (b as int)
    }
}

pub open spec fn u32_wrap_inc(x: u32) -> u32 {
    if x == u32::MAX {
        0u32
    } else {
        (x + 1) as u32
    }
}

pub open spec fn spsc_occ(s: SpecSpscState) -> int {
    u32_wrap_sub(s.head, s.tail)
}

pub open spec fn spsc_valid(s: SpecSpscState) -> bool {
    0 <= spsc_occ(s) <= SAB_SPSC_CAPACITY as int
}

pub open spec fn spsc_slot_range(seq: u32) -> ByteRange {
    let idx: int = (seq as int) % (SAB_SPSC_CAPACITY as int);
    ByteRange {
        start: (SAB_SPSC_RING_OFFSET as int) + idx * (SAB_SPSC_RECORD_SIZE as int),
        len: SAB_SPSC_RECORD_SIZE as int,
    }
}

pub open spec fn apply_spsc_action(s: SpecSpscState, act: SpscAction) -> SpecSpscState {
    match act {
        SpscAction::Produce => {
            if spsc_occ(s) < SAB_SPSC_CAPACITY as int {
                SpecSpscState { head: u32_wrap_inc(s.head), tail: s.tail }
            } else {
                s
            }
        }
        SpscAction::Consume => {
            if spsc_occ(s) > 0 {
                SpecSpscState { head: s.head, tail: u32_wrap_inc(s.tail) }
            } else {
                s
            }
        }
    }
}

pub open spec fn run_spsc_trace(init: SpecSpscState, trace: Seq<SpscAction>) -> SpecSpscState
    decreases trace.len()
{
    if trace.len() == 0 {
        init
    } else {
        apply_spsc_action(run_spsc_trace(init, trace.drop_last()), trace.last())
    }
}

pub proof fn lemma_spsc_slot_in_bounds(seq: u32)
    ensures
        range_contains(region_spsc(), spsc_slot_range(seq)),
        range_valid(spsc_slot_range(seq)),
{
    let idx: int = (seq as int) % (SAB_SPSC_CAPACITY as int);
    assert(0 <= idx < SAB_SPSC_CAPACITY as int);
}

pub proof fn lemma_spsc_active_slots_disjoint(s: SpecSpscState)
    requires
        0 < spsc_occ(s) < SAB_SPSC_CAPACITY as int,
    ensures
        ranges_disjoint(spsc_slot_range(s.head), spsc_slot_range(s.tail)),
{
    let cap: int = SAB_SPSC_CAPACITY as int;
    let d: int = spsc_occ(s);
    let hi: int = (s.head as int) % cap;
    let ti: int = (s.tail as int) % cap;
    assert((0x1_0000_0000int) % 4096int == 0);
    if s.head >= s.tail {
        assert((s.head as int) == (s.tail as int) + d);
        assert(((s.head as int) - (s.tail as int)) % cap == d);
        assert(hi != ti);
    } else {
        assert((s.head as int) + 0x1_0000_0000 == (s.tail as int) + d);
        assert(((s.head as int) + 0x1_0000_0000 - (s.tail as int)) % cap == d);
        assert(hi != ti);
    }
}

pub proof fn lemma_spsc_trace_preserves_invariants(trace: Seq<SpscAction>)
    ensures
        spsc_valid(run_spsc_trace(SpecSpscState { head: 0, tail: 0 }, trace)),
        ({
            let st = run_spsc_trace(SpecSpscState { head: 0, tail: 0 }, trace);
            (0 < spsc_occ(st) < SAB_SPSC_CAPACITY as int)
                ==> ranges_disjoint(spsc_slot_range(st.head), spsc_slot_range(st.tail))
        }),
    decreases trace.len()
{
    let init = SpecSpscState { head: 0, tail: 0 };
    if trace.len() > 0 {
        lemma_spsc_trace_preserves_invariants(trace.drop_last());
        let prev = run_spsc_trace(init, trace.drop_last());
        let next = apply_spsc_action(prev, trace.last());
        assert(spsc_valid(next));
        if 0 < spsc_occ(next) && spsc_occ(next) < SAB_SPSC_CAPACITY as int {
            lemma_spsc_active_slots_disjoint(next);
        }
    }
}

pub fn exec_publish_write(raw: u32) -> (next: u32)
    requires
        plane_state_valid(unpack_plane_word(raw)),
    ensures
        unpack_plane_word(next) == publish_step(unpack_plane_word(raw)),
        plane_state_valid(unpack_plane_word(next)),
        ranges_disjoint(
            region_plane(unpack_plane_word(next).write),
            region_plane(unpack_plane_word(next).read),
        ),
{
    let r: u32 = raw & 3u32;
    let m: u32 = (raw >> 2u32) & 3u32;
    let w: u32 = (raw >> 4u32) & 3u32;
    let ep: u32 = (raw >> 7u32) & PLANE_EPOCH_MASK;
    let next_ep: u32 = (ep + 1u32) & PLANE_EPOCH_MASK;
    let next: u32 = r | (w << 2u32) | (m << 4u32) | (1u32 << 6u32) | (next_ep << 7u32);
    proof {
        lemma_epoch_wrap_mask_exact(ep);
        lemma_plane_word_bit_roundtrip(r, w, m, true, next_ep);
        lemma_publish_preserves_valid_and_reader_isolation(unpack_plane_word(raw));
    }
    next
}

pub fn exec_acquire_read(raw: u32) -> (res: (u32, bool))
    requires
        plane_state_valid(unpack_plane_word(raw)),
    ensures
        unpack_plane_word(res.0) == acquire_step(unpack_plane_word(raw)),
        res.1 == unpack_plane_word(raw).dirty,
        plane_state_valid(unpack_plane_word(res.0)),
        ranges_disjoint(
            region_plane(unpack_plane_word(res.0).write),
            region_plane(unpack_plane_word(res.0).read),
        ),
{
    let dirty: bool = ((raw >> 6u32) & 1u32) != 0u32;
    if !dirty {
        proof {
            assert(unpack_plane_word(raw).dirty == false);
            lemma_acquire_preserves_valid_and_writer_isolation(unpack_plane_word(raw));
        }
        return (raw, false);
    }
    proof {
        assert(unpack_plane_word(raw).dirty == true);
    }
    let r: u32 = raw & 3u32;
    let m: u32 = (raw >> 2u32) & 3u32;
    let w: u32 = (raw >> 4u32) & 3u32;
    let ep: u32 = (raw >> 7u32) & PLANE_EPOCH_MASK;
    let next: u32 = m | (r << 2u32) | (w << 4u32) | 0u32 | (ep << 7u32);
    proof {
        lemma_plane_word_bit_roundtrip(m, r, w, false, ep);
        lemma_acquire_preserves_valid_and_writer_isolation(unpack_plane_word(raw));
    }
    (next, true)
}

pub fn exec_spsc_slot_byte_offset(seq: u32) -> (offset: u32)
    ensures
        offset as int == spsc_slot_range(seq).start,
        range_contains(
            region_spsc(),
            ByteRange { start: offset as int, len: SAB_SPSC_RECORD_SIZE as int },
        ),
{
    let idx: u32 = seq & SAB_SPSC_MASK;
    proof {
        assert((seq & 4095u32) == (seq % 4096u32)) by (bit_vector);
        lemma_spsc_slot_in_bounds(seq);
    }
    SAB_SPSC_RING_OFFSET + idx * SAB_SPSC_RECORD_SIZE
}

}
