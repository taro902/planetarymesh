use vstd::prelude::*;

verus! {

pub spec const TLSF_MIN_ALIGN: int = 256;
pub spec const PROGRESSIVE_SLAB_BYTES: int = 16_777_216;

pub struct PhysBlock {
    pub offset: int,
    pub size: int,
    pub is_free: bool,
}

pub open spec fn block_end(b: PhysBlock) -> int {
    b.offset + b.size
}

pub open spec fn blocks_disjoint(a: PhysBlock, b: PhysBlock) -> bool {
    block_end(a) <= b.offset || block_end(b) <= a.offset
}

pub open spec fn slab_partition_valid(blocks: Seq<PhysBlock>, slab_size: int) -> bool {
    slab_size >= TLSF_MIN_ALIGN
        && slab_size % TLSF_MIN_ALIGN == 0
        && blocks.len() >= 1
        && blocks[0].offset == 0
        && block_end(blocks.last()) == slab_size
        && (forall|i: int| 0 <= i < blocks.len() ==>
            blocks[i].size >= TLSF_MIN_ALIGN
                && blocks[i].size % TLSF_MIN_ALIGN == 0
                && blocks[i].offset % TLSF_MIN_ALIGN == 0
                && blocks[i].offset >= 0
                && block_end(blocks[i]) <= slab_size)
        && (forall|i: int| #![trigger blocks[i], blocks[i + 1]] 0 <= i < blocks.len() - 1 ==>
            block_end(blocks[i]) == blocks[i + 1].offset)
        && (forall|i: int| #![trigger blocks[i], blocks[i + 1]] 0 <= i < blocks.len() - 1 ==>
            !(blocks[i].is_free && blocks[i + 1].is_free))
}

pub open spec fn init_virgin_slab(slab_size: int) -> Seq<PhysBlock> {
    seq![PhysBlock { offset: 0, size: slab_size, is_free: true }]
}

pub open spec fn alloc_split_step(blocks: Seq<PhysBlock>, k: int, req: int) -> Seq<PhysBlock> {
    let b = blocks[k];
    if req == b.size {
        blocks.update(k, PhysBlock { offset: b.offset, size: b.size, is_free: false })
    } else {
        let alloc_blk = PhysBlock { offset: b.offset, size: req, is_free: false };
        let rem_blk = PhysBlock { offset: b.offset + req, size: b.size - req, is_free: true };
        blocks.subrange(0, k)
            + seq![alloc_blk, rem_blk]
            + blocks.subrange(k + 1, blocks.len() as int)
    }
}

pub open spec fn free_coalesce_step(blocks: Seq<PhysBlock>, k: int) -> Seq<PhysBlock> {
    let merge_left = k > 0 && blocks[k - 1].is_free;
    let merge_right = k + 1 < blocks.len() && blocks[k + 1].is_free;
    if merge_left && merge_right {
        let merged = PhysBlock {
            offset: blocks[k - 1].offset,
            size: blocks[k - 1].size + blocks[k].size + blocks[k + 1].size,
            is_free: true,
        };
        blocks.subrange(0, k - 1)
            + seq![merged]
            + blocks.subrange(k + 2, blocks.len() as int)
    } else if merge_left {
        let merged = PhysBlock {
            offset: blocks[k - 1].offset,
            size: blocks[k - 1].size + blocks[k].size,
            is_free: true,
        };
        blocks.subrange(0, k - 1)
            + seq![merged]
            + blocks.subrange(k + 1, blocks.len() as int)
    } else if merge_right {
        let merged = PhysBlock {
            offset: blocks[k].offset,
            size: blocks[k].size + blocks[k + 1].size,
            is_free: true,
        };
        blocks.subrange(0, k)
            + seq![merged]
            + blocks.subrange(k + 2, blocks.len() as int)
    } else {
        blocks.update(k, PhysBlock {
            offset: blocks[k].offset,
            size: blocks[k].size,
            is_free: true,
        })
    }
}

pub proof fn lemma_ordered_partition_no_overlap(
    blocks: Seq<PhysBlock>,
    slab_size: int,
    i: int,
    j: int,
)
    requires
        slab_partition_valid(blocks, slab_size),
        0 <= i < j < blocks.len(),
    ensures
        block_end(blocks[i]) <= blocks[j].offset,
        blocks_disjoint(blocks[i], blocks[j]),
    decreases j - i
{
    if j == i + 1 {
        assert(block_end(blocks[i]) == blocks[i + 1].offset);
    } else {
        lemma_ordered_partition_no_overlap(blocks, slab_size, i, j - 1);
        let jm1: int = j - 1;
        assert(blocks[jm1 + 1] == blocks[j]);
        assert(block_end(blocks[jm1]) == blocks[jm1 + 1].offset);
        assert(blocks[j - 1].size >= TLSF_MIN_ALIGN);
    }
}

pub proof fn lemma_virgin_slab_valid()
    ensures
        slab_partition_valid(init_virgin_slab(PROGRESSIVE_SLAB_BYTES), PROGRESSIVE_SLAB_BYTES),
{
}

pub proof fn lemma_alloc_split_preserves_valid(
    blocks: Seq<PhysBlock>,
    slab_size: int,
    k: int,
    req: int,
)
    requires
        slab_partition_valid(blocks, slab_size),
        0 <= k < blocks.len(),
        blocks[k].is_free,
        req >= TLSF_MIN_ALIGN,
        req % TLSF_MIN_ALIGN == 0,
        req <= blocks[k].size,
        req == blocks[k].size || blocks[k].size - req >= TLSF_MIN_ALIGN,
    ensures
        slab_partition_valid(alloc_split_step(blocks, k, req), slab_size),
        forall|i: int, j: int|
            0 <= i < j < alloc_split_step(blocks, k, req).len()
            ==> blocks_disjoint(
                alloc_split_step(blocks, k, req)[i],
                alloc_split_step(blocks, k, req)[j],
            ),
{
    let next = alloc_split_step(blocks, k, req);
    assert(next.len() >= 1);
    assert(next[0].offset == 0);
    assert(block_end(next.last()) == slab_size);
    assert forall|i: int| 0 <= i < next.len() implies (
        next[i].size >= TLSF_MIN_ALIGN
            && next[i].size % TLSF_MIN_ALIGN == 0
            && next[i].offset % TLSF_MIN_ALIGN == 0
            && next[i].offset >= 0
            && block_end(next[i]) <= slab_size
    ) by {
        if req == blocks[k].size {
            if i == k {
                assert(next[i] == PhysBlock { offset: blocks[k].offset, size: blocks[k].size, is_free: false });
            } else {
                assert(next[i] == blocks[i]);
            }
        } else {
            if i < k {
                assert(next[i] == blocks[i]);
            } else if i == k {
                assert(next[i].offset == blocks[k].offset);
                assert(next[i].size == req);
            } else if i == k + 1 {
                assert(next[i].offset == blocks[k].offset + req);
                assert(next[i].size == blocks[k].size - req);
            } else {
                assert(next[i] == blocks[i - 1]);
            }
        }
    };
    assert forall|i: int| #![trigger next[i], next[i + 1]] 0 <= i < next.len() - 1 implies (
        block_end(next[i]) == next[i + 1].offset
            && !(next[i].is_free && next[i + 1].is_free)
    ) by {
        if req == blocks[k].size {
            assert(blocks[i + 1] == blocks[i + 1]);
            if i == k {
                assert(next[i].offset == blocks[k].offset && next[i].size == blocks[k].size && !next[i].is_free);
                assert(next[i + 1] == blocks[k + 1]);
            } else if i + 1 == k {
                assert(next[i] == blocks[k - 1]);
                assert(next[i + 1].offset == blocks[k].offset && !next[i + 1].is_free);
            } else {
                assert(next[i] == blocks[i]);
                assert(next[i + 1] == blocks[i + 1]);
            }
        } else {
            if i < k - 1 {
                assert(next[i] == blocks[i]);
                assert(next[i + 1] == blocks[i + 1]);
            } else if i == k - 1 {
                assert(next[i] == blocks[k - 1]);
                assert(next[i + 1].offset == blocks[k].offset && !next[i + 1].is_free);
                assert(blocks[(k - 1) + 1] == blocks[k]);
            } else if i == k {
                assert(next[i].offset == blocks[k].offset && next[i].size == req && !next[i].is_free);
                assert(next[i + 1].offset == blocks[k].offset + req);
            } else if i == k + 1 {
                assert(next[i].offset == blocks[k].offset + req && next[i].size == blocks[k].size - req && next[i].is_free);
                assert(next[i + 1] == blocks[k + 1]);
                assert(blocks[k].is_free);
                assert(!blocks[k + 1].is_free);
            } else {
                assert(next[i] == blocks[i - 1]);
                assert(next[i + 1] == blocks[i]);
                assert(blocks[(i - 1) + 1] == blocks[i]);
            }
        }
    };
    assert(slab_partition_valid(next, slab_size));
    assert forall|i: int, j: int| 0 <= i < j < next.len()
        implies blocks_disjoint(next[i], next[j]) by {
        lemma_ordered_partition_no_overlap(next, slab_size, i, j);
    };
}

