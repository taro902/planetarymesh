use vstd::prelude::*;

verus! {

pub open spec fn ranges_disjoint(a_start: nat, a_len: nat, b_start: nat, b_len: nat) -> bool {
    a_start + a_len <= b_start || b_start + b_len <= a_start
}

pub open spec fn aligned_128(offset: nat) -> bool {
    offset % 128nat == 0nat
}

pub proof fn lemma_cl5_cl8_disjoint_from_legacy_cl0_cl4_and_spsc()
    ensures
        aligned_128(640),
        aligned_128(768),
        aligned_128(896),
        aligned_128(1024),
        ranges_disjoint(0, 640, 640, 512),
        ranges_disjoint(640, 512, 4096, 131072),
        640nat + 512nat <= 4096nat,
        5115904nat == 1249nat * 4096nat,
{
}

pub proof fn lemma_cl5_cl8_pairwise_isolated()
    ensures
        ranges_disjoint(640, 128, 768, 128),
        ranges_disjoint(640, 128, 896, 128),
        ranges_disjoint(640, 128, 1024, 128),
        ranges_disjoint(768, 128, 896, 128),
        ranges_disjoint(768, 128, 1024, 128),
        ranges_disjoint(896, 128, 1024, 128),
{
}

pub proof fn lemma_wire_kinds_10_to_15_fit_4bit_header_field(kind: u8)
    requires
        10u8 <= kind,
        kind <= 15u8,
    ensures
        kind < 16u8,
        kind > 9u8,
{
}

}