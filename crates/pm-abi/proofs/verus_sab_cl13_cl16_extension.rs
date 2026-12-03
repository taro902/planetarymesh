use vstd::prelude::*;

verus! {

pub const SAB_TOTAL_BYTES: usize = 5115904usize;
pub const CACHE_LINE_BYTES: usize = 128usize;
pub const CACHE_LINE_WORDS: usize = 32usize;

pub const CL0_12_END: usize = 1664usize;
pub const CL13_START: usize = 1664usize;
pub const CL14_START: usize = 1792usize;
pub const CL15_START: usize = 1920usize;
pub const CL16_START: usize = 2048usize;
pub const CL17_START: usize = 2176usize;
pub const SPSC_START: usize = 4096usize;
pub const FLIGHT_START: usize = 135168usize;
pub const PLANE0_START: usize = 1183744usize;
pub const PLANE1_START: usize = 2494464usize;
pub const PLANE2_START: usize = 3805184usize;

pub const MAGIC_CL13: u32 = 0x504D4534u32;
pub const MAGIC_CL14: u32 = 0x504D484Eu32;
pub const MAGIC_CL15: u32 = 0x504D544Bu32;
pub const MAGIC_CL16: u32 = 0x504D5051u32;

pub open spec fn region_disjoint(a_start: int, a_len: int, b_start: int, b_len: int) -> bool {
    a_start + a_len <= b_start || b_start + b_len <= a_start
}

pub open spec fn cache_line_aligned_128(byte_offset: int) -> bool {
    byte_offset % 128int == 0int
}

pub open spec fn is_ext_cl_id(cl_id: u32) -> bool {
    cl_id == 13u32 || cl_id == 14u32 || cl_id == 15u32 || cl_id == 16u32
}

pub open spec fn cl_byte_start_spec(cl_id: u32) -> int {
    (cl_id as int) * 128int
}

pub open spec fn cl_word_start_spec(cl_id: u32) -> int {
    (cl_id as int) * 32int
}

pub proof fn lemma_sab_cl13_cl16_zero_false_sharing()
    ensures
        cache_line_aligned_128(CL13_START as int),
        cache_line_aligned_128(CL14_START as int),
        cache_line_aligned_128(CL15_START as int),
        cache_line_aligned_128(CL16_START as int),
        cache_line_aligned_128(CL17_START as int),
        region_disjoint(0int, CL0_12_END as int, CL13_START as int, 128int),
        region_disjoint(CL13_START as int, 128int, CL14_START as int, 128int),
        region_disjoint(CL14_START as int, 128int, CL15_START as int, 128int),
        region_disjoint(CL15_START as int, 128int, CL16_START as int, 128int),
        region_disjoint(CL16_START as int, 128int, CL17_START as int, 1920int),
        (SPSC_START as int) - (CL17_START as int) == 1920int,
        1920int == 15int * 128int,
        (PLANE0_START as int) - (FLIGHT_START as int) == 1048576int,
        1048576int == 16384int * 64int,
        (PLANE1_START as int) - (PLANE0_START as int) == 1310720int,
        (PLANE2_START as int) - (PLANE1_START as int) == 1310720int,
        (SAB_TOTAL_BYTES as int) - (PLANE2_START as int) == 1310720int,
{
}

pub fn sab_cl_word_index_verified(cl_id: u32, field_idx: u32) -> (word_idx: usize)
    requires
        is_ext_cl_id(cl_id),
        field_idx < 32u32,
    ensures
        word_idx as int == cl_word_start_spec(cl_id) + (field_idx as int),
        416usize <= word_idx,
        word_idx < 544usize,
        (word_idx as int) / 32int == cl_id as int,
        (word_idx as int) * 4int >= 1664int,
        (word_idx as int) * 4int + 4int <= 2176int,
{
    let base: usize = (cl_id as usize) * CACHE_LINE_WORDS;
    base + (field_idx as usize)
}

pub proof fn lemma_distinct_cache_lines_never_collide(
    cl_a: u32,
    fa: u32,
    cl_b: u32,
    fb: u32,
)
    requires
        is_ext_cl_id(cl_a),
        is_ext_cl_id(cl_b),
        fa < 32u32,
        fb < 32u32,
        cl_a != cl_b,
    ensures
        cl_word_start_spec(cl_a) + (fa as int) != cl_word_start_spec(cl_b) + (fb as int),
        cl_byte_start_spec(cl_a) + (fa as int) * 4int
            != cl_byte_start_spec(cl_b) + (fb as int) * 4int,
{
}

pub fn verify_cl_magic_distinct_exec(cl_id: u32) -> (magic: u32)
    requires
        is_ext_cl_id(cl_id),
    ensures
        cl_id == 13u32 ==> magic == MAGIC_CL13,
        cl_id == 14u32 ==> magic == MAGIC_CL14,
        cl_id == 15u32 ==> magic == MAGIC_CL15,
        cl_id == 16u32 ==> magic == MAGIC_CL16,
{
    if cl_id == 13u32 {
        MAGIC_CL13
    } else if cl_id == 14u32 {
        MAGIC_CL14
    } else if cl_id == 15u32 {
        MAGIC_CL15
    } else {
        MAGIC_CL16
    }
}

}

fn main() {}