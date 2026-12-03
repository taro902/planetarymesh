use vstd::prelude::*;

verus! {

pub const SAB_TOTAL_BYTES: usize = 5115904usize;
pub const CACHE_LINE_BYTES: usize = 128usize;
pub const CACHE_LINE_WORDS: usize = 32usize;

pub const CL0_12_START: usize = 0usize;
pub const CL0_12_LEN: usize = 1664usize;
pub const CL13_16_START: usize = 1664usize;
pub const CL13_16_LEN: usize = 512usize;

pub const CL17_START: usize = 2176usize;
pub const CL18_START: usize = 2304usize;
pub const CL19_START: usize = 2432usize;
pub const CL20_START: usize = 2560usize;
pub const CL21_START: usize = 2688usize;
pub const CL22_START: usize = 2816usize;
pub const CL23_START: usize = 2944usize;
pub const CL24_START: usize = 3072usize;
pub const CL17_24_LEN: usize = 1024usize;

pub const CL25_START: usize = 3200usize;
pub const CL25_31_FREE_BYTES: usize = 896usize;
pub const SPSC_START: usize = 4096usize;
pub const SPSC_LEN: usize = 131072usize;
pub const FLIGHT_START: usize = 135168usize;
pub const FLIGHT_LEN: usize = 1048576usize;
pub const PLANE0_START: usize = 1183744usize;
pub const PLANE1_START: usize = 2494464usize;
pub const PLANE2_START: usize = 3805184usize;
pub const PLANE_LEN: usize = 1310720usize;

pub const MAGIC_CL17: u32 = 0x504D4D4Cu32;
pub const MAGIC_CL18: u32 = 0x504D4750u32;
pub const MAGIC_CL19: u32 = 0x504D4547u32;
pub const MAGIC_CL20: u32 = 0x504D4653u32;
pub const MAGIC_CL21: u32 = 0x504D4453u32;
pub const MAGIC_CL22: u32 = 0x504D524Cu32;
pub const MAGIC_CL23: u32 = 0x504D4C46u32;
pub const MAGIC_CL24: u32 = 0x504D4C50u32;

pub open spec fn region_disjoint(a_start: int, a_len: int, b_start: int, b_len: int) -> bool {
    a_start + a_len <= b_start || b_start + b_len <= a_start
}

pub open spec fn cache_line_aligned_128(byte_offset: int) -> bool {
    byte_offset % 128int == 0int
}

pub open spec fn is_cl17_24_id(cl_id: u32) -> bool {
    17u32 <= cl_id && cl_id <= 24u32
}

pub open spec fn cl_byte_start_spec(cl_id: u32) -> int {
    (cl_id as int) * 128int
}

pub open spec fn cl_word_start_spec(cl_id: u32) -> int {
    (cl_id as int) * 32int
}

pub open spec fn cl17_24_magic_spec(cl_id: u32) -> u32 {
    if cl_id == 17u32 {
        MAGIC_CL17
    } else if cl_id == 18u32 {
        MAGIC_CL18
    } else if cl_id == 19u32 {
        MAGIC_CL19
    } else if cl_id == 20u32 {
        MAGIC_CL20
    } else if cl_id == 21u32 {
        MAGIC_CL21
    } else if cl_id == 22u32 {
        MAGIC_CL22
    } else if cl_id == 23u32 {
        MAGIC_CL23
    } else {
        MAGIC_CL24
    }
}

pub proof fn lemma_sab_cl17_cl24_alignment_and_partition()
    ensures
        cache_line_aligned_128(CL17_START as int),
        cache_line_aligned_128(CL18_START as int),
        cache_line_aligned_128(CL19_START as int),
        cache_line_aligned_128(CL20_START as int),
        cache_line_aligned_128(CL21_START as int),
        cache_line_aligned_128(CL22_START as int),
        cache_line_aligned_128(CL23_START as int),
        cache_line_aligned_128(CL24_START as int),
        cache_line_aligned_128(CL25_START as int),
        cache_line_aligned_128(SPSC_START as int),
        cache_line_aligned_128(FLIGHT_START as int),
        cache_line_aligned_128(PLANE0_START as int),
        cache_line_aligned_128(PLANE1_START as int),
        cache_line_aligned_128(PLANE2_START as int),
        (CL17_START as int) == cl_byte_start_spec(17u32),
        (CL18_START as int) == cl_byte_start_spec(18u32),
        (CL19_START as int) == cl_byte_start_spec(19u32),
        (CL20_START as int) == cl_byte_start_spec(20u32),
        (CL21_START as int) == cl_byte_start_spec(21u32),
        (CL22_START as int) == cl_byte_start_spec(22u32),
        (CL23_START as int) == cl_byte_start_spec(23u32),
        (CL24_START as int) == cl_byte_start_spec(24u32),
        (CL25_START as int) == (CL17_START as int) + (CL17_24_LEN as int),
        (SPSC_START as int) - (CL25_START as int) == (CL25_31_FREE_BYTES as int),
        (CL25_31_FREE_BYTES as int) == 7int * 128int,
        (FLIGHT_START as int) - (SPSC_START as int) == (SPSC_LEN as int),
        (PLANE0_START as int) - (FLIGHT_START as int) == (FLIGHT_LEN as int),
        (FLIGHT_LEN as int) == 16384int * 64int,
        (PLANE1_START as int) - (PLANE0_START as int) == (PLANE_LEN as int),
        (PLANE2_START as int) - (PLANE1_START as int) == (PLANE_LEN as int),
        (SAB_TOTAL_BYTES as int) - (PLANE2_START as int) == (PLANE_LEN as int),
        (CL0_12_LEN as int)
            + (CL13_16_LEN as int)
            + (CL17_24_LEN as int)
            + (CL25_31_FREE_BYTES as int)
            + (SPSC_LEN as int)
            + (FLIGHT_LEN as int)
            + (PLANE_LEN as int)
            + (PLANE_LEN as int)
            + (PLANE_LEN as int)
            == (SAB_TOTAL_BYTES as int),
{
}

pub proof fn lemma_sab_cl17_cl24_pairwise_disjoint()
    ensures
        region_disjoint(CL0_12_START as int, CL0_12_LEN as int, CL13_16_START as int, CL13_16_LEN as int),
        region_disjoint(CL0_12_START as int, CL0_12_LEN as int, CL17_START as int, CL17_24_LEN as int),
        region_disjoint(CL0_12_START as int, CL0_12_LEN as int, CL25_START as int, CL25_31_FREE_BYTES as int),
        region_disjoint(CL0_12_START as int, CL0_12_LEN as int, SPSC_START as int, SPSC_LEN as int),
        region_disjoint(CL0_12_START as int, CL0_12_LEN as int, FLIGHT_START as int, FLIGHT_LEN as int),
        region_disjoint(CL0_12_START as int, CL0_12_LEN as int, PLANE0_START as int, PLANE_LEN as int),
        region_disjoint(CL0_12_START as int, CL0_12_LEN as int, PLANE1_START as int, PLANE_LEN as int),
        region_disjoint(CL0_12_START as int, CL0_12_LEN as int, PLANE2_START as int, PLANE_LEN as int),
        region_disjoint(CL13_16_START as int, CL13_16_LEN as int, CL17_START as int, CL17_24_LEN as int),
        region_disjoint(CL13_16_START as int, CL13_16_LEN as int, CL25_START as int, CL25_31_FREE_BYTES as int),
        region_disjoint(CL13_16_START as int, CL13_16_LEN as int, SPSC_START as int, SPSC_LEN as int),
        region_disjoint(CL13_16_START as int, CL13_16_LEN as int, FLIGHT_START as int, FLIGHT_LEN as int),
        region_disjoint(CL13_16_START as int, CL13_16_LEN as int, PLANE0_START as int, PLANE_LEN as int),
        region_disjoint(CL13_16_START as int, CL13_16_LEN as int, PLANE1_START as int, PLANE_LEN as int),
        region_disjoint(CL13_16_START as int, CL13_16_LEN as int, PLANE2_START as int, PLANE_LEN as int),
        region_disjoint(CL17_START as int, CL17_24_LEN as int, CL25_START as int, CL25_31_FREE_BYTES as int),
        region_disjoint(CL17_START as int, CL17_24_LEN as int, SPSC_START as int, SPSC_LEN as int),
        region_disjoint(CL17_START as int, CL17_24_LEN as int, FLIGHT_START as int, FLIGHT_LEN as int),
        region_disjoint(CL17_START as int, CL17_24_LEN as int, PLANE0_START as int, PLANE_LEN as int),
        region_disjoint(CL17_START as int, CL17_24_LEN as int, PLANE1_START as int, PLANE_LEN as int),
        region_disjoint(CL17_START as int, CL17_24_LEN as int, PLANE2_START as int, PLANE_LEN as int),
        region_disjoint(CL25_START as int, CL25_31_FREE_BYTES as int, SPSC_START as int, SPSC_LEN as int),
        region_disjoint(CL25_START as int, CL25_31_FREE_BYTES as int, FLIGHT_START as int, FLIGHT_LEN as int),
        region_disjoint(CL25_START as int, CL25_31_FREE_BYTES as int, PLANE0_START as int, PLANE_LEN as int),
        region_disjoint(CL25_START as int, CL25_31_FREE_BYTES as int, PLANE1_START as int, PLANE_LEN as int),
        region_disjoint(CL25_START as int, CL25_31_FREE_BYTES as int, PLANE2_START as int, PLANE_LEN as int),
        region_disjoint(SPSC_START as int, SPSC_LEN as int, FLIGHT_START as int, FLIGHT_LEN as int),
        region_disjoint(SPSC_START as int, SPSC_LEN as int, PLANE0_START as int, PLANE_LEN as int),
        region_disjoint(SPSC_START as int, SPSC_LEN as int, PLANE1_START as int, PLANE_LEN as int),
        region_disjoint(SPSC_START as int, SPSC_LEN as int, PLANE2_START as int, PLANE_LEN as int),
        region_disjoint(FLIGHT_START as int, FLIGHT_LEN as int, PLANE0_START as int, PLANE_LEN as int),
        region_disjoint(FLIGHT_START as int, FLIGHT_LEN as int, PLANE1_START as int, PLANE_LEN as int),
        region_disjoint(FLIGHT_START as int, FLIGHT_LEN as int, PLANE2_START as int, PLANE_LEN as int),
        region_disjoint(PLANE0_START as int, PLANE_LEN as int, PLANE1_START as int, PLANE_LEN as int),
        region_disjoint(PLANE0_START as int, PLANE_LEN as int, PLANE2_START as int, PLANE_LEN as int),
        region_disjoint(PLANE1_START as int, PLANE_LEN as int, PLANE2_START as int, PLANE_LEN as int),
        region_disjoint(CL17_START as int, 128int, CL18_START as int, 128int),
        region_disjoint(CL17_START as int, 128int, CL19_START as int, 128int),
        region_disjoint(CL17_START as int, 128int, CL20_START as int, 128int),
        region_disjoint(CL17_START as int, 128int, CL21_START as int, 128int),
        region_disjoint(CL17_START as int, 128int, CL22_START as int, 128int),
        region_disjoint(CL17_START as int, 128int, CL23_START as int, 128int),
        region_disjoint(CL17_START as int, 128int, CL24_START as int, 128int),
        region_disjoint(CL18_START as int, 128int, CL19_START as int, 128int),
        region_disjoint(CL18_START as int, 128int, CL20_START as int, 128int),
        region_disjoint(CL18_START as int, 128int, CL21_START as int, 128int),
        region_disjoint(CL18_START as int, 128int, CL22_START as int, 128int),
        region_disjoint(CL18_START as int, 128int, CL23_START as int, 128int),
        region_disjoint(CL18_START as int, 128int, CL24_START as int, 128int),
        region_disjoint(CL19_START as int, 128int, CL20_START as int, 128int),
        region_disjoint(CL19_START as int, 128int, CL21_START as int, 128int),
        region_disjoint(CL19_START as int, 128int, CL22_START as int, 128int),
        region_disjoint(CL19_START as int, 128int, CL23_START as int, 128int),
        region_disjoint(CL19_START as int, 128int, CL24_START as int, 128int),
        region_disjoint(CL20_START as int, 128int, CL21_START as int, 128int),
        region_disjoint(CL20_START as int, 128int, CL22_START as int, 128int),
        region_disjoint(CL20_START as int, 128int, CL23_START as int, 128int),
        region_disjoint(CL20_START as int, 128int, CL24_START as int, 128int),
        region_disjoint(CL21_START as int, 128int, CL22_START as int, 128int),
        region_disjoint(CL21_START as int, 128int, CL23_START as int, 128int),
        region_disjoint(CL21_START as int, 128int, CL24_START as int, 128int),
        region_disjoint(CL22_START as int, 128int, CL23_START as int, 128int),
        region_disjoint(CL22_START as int, 128int, CL24_START as int, 128int),
        region_disjoint(CL23_START as int, 128int, CL24_START as int, 128int),
{
}

pub fn sab_cl17_24_word_index_verified(cl_id: u32, field_idx: u32) -> (word_idx: usize)
    requires
        is_cl17_24_id(cl_id),
        field_idx < 32u32,
    ensures
        word_idx as int == cl_word_start_spec(cl_id) + (field_idx as int),
        544usize <= word_idx,
        word_idx < 800usize,
        (word_idx as int) / 32int == cl_id as int,
        (word_idx as int) * 4int >= 2176int,
        (word_idx as int) * 4int + 4int <= 3200int,
{
    let base: usize = (cl_id as usize) * CACHE_LINE_WORDS;
    base + (field_idx as usize)
}

pub proof fn lemma_distinct_cl17_24_never_collide(
    cl_a: u32,
    fa: u32,
    cl_b: u32,
    fb: u32,
)
    requires
        is_cl17_24_id(cl_a),
        is_cl17_24_id(cl_b),
        fa < 32u32,
        fb < 32u32,
        cl_a != cl_b,
    ensures
        cl_word_start_spec(cl_a) + (fa as int) != cl_word_start_spec(cl_b) + (fb as int),
        cl_byte_start_spec(cl_a) + (fa as int) * 4int
            != cl_byte_start_spec(cl_b) + (fb as int) * 4int,
{
}

pub fn verify_cl17_24_magic_distinct_exec(cl_id: u32) -> (magic: u32)
    requires
        is_cl17_24_id(cl_id),
    ensures
        magic == cl17_24_magic_spec(cl_id),
        cl_id == 17u32 ==> magic == MAGIC_CL17,
        cl_id == 18u32 ==> magic == MAGIC_CL18,
        cl_id == 19u32 ==> magic == MAGIC_CL19,
        cl_id == 20u32 ==> magic == MAGIC_CL20,
        cl_id == 21u32 ==> magic == MAGIC_CL21,
        cl_id == 22u32 ==> magic == MAGIC_CL22,
        cl_id == 23u32 ==> magic == MAGIC_CL23,
        cl_id == 24u32 ==> magic == MAGIC_CL24,
{
    if cl_id == 17u32 {
        MAGIC_CL17
    } else if cl_id == 18u32 {
        MAGIC_CL18
    } else if cl_id == 19u32 {
        MAGIC_CL19
    } else if cl_id == 20u32 {
        MAGIC_CL20
    } else if cl_id == 21u32 {
        MAGIC_CL21
    } else if cl_id == 22u32 {
        MAGIC_CL22
    } else if cl_id == 23u32 {
        MAGIC_CL23
    } else {
        MAGIC_CL24
    }
}

pub proof fn lemma_cl17_24_magics_injective(cl_a: u32, cl_b: u32)
    requires
        is_cl17_24_id(cl_a),
        is_cl17_24_id(cl_b),
        cl17_24_magic_spec(cl_a) == cl17_24_magic_spec(cl_b),
    ensures
        cl_a == cl_b,
{
}

pub proof fn lemma_cl17_24_magics_distinct_all()
    ensures
        forall|a: u32, b: u32|
            #![trigger cl17_24_magic_spec(a), cl17_24_magic_spec(b)]
            is_cl17_24_id(a) && is_cl17_24_id(b) && a != b
                ==> cl17_24_magic_spec(a) != cl17_24_magic_spec(b),
{
    assert forall|a: u32, b: u32|
        #![trigger cl17_24_magic_spec(a), cl17_24_magic_spec(b)]
        is_cl17_24_id(a) && is_cl17_24_id(b) && a != b
        implies cl17_24_magic_spec(a) != cl17_24_magic_spec(b) by {
        if cl17_24_magic_spec(a) == cl17_24_magic_spec(b) {
            lemma_cl17_24_magics_injective(a, b);
        }
    };
}

}

fn main() {}
