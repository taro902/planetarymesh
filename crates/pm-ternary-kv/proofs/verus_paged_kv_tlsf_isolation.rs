use vstd::prelude::*;

verus! {

pub spec const KV_BLOCK_TOKENS: int = 16;
pub spec const KV_CONTEXT_128K: int = 131_072;
pub spec const KV_TOTAL_BLOCKS_128K: int = 8_192;
pub spec const TRIT5_STATES: int = 243;

pub struct KvBlockOwner {
    pub allocated: bool,
    pub seq_id: int,
}

pub open spec fn owner_table_valid(owners: Seq<KvBlockOwner>, total_blocks: int) -> bool {
    total_blocks > 0
        && owners.len() == total_blocks
        && (forall|b: int| 0 <= b < total_blocks ==>
            (owners[b].allocated ==> owners[b].seq_id > 0)
                && (!owners[b].allocated ==> owners[b].seq_id == 0))
}

pub open spec fn no_inter_sequence_aliasing(
    owners: Seq<KvBlockOwner>,
    seq_a_blocks: Seq<int>,
    seq_b_blocks: Seq<int>,
    seq_a: int,
    seq_b: int,
) -> bool {
    seq_a > 0
        && seq_b > 0
        && seq_a != seq_b
        && (forall|i: int| 0 <= i < seq_a_blocks.len() ==>
            0 <= seq_a_blocks[i] < owners.len()
                && owners[seq_a_blocks[i]].allocated
                && owners[seq_a_blocks[i]].seq_id == seq_a)
        && (forall|j: int| 0 <= j < seq_b_blocks.len() ==>
            0 <= seq_b_blocks[j] < owners.len()
                && owners[seq_b_blocks[j]].allocated
                && owners[seq_b_blocks[j]].seq_id == seq_b)
}

pub open spec fn init_owners(total_blocks: int) -> Seq<KvBlockOwner> {
    Seq::new(total_blocks as nat, |_i: int| KvBlockOwner { allocated: false, seq_id: 0 })
}

pub open spec fn alloc_block(owners: Seq<KvBlockOwner>, phys: int, seq_id: int) -> Seq<KvBlockOwner> {
    owners.update(phys, KvBlockOwner { allocated: true, seq_id })
}

pub open spec fn free_block(owners: Seq<KvBlockOwner>, phys: int) -> Seq<KvBlockOwner> {
    owners.update(phys, KvBlockOwner { allocated: false, seq_id: 0 })
}

pub proof fn lemma_context_128k_block_partition()
    ensures
        KV_TOTAL_BLOCKS_128K * KV_BLOCK_TOKENS == KV_CONTEXT_128K,
{
}

pub proof fn lemma_init_owners_valid(total_blocks: int)
    requires
        total_blocks > 0,
    ensures
        owner_table_valid(init_owners(total_blocks), total_blocks),
{
}

pub proof fn lemma_alloc_preserves_owner_valid(
    owners: Seq<KvBlockOwner>,
    total_blocks: int,
    phys: int,
    seq_id: int,
)
    requires
        owner_table_valid(owners, total_blocks),
        0 <= phys < total_blocks,
        !owners[phys].allocated,
        seq_id > 0,
    ensures
        owner_table_valid(alloc_block(owners, phys, seq_id), total_blocks),
        alloc_block(owners, phys, seq_id)[phys].allocated,
        alloc_block(owners, phys, seq_id)[phys].seq_id == seq_id,
        forall|b: int| 0 <= b < total_blocks && b != phys ==>
            alloc_block(owners, phys, seq_id)[b] == owners[b],
{
}

pub proof fn lemma_free_preserves_owner_valid(
    owners: Seq<KvBlockOwner>,
    total_blocks: int,
    phys: int,
    seq_id: int,
)
    requires
        owner_table_valid(owners, total_blocks),
        0 <= phys < total_blocks,
        owners[phys].allocated,
        owners[phys].seq_id == seq_id,
    ensures
        owner_table_valid(free_block(owners, phys), total_blocks),
        !free_block(owners, phys)[phys].allocated,
        forall|b: int| 0 <= b < total_blocks && b != phys ==>
            free_block(owners, phys)[b] == owners[b],
{
}

pub proof fn lemma_distinct_sequences_disjoint_blocks(
    owners: Seq<KvBlockOwner>,
    seq_a_blocks: Seq<int>,
    seq_b_blocks: Seq<int>,
    seq_a: int,
    seq_b: int,
)
    requires
        no_inter_sequence_aliasing(owners, seq_a_blocks, seq_b_blocks, seq_a, seq_b),
    ensures
        forall|i: int, j: int|
            0 <= i < seq_a_blocks.len() && 0 <= j < seq_b_blocks.len() ==>
                seq_a_blocks[i] != seq_b_blocks[j],
{
    assert forall|i: int, j: int|
        0 <= i < seq_a_blocks.len() && 0 <= j < seq_b_blocks.len()
        implies seq_a_blocks[i] != seq_b_blocks[j] by {
        if seq_a_blocks[i] == seq_b_blocks[j] {
            let p = seq_a_blocks[i];
            assert(owners[p].seq_id == seq_a);
            assert(owners[p].seq_id == seq_b);
            assert(seq_a == seq_b);
        }
    };
}

pub open spec fn encode_5trits_spec(t0: int, t1: int, t2: int, t3: int, t4: int) -> int {
    (t0 + 1)
        + 3 * (t1 + 1)
        + 9 * (t2 + 1)
        + 27 * (t3 + 1)
        + 81 * (t4 + 1)
}

pub proof fn lemma_5trit_canonical_bound(t0: int, t1: int, t2: int, t3: int, t4: int)
    requires
        -1 <= t0 <= 1,
        -1 <= t1 <= 1,
        -1 <= t2 <= 1,
        -1 <= t3 <= 1,
        -1 <= t4 <= 1,
    ensures
        0 <= encode_5trits_spec(t0, t1, t2, t3, t4) < TRIT5_STATES,
{
}

pub fn exec_kv_blocks_for_tokens(tokens: u32) -> (blocks: u32)
    requires
        tokens > 0u32,
        tokens <= 131_072u32,
    ensures
        blocks >= 1u32,
        blocks <= 8_192u32,
        blocks * 16u32 >= tokens,
        (blocks - 1u32) * 16u32 < tokens,
{
    (tokens + 15u32) / 16u32
}

pub fn exec_encode_5trits(t0: i8, t1: i8, t2: i8, t3: i8, t4: i8) -> (code: u8)
    requires
        -1 <= t0 <= 1,
        -1 <= t1 <= 1,
        -1 <= t2 <= 1,
        -1 <= t3 <= 1,
        -1 <= t4 <= 1,
    ensures
        code < 243u8,
        code as int == encode_5trits_spec(t0 as int, t1 as int, t2 as int, t3 as int, t4 as int),
{
    let d0: u16 = (t0 + 1) as u16;
    let d1: u16 = (t1 + 1) as u16;
    let d2: u16 = (t2 + 1) as u16;
    let d3: u16 = (t3 + 1) as u16;
    let d4: u16 = (t4 + 1) as u16;
    let acc: u16 = d0 + 3u16 * d1 + 9u16 * d2 + 27u16 * d3 + 81u16 * d4;
    acc as u8
}

}