pub proof fn lemma_free_coalesce_both_valid(blocks: Seq<PhysBlock>, slab_size: int, k: int)
    requires
        slab_partition_valid(blocks, slab_size),
        0 < k < blocks.len() - 1,
        !blocks[k].is_free,
        blocks[k - 1].is_free,
        blocks[k + 1].is_free,
    ensures
        slab_partition_valid(free_coalesce_step(blocks, k), slab_size),
{
    let next = free_coalesce_step(blocks, k);
    let km1: int = k - 1;
    assert(blocks[km1 + 1] == blocks[k]);
    assert(block_end(blocks[km1]) == blocks[k].offset);
    assert(block_end(blocks[k]) == blocks[k + 1].offset);
    if k > 1 {
        let km2: int = k - 2;
        assert(blocks[km2 + 1] == blocks[k - 1]);
        assert(block_end(blocks[km2]) == blocks[k - 1].offset);
        assert(!blocks[km2].is_free);
    }
    if k + 2 < blocks.len() {
        let kp1: int = k + 1;
        assert(blocks[kp1 + 1] == blocks[k + 2]);
        assert(block_end(blocks[kp1]) == blocks[k + 2].offset);
        assert(!blocks[k + 2].is_free);
    }
    assert(next.len() >= 1 && next[0].offset == 0 && block_end(next.last()) == slab_size);
    assert forall|i: int| 0 <= i < next.len() implies (
        next[i].size >= TLSF_MIN_ALIGN
            && next[i].size % TLSF_MIN_ALIGN == 0
            && next[i].offset % TLSF_MIN_ALIGN == 0
            && next[i].offset >= 0
            && block_end(next[i]) <= slab_size
    ) by {
        if i < k - 1 {
            assert(next[i] == blocks[i]);
        } else if i == k - 1 {
            assert(next[i].offset == blocks[k - 1].offset);
            assert(next[i].size == blocks[k - 1].size + blocks[k].size + blocks[k + 1].size);
        } else {
            assert(next[i] == blocks[i + 2]);
        }
    };
    assert forall|i: int| #![trigger next[i], next[i + 1]] 0 <= i < next.len() - 1 implies (
        block_end(next[i]) == next[i + 1].offset
            && !(next[i].is_free && next[i + 1].is_free)
    ) by {
        if i < k - 2 {
            assert(next[i] == blocks[i] && next[i + 1] == blocks[i + 1]);
        } else if i == k - 2 {
            assert(next[i] == blocks[k - 2]);
            assert(next[i + 1].offset == blocks[k - 1].offset && next[i + 1].is_free);
        } else if i == k - 1 {
            assert(next[i].offset == blocks[k - 1].offset && next[i].size == blocks[k - 1].size + blocks[k].size + blocks[k + 1].size && next[i].is_free);
            assert(next[i + 1] == blocks[k + 2]);
        } else {
            let bidx: int = i + 2;
            assert(next[i] == blocks[bidx] && next[i + 1] == blocks[bidx + 1]);
        }
    };
}

