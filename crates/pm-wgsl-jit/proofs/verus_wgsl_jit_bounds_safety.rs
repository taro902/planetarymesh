use vstd::prelude::*;

verus! {

pub open spec fn xor_swizzle_tk16(row: u32, col: u32) -> u32 {
    col ^ ((row >> 1u32) & 3u32)
}

pub open spec fn xor_swizzle_tk32_64(row: u32, col: u32) -> u32 {
    col ^ (row & 7u32)
}

pub open spec fn schedule_valid(
    tile_m: nat,
    tile_n: nat,
    tile_k: nat,
    elem_bytes: nat,
    shared_limit: nat,
    regs_used: nat,
    max_regs: nat,
    k_split: nat,
) -> bool {
    (tile_k == 16 || tile_k == 32 || tile_k == 64)
        && tile_m > 0
        && tile_n > 0
        && (tile_m * tile_k + tile_k * tile_n) * elem_bytes <= shared_limit
        && regs_used <= max_regs
        && k_split <= 8192
}

pub proof fn lemma_xor_swizzle_tk16_bounds_and_involution(row: u32, col: u32)
    requires
        col < 4u32,
    ensures
        xor_swizzle_tk16(row, col) < 4u32,
        xor_swizzle_tk16(row, xor_swizzle_tk16(row, col)) == col,
{
    assert(col < 4u32 ==> (col ^ ((row >> 1u32) & 3u32)) < 4u32) by (bit_vector);
    assert(((col ^ ((row >> 1u32) & 3u32)) ^ ((row >> 1u32) & 3u32)) == col) by (bit_vector);
}

pub proof fn lemma_xor_swizzle_tk32_bounds_and_involution(row: u32, col: u32)
    requires
        col < 8u32,
    ensures
        xor_swizzle_tk32_64(row, col) < 8u32,
        xor_swizzle_tk32_64(row, xor_swizzle_tk32_64(row, col)) == col,
{
    assert(col < 8u32 ==> (col ^ (row & 7u32)) < 8u32) by (bit_vector);
    assert(((col ^ (row & 7u32)) ^ (row & 7u32)) == col) by (bit_vector);
}

pub proof fn lemma_xor_swizzle_tk64_bounds_and_involution(row: u32, col: u32)
    requires
        col < 16u32,
    ensures
        xor_swizzle_tk32_64(row, col) < 16u32,
        xor_swizzle_tk32_64(row, xor_swizzle_tk32_64(row, col)) == col,
{
    assert(col < 16u32 ==> (col ^ (row & 7u32)) < 16u32) by (bit_vector);
    assert(((col ^ (row & 7u32)) ^ (row & 7u32)) == col) by (bit_vector);
}

pub proof fn lemma_shared_linear_index_in_bounds(row: nat, swz_col: nat, tile_m: nat, c_row: nat)
    requires
        row < tile_m,
        swz_col < c_row,
    ensures
        row * c_row + swz_col < tile_m * c_row,
{
    assert((row + 1) * c_row <= tile_m * c_row) by (nonlinear_arith)
        requires
            row < tile_m,
            swz_col < c_row,
    ;
    assert(row * c_row + c_row == (row + 1) * c_row) by (nonlinear_arith);
}

pub enum UniformitySpec {
    Uniform,
    NonUniform,
}

pub enum StmtSpec {
    Local,
    Barrier,
    Branch { cond_uniform: bool, body: Box<StmtSpec> },
    Seq { first: Box<StmtSpec>, second: Box<StmtSpec> },
}

pub open spec fn check_uniform(ctx: UniformitySpec, s: StmtSpec) -> bool
    decreases s,
{
    match s {
        StmtSpec::Local => true,
        StmtSpec::Barrier => matches!(ctx, UniformitySpec::Uniform),
        StmtSpec::Branch { cond_uniform, body } => {
            let next_ctx = if cond_uniform && matches!(ctx, UniformitySpec::Uniform) {
                UniformitySpec::Uniform
            } else {
                UniformitySpec::NonUniform
            };
            check_uniform(next_ctx, *body)
        }
        StmtSpec::Seq { first, second } => {
            check_uniform(ctx, *first) && check_uniform(ctx, *second)
        }
    }
}

pub open spec fn contains_barrier(s: StmtSpec) -> bool
    decreases s,
{
    match s {
        StmtSpec::Local => false,
        StmtSpec::Barrier => true,
        StmtSpec::Branch { cond_uniform: _, body } => contains_barrier(*body),
        StmtSpec::Seq { first, second } => contains_barrier(*first) || contains_barrier(*second),
    }
}

pub proof fn lemma_nonuniform_checked_has_no_barrier(s: StmtSpec)
    requires
        check_uniform(UniformitySpec::NonUniform, s),
    ensures
        !contains_barrier(s),
    decreases s,
{
    match s {
        StmtSpec::Local => {}
        StmtSpec::Barrier => {}
        StmtSpec::Branch { cond_uniform: _, body } => {
            lemma_nonuniform_checked_has_no_barrier(*body);
        }
        StmtSpec::Seq { first, second } => {
            lemma_nonuniform_checked_has_no_barrier(*first);
            lemma_nonuniform_checked_has_no_barrier(*second);
        }
    }
}

pub proof fn lemma_schedule_bounds_hold(
    tile_m: nat,
    tile_n: nat,
    tile_k: nat,
    elem_bytes: nat,
    shared_limit: nat,
    regs_used: nat,
    max_regs: nat,
    k_split: nat,
)
    requires
        schedule_valid(tile_m, tile_n, tile_k, elem_bytes, shared_limit, regs_used, max_regs, k_split),
    ensures
        (tile_m * tile_k + tile_k * tile_n) * elem_bytes <= shared_limit,
        regs_used <= max_regs,
        k_split <= 8192,
{
}

}