pub proof fn lemma_free_coalesce_left_valid(blocks: Seq<PhysBlock>, slab_size: int, k: int)
    requires
        slab_partition_valid(blocks, slab_size),
        0 < k < blocks.len(),
        !blocks[k].is_free,
        blocks[k - 1].is_free,
        !(k + 1 < blocks.len() && blocks[k + 1].is_free),
    ensures
        slab_partition_valid(free_coalesce_step(blocks, k), slab_size),
{
    let next = free_coalesce_step(blocks, k);
    let km1: int = k - 1;
    assert(blocks[km1 + 1] == blocks[k]);
    assert(block_end(blocks[km1]) == blocks[k].offset);
    if k > 1 {
        let km2: int = k - 2;
        assert(blocks[km2 + 1] == blocks[k - 1]);
        assert(block_end(blocks[km2]) == blocks[k - 1].offset);
        assert(!blocks[km2].is_free);
    }
    if k + 1 < blocks.len() {
        assert(block_end(blocks[k]) == blocks[k + 1].offset);
        assert(!blocks[k + 1].is_free);
    }
    assert(next.len() >= 1 && next[0].offset == 0 && block_end(next.last()) == slab_size);
    assert forall|i: int| 0 <= i < next.len() implies (
        next[i].size >= TLSF_MIN_ALIGN
            && next[i].size % TLSF_MIN_ALIGN == 0
            && next[i].offset % TLSF_MIN_ALIGN == 0
            && next[i].offset >= 0
            && block_end(next[i]) <= slab_size
    ) by {
        if i < k - 1 {
            assert(next[i] == blocks[i]);
        } else if i == k - 1 {
            assert(next[i].offset == blocks[k - 1].offset);
            assert(next[i].size == blocks[k - 1].size + blocks[k].size);
        } else {
            assert(next[i] == blocks[i + 1]);
        }
    };
    assert forall|i: int| #![trigger next[i], next[i + 1]] 0 <= i < next.len() - 1 implies (
        block_end(next[i]) == next[i + 1].offset
            && !(next[i].is_free && next[i + 1].is_free)
    ) by {
        if i < k - 2 {
            assert(next[i] == blocks[i] && next[i + 1] == blocks[i + 1]);
        } else if i == k - 2 {
            assert(next[i] == blocks[k - 2]);
            assert(next[i + 1].offset == blocks[k - 1].offset && next[i + 1].is_free);
        } else if i == k - 1 {
            assert(next[i].offset == blocks[k - 1].offset && next[i].size == blocks[k - 1].size + blocks[k].size && next[i].is_free);
            assert(next[i + 1] == blocks[k + 1]);
        } else {
            let bidx: int = i + 1;
            assert(next[i] == blocks[bidx] && next[i + 1] == blocks[bidx + 1]);
        }
    };
}

pub proof fn lemma_free_coalesce_right_valid(blocks: Seq<PhysBlock>, slab_size: int, k: int)
    requires
        slab_partition_valid(blocks, slab_size),
        0 <= k < blocks.len() - 1,
        !blocks[k].is_free,
        !(k > 0 && blocks[k - 1].is_free),
        blocks[k + 1].is_free,
    ensures
        slab_partition_valid(free_coalesce_step(blocks, k), slab_size),
{
    let next = free_coalesce_step(blocks, k);
    assert(block_end(blocks[k]) == blocks[k + 1].offset);
    if k > 0 {
        let km1: int = k - 1;
        assert(blocks[km1 + 1] == blocks[k]);
        assert(block_end(blocks[km1]) == blocks[k].offset);
        assert(!blocks[km1].is_free);
    }
    if k + 2 < blocks.len() {
        let kp1: int = k + 1;
        assert(blocks[kp1 + 1] == blocks[k + 2]);
        assert(block_end(blocks[kp1]) == blocks[k + 2].offset);
        assert(!blocks[k + 2].is_free);
    }
    assert(next.len() >= 1 && next[0].offset == 0 && block_end(next.last()) == slab_size);
    assert forall|i: int| 0 <= i < next.len() implies (
        next[i].size >= TLSF_MIN_ALIGN
            && next[i].size % TLSF_MIN_ALIGN == 0
            && next[i].offset % TLSF_MIN_ALIGN == 0
            && next[i].offset >= 0
            && block_end(next[i]) <= slab_size
    ) by {
        if i < k {
            assert(next[i] == blocks[i]);
        } else if i == k {
            assert(next[i].offset == blocks[k].offset);
            assert(next[i].size == blocks[k].size + blocks[k + 1].size);
        } else {
            assert(next[i] == blocks[i + 1]);
        }
    };
    assert forall|i: int| #![trigger next[i], next[i + 1]] 0 <= i < next.len() - 1 implies (
        block_end(next[i]) == next[i + 1].offset
            && !(next[i].is_free && next[i + 1].is_free)
    ) by {
        if i < k - 1 {
            assert(next[i] == blocks[i] && next[i + 1] == blocks[i + 1]);
        } else if i == k - 1 {
            assert(next[i] == blocks[k - 1]);
            assert(next[i + 1].offset == blocks[k].offset && next[i + 1].is_free);
        } else if i == k {
            assert(next[i].offset == blocks[k].offset && next[i].size == blocks[k].size + blocks[k + 1].size && next[i].is_free);
            assert(next[i + 1] == blocks[k + 2]);
        } else {
            let bidx: int = i + 1;
            assert(next[i] == blocks[bidx] && next[i + 1] == blocks[bidx + 1]);
        }
    };
}

pub proof fn lemma_free_coalesce_none_valid(blocks: Seq<PhysBlock>, slab_size: int, k: int)
    requires
        slab_partition_valid(blocks, slab_size),
        0 <= k < blocks.len(),
        !blocks[k].is_free,
        !(k > 0 && blocks[k - 1].is_free),
        !(k + 1 < blocks.len() && blocks[k + 1].is_free),
    ensures
        slab_partition_valid(free_coalesce_step(blocks, k), slab_size),
{
    let next = free_coalesce_step(blocks, k);
    if k > 0 {
        let km1: int = k - 1;
        assert(blocks[km1 + 1] == blocks[k]);
        assert(block_end(blocks[km1]) == blocks[k].offset);
    }
    if k + 1 < blocks.len() {
        assert(block_end(blocks[k]) == blocks[k + 1].offset);
    }
    assert(next.len() >= 1 && next[0].offset == 0 && block_end(next.last()) == slab_size);
    assert forall|i: int| 0 <= i < next.len() implies (
        next[i].size >= TLSF_MIN_ALIGN
            && next[i].size % TLSF_MIN_ALIGN == 0
            && next[i].offset % TLSF_MIN_ALIGN == 0
            && next[i].offset >= 0
            && block_end(next[i]) <= slab_size
    ) by {
        if i == k {
            assert(next[i] == PhysBlock { offset: blocks[k].offset, size: blocks[k].size, is_free: true });
        } else {
            assert(next[i] == blocks[i]);
        }
    };
    assert forall|i: int| #![trigger next[i], next[i + 1]] 0 <= i < next.len() - 1 implies (
        block_end(next[i]) == next[i + 1].offset
            && !(next[i].is_free && next[i + 1].is_free)
    ) by {
        if i == k - 1 {
            assert(next[i] == blocks[k - 1]);
            assert(next[i + 1].offset == blocks[k].offset && next[i + 1].is_free);
        } else if i == k {
            assert(next[i].offset == blocks[k].offset && next[i].size == blocks[k].size && next[i].is_free);
            assert(next[i + 1] == blocks[k + 1]);
        } else {
            assert(next[i] == blocks[i] && next[i + 1] == blocks[i + 1]);
        }
    };
}

pub proof fn lemma_free_coalesce_preserves_valid(
    blocks: Seq<PhysBlock>,
    slab_size: int,
    k: int,
)
    requires
        slab_partition_valid(blocks, slab_size),
        0 <= k < blocks.len(),
        !blocks[k].is_free,
    ensures
        slab_partition_valid(free_coalesce_step(blocks, k), slab_size),
        forall|i: int, j: int|
            0 <= i < j < free_coalesce_step(blocks, k).len()
            ==> blocks_disjoint(
                free_coalesce_step(blocks, k)[i],
                free_coalesce_step(blocks, k)[j],
            ),
{
    let merge_left = k > 0 && blocks[k - 1].is_free;
    let merge_right = k + 1 < blocks.len() && blocks[k + 1].is_free;
    if merge_left && merge_right {
        lemma_free_coalesce_both_valid(blocks, slab_size, k);
    } else if merge_left {
        lemma_free_coalesce_left_valid(blocks, slab_size, k);
    } else if merge_right {
        lemma_free_coalesce_right_valid(blocks, slab_size, k);
    } else {
        lemma_free_coalesce_none_valid(blocks, slab_size, k);
    }
    let next = free_coalesce_step(blocks, k);
    assert forall|i: int, j: int| 0 <= i < j < next.len()
        implies blocks_disjoint(next[i], next[j]) by {
        lemma_ordered_partition_no_overlap(next, slab_size, i, j);
    };
}

pub enum TlsfOp {
    Alloc { k: int, req: int },
    Free { k: int },
}

pub open spec fn step_tlsf_safe(blocks: Seq<PhysBlock>, op: TlsfOp) -> Seq<PhysBlock> {
    match op {
        TlsfOp::Alloc { k, req } => {
            if 0 <= k < blocks.len()
                && blocks[k].is_free
                && req >= TLSF_MIN_ALIGN
                && req % TLSF_MIN_ALIGN == 0
                && req <= blocks[k].size
                && (req == blocks[k].size || blocks[k].size - req >= TLSF_MIN_ALIGN)
            {
                alloc_split_step(blocks, k, req)
            } else {
                blocks
            }
        }
        TlsfOp::Free { k } => {
            if 0 <= k < blocks.len() && !blocks[k].is_free {
                free_coalesce_step(blocks, k)
            } else {
                blocks
            }
        }
    }
}

pub open spec fn run_tlsf_trace(trace: Seq<TlsfOp>) -> Seq<PhysBlock>
    decreases trace.len()
{
    if trace.len() == 0 {
        init_virgin_slab(PROGRESSIVE_SLAB_BYTES)
    } else {
        step_tlsf_safe(run_tlsf_trace(trace.drop_last()), trace.last())
    }
}

pub proof fn lemma_tlsf_trace_always_disjoint(trace: Seq<TlsfOp>)
    ensures
        slab_partition_valid(run_tlsf_trace(trace), PROGRESSIVE_SLAB_BYTES),
        forall|i: int, j: int|
            0 <= i < j < run_tlsf_trace(trace).len()
            ==> blocks_disjoint(run_tlsf_trace(trace)[i], run_tlsf_trace(trace)[j]),
    decreases trace.len()
{
    if trace.len() == 0 {
        lemma_virgin_slab_valid();
    } else {
        lemma_tlsf_trace_always_disjoint(trace.drop_last());
        let prev = run_tlsf_trace(trace.drop_last());
        let op = trace.last();
        match op {
            TlsfOp::Alloc { k, req } => {
                if 0 <= k < prev.len()
                    && prev[k].is_free
                    && req >= TLSF_MIN_ALIGN
                    && req % TLSF_MIN_ALIGN == 0
                    && req <= prev[k].size
                    && (req == prev[k].size || prev[k].size - req >= TLSF_MIN_ALIGN)
                {
                    lemma_alloc_split_preserves_valid(prev, PROGRESSIVE_SLAB_BYTES, k, req);
                }
            }
            TlsfOp::Free { k } => {
                if 0 <= k < prev.len() && !prev[k].is_free {
                    lemma_free_coalesce_preserves_valid(prev, PROGRESSIVE_SLAB_BYTES, k);
                }
            }
        }
    }
}

pub fn exec_align_up_256(req: u32) -> (aligned: u32)
    requires
        req > 0,
        req <= 16_777_216u32,
    ensures
        aligned >= req,
        aligned >= 256u32,
        aligned <= 16_777_216u32,
        aligned % 256u32 == 0u32,
{
    let base: u32 = if req < 256u32 { 256u32 } else { req };
    let aligned: u32 = (base + 255u32) & 0xFFFF_FF00u32;
    proof {
        assert(
            aligned >= base
                && aligned <= 16_777_216u32
                && aligned % 256u32 == 0u32
        ) by (bit_vector)
            requires
                base >= 256u32,
                base <= 16_777_216u32,
                aligned == (((base + 255u32) as u32) & 0xFFFF_FF00u32),
        ;
    }
    aligned
}

}