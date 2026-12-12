use vstd::prelude::*;

verus! {

pub spec const FUSED_PIPELINE_STAGES: nat = 5;
pub spec const FUSED_DISPATCH_COUNT: nat = 1;
pub spec const LAUNCH_REDUCTION_BPS: nat = 8_000;
pub spec const MEGAKERNEL_MAX_SHMEM_BYTES: nat = 16_384;
pub spec const MEGAKERNEL_WG_SIZE: nat = 128;
pub spec const COOP_TILE_M: nat = 16;
pub spec const COOP_TILE_N: nat = 16;
pub spec const COOP_TILE_K: nat = 32;
pub spec const XOR_SWIZZLE_BANKS: nat = 8;

#[derive(Copy, Clone)]
pub struct GpuCoopMatrixCapsSpec {
    pub supports_coop_matrix: bool,
    pub supports_subgroups: bool,
    pub subgroup_size: u32,
    pub max_shmem_bytes: u32,
}

#[derive(Copy, Clone)]
pub struct MegakernelTilePlanSpec {
    pub head_dim: u32,
    pub tile_m: u32,
    pub tile_n: u32,
    pub tile_k: u32,
    pub workgroup_size: u32,
    pub fused_stages: u32,
    pub dispatch_count: u32,
    pub launch_reduction_bps: u32,
    pub shmem_bytes: u32,
    pub xor_swizzle_banks: u32,
}

pub open spec fn megakernel_shmem_bytes_spec(
    head_dim: nat,
    tile_m: nat,
    tile_n: nat,
    tile_k: nat,
) -> nat {
    81nat * 4nat
        + 6nat * head_dim * 4nat
        + (tile_m * tile_n + tile_m * tile_k) * 4nat
}

pub open spec fn tile_plan_valid_spec(
    head_dim: nat,
    tile_m: nat,
    tile_n: nat,
    tile_k: nat,
) -> bool {
    head_dim > 0nat
        && head_dim <= 256nat
        && head_dim % 16nat == 0nat
        && (tile_m == 16nat || tile_m == 32nat)
        && (tile_n == 16nat || tile_n == 32nat)
        && (tile_k == 16nat || tile_k == 32nat || tile_k == 64nat)
        && megakernel_shmem_bytes_spec(head_dim, tile_m, tile_n, tile_k)
            <= MEGAKERNEL_MAX_SHMEM_BYTES
}

pub open spec fn xor_swizzle_col_spec(row: u32, col: u32, tile_k: u32) -> u32 {
    if tile_k >= 64u32 {
        col ^ (row & 7u32)
    } else if tile_k >= 32u32 {
        col ^ (row & 7u32)
    } else {
        col ^ ((row >> 1u32) & 3u32)
    }
}

pub open spec fn swizzle_pair_eq_spec(row: u32, c1: u32, c2: u32, tile_k: u32) -> bool {
    xor_swizzle_col_spec(row, c1, tile_k) == xor_swizzle_col_spec(row, c2, tile_k)
}

pub open spec fn is_swizzle_preimage_spec(row: u32, x: u32, y: u32, tile_k: u32) -> bool {
    x < tile_k / 4u32 && xor_swizzle_col_spec(row, x, tile_k) == y
}

pub open spec fn has_swizzle_preimage_spec(row: u32, y: u32, tile_k: u32) -> bool {
    exists|x: u32| #[trigger] is_swizzle_preimage_spec(row, x, y, tile_k)
}

pub proof fn lemma_megakernel_5_to_1_launch_reduction_8000_bps(num_layers: nat)
    requires
        num_layers > 0nat,
    ensures
        (((FUSED_PIPELINE_STAGES - FUSED_DISPATCH_COUNT) as nat) * 10_000nat) / FUSED_PIPELINE_STAGES
            == LAUNCH_REDUCTION_BPS,
        ((num_layers * FUSED_PIPELINE_STAGES - num_layers * FUSED_DISPATCH_COUNT) as nat) * 10_000nat
            == (num_layers * FUSED_PIPELINE_STAGES) * LAUNCH_REDUCTION_BPS,
        80nat * FUSED_PIPELINE_STAGES == 400nat,
        80nat * FUSED_DISPATCH_COUNT == 80nat,
{
    assert((((5nat - 1nat) as nat) * 10_000nat) / 5nat == 8_000nat);
    assert(((num_layers * 5nat - num_layers * 1nat) as nat) * 10_000nat == num_layers * 40_000nat);
    assert((num_layers * 5nat) * 8_000nat == num_layers * 40_000nat);
}

pub proof fn lemma_canonical_coop_tile_shmem_within_16384()
    ensures
        tile_plan_valid_spec(128nat, COOP_TILE_M, COOP_TILE_N, COOP_TILE_K),
        megakernel_shmem_bytes_spec(128nat, COOP_TILE_M, COOP_TILE_N, COOP_TILE_K) == 6_468nat,
        megakernel_shmem_bytes_spec(128nat, COOP_TILE_M, COOP_TILE_N, COOP_TILE_K)
            <= MEGAKERNEL_MAX_SHMEM_BYTES,
        megakernel_shmem_bytes_spec(256nat, 32nat, 32nat, 32nat) == 14_660nat,
        megakernel_shmem_bytes_spec(256nat, 32nat, 32nat, 32nat) <= MEGAKERNEL_MAX_SHMEM_BYTES,
{
}

pub proof fn lemma_tile_2d_index_oob_free(row: nat, col: nat, rows: nat, stride: nat)
    requires
        row < rows,
        col < stride,
    ensures
        row * stride + col < rows * stride,
{
    assert((row + 1nat) * stride <= rows * stride) by (nonlinear_arith)
        requires
            row + 1nat <= rows,
    ;
    assert(row * stride + stride == (row + 1nat) * stride) by (nonlinear_arith);
}

pub proof fn lemma_megakernel_head_and_lut4_stride_bounds(
    head_idx: nat,
    num_heads: nat,
    d: nat,
    g: nat,
    groups: nat,
    phys_page: nat,
    max_pages: nat,
)
    requires
        head_idx < num_heads,
        d < MEGAKERNEL_WG_SIZE,
        g < groups,
        groups <= 32nat,
        phys_page < max_pages,
    ensures
        head_idx * MEGAKERNEL_WG_SIZE + d < num_heads * MEGAKERNEL_WG_SIZE,
        (head_idx * MEGAKERNEL_WG_SIZE + d) * groups + g
            < (num_heads * MEGAKERNEL_WG_SIZE) * groups,
        d < 8nat ==> phys_page * 256nat + d < max_pages * 256nat,
{
    lemma_tile_2d_index_oob_free(head_idx, d, num_heads, MEGAKERNEL_WG_SIZE);
    lemma_tile_2d_index_oob_free(
        head_idx * MEGAKERNEL_WG_SIZE + d,
        g,
        num_heads * MEGAKERNEL_WG_SIZE,
        groups,
    );
    if d < 8nat {
        lemma_tile_2d_index_oob_free(phys_page, d, max_pages, 256nat);
    }
}

pub proof fn lemma_xor_swizzle_vec4_bounds_and_involution(row: u32, col: u32, tile_k: u32)
    requires
        tile_k == 16u32 || tile_k == 32u32 || tile_k == 64u32,
        col < tile_k / 4u32,
    ensures
        xor_swizzle_col_spec(row, col, tile_k) < tile_k / 4u32,
        xor_swizzle_col_spec(row, xor_swizzle_col_spec(row, col, tile_k), tile_k) == col,
{
    if tile_k == 16u32 {
        assert(col < 4u32 ==> (col ^ ((row >> 1u32) & 3u32)) < 4u32) by (bit_vector);
        assert(((col ^ ((row >> 1u32) & 3u32)) ^ ((row >> 1u32) & 3u32)) == col) by (bit_vector);
    } else if tile_k == 32u32 {
        assert(col < 8u32 ==> (col ^ (row & 7u32)) < 8u32) by (bit_vector);
        assert(((col ^ (row & 7u32)) ^ (row & 7u32)) == col) by (bit_vector);
    } else {
        assert(col < 16u32 ==> (col ^ (row & 7u32)) < 16u32) by (bit_vector);
        assert(((col ^ (row & 7u32)) ^ (row & 7u32)) == col) by (bit_vector);
    }
}

pub proof fn lemma_xor_swizzle_scalar_bounds_and_involution(row: u32, col: u32, tile_k: u32)
    requires
        tile_k == 16u32 || tile_k == 32u32 || tile_k == 64u32,
        col < tile_k,
    ensures
        xor_swizzle_col_spec(row, col, tile_k) < tile_k,
        xor_swizzle_col_spec(row, xor_swizzle_col_spec(row, col, tile_k), tile_k) == col,
{
    if tile_k == 16u32 {
        assert(col < 16u32 ==> (col ^ ((row >> 1u32) & 3u32)) < 16u32) by (bit_vector);
        assert(((col ^ ((row >> 1u32) & 3u32)) ^ ((row >> 1u32) & 3u32)) == col) by (bit_vector);
    } else if tile_k == 32u32 {
        assert(col < 32u32 ==> (col ^ (row & 7u32)) < 32u32) by (bit_vector);
        assert(((col ^ (row & 7u32)) ^ (row & 7u32)) == col) by (bit_vector);
    } else {
        assert(col < 64u32 ==> (col ^ (row & 7u32)) < 64u32) by (bit_vector);
        assert(((col ^ (row & 7u32)) ^ (row & 7u32)) == col) by (bit_vector);
    }
}

pub proof fn lemma_xor_swizzle_bijection_for_tile_k(row: u32, tile_k: u32)
    requires
        tile_k == 16u32 || tile_k == 32u32 || tile_k == 64u32,
    ensures
        forall|c: u32|
            c < tile_k / 4u32 ==>
                #[trigger] xor_swizzle_col_spec(row, c, tile_k) < tile_k / 4u32
                    && xor_swizzle_col_spec(row, xor_swizzle_col_spec(row, c, tile_k), tile_k) == c,
        forall|c1: u32, c2: u32|
            c1 < tile_k / 4u32 && c2 < tile_k / 4u32
                && #[trigger] swizzle_pair_eq_spec(row, c1, c2, tile_k) ==>
                c1 == c2,
        forall|y: u32|
            y < tile_k / 4u32 ==>
                #[trigger] has_swizzle_preimage_spec(row, y, tile_k),
{
    assert forall|c: u32| c < tile_k / 4u32 implies
        #[trigger] xor_swizzle_col_spec(row, c, tile_k) < tile_k / 4u32
            && xor_swizzle_col_spec(row, xor_swizzle_col_spec(row, c, tile_k), tile_k) == c by {
        lemma_xor_swizzle_vec4_bounds_and_involution(row, c, tile_k);
    };

    assert forall|c1: u32, c2: u32|
        c1 < tile_k / 4u32 && c2 < tile_k / 4u32
            && #[trigger] swizzle_pair_eq_spec(row, c1, c2, tile_k)
        implies c1 == c2 by {
        lemma_xor_swizzle_vec4_bounds_and_involution(row, c1, tile_k);
        lemma_xor_swizzle_vec4_bounds_and_involution(row, c2, tile_k);
    };

    assert forall|y: u32| y < tile_k / 4u32 implies
        #[trigger] has_swizzle_preimage_spec(row, y, tile_k) by {
        lemma_xor_swizzle_vec4_bounds_and_involution(row, y, tile_k);
        let w: u32 = xor_swizzle_col_spec(row, y, tile_k);
        assert(is_swizzle_preimage_spec(row, w, y, tile_k));
    };
}

pub fn exec_xor_swizzle_col(row: u32, col: u32, tile_k: u32) -> (swz: u32)
    requires
        tile_k == 16u32 || tile_k == 32u32 || tile_k == 64u32,
        col < tile_k,
    ensures
        swz == xor_swizzle_col_spec(row, col, tile_k),
        swz < tile_k,
{
    let canonical_tk: u32 = if tile_k >= 64u32 {
        64u32
    } else if tile_k >= 32u32 {
        32u32
    } else {
        16u32
    };
    let c_row_v4: u32 = canonical_tk / 4u32;
    let row_shift: u32 = if canonical_tk == 16u32 { 1u32 } else { 0u32 };
    let capped: u32 = if c_row_v4 < 8u32 { c_row_v4 } else { 8u32 };
    let xor_mask: u32 = capped - 1u32;
    let swz: u32 = col ^ ((row >> row_shift) & xor_mask);
    proof {
        assert(((row >> 0u32) & 7u32) == (row & 7u32)) by (bit_vector);
        lemma_xor_swizzle_scalar_bounds_and_involution(row, col, tile_k);
    }
    swz
}

pub fn exec_plan_megakernel_tiling(
    head_dim: u32,
    tile_m: u32,
    tile_n: u32,
    tile_k: u32,
) -> (res: (bool, MegakernelTilePlanSpec))
    ensures
        res.0 == tile_plan_valid_spec(
            head_dim as nat,
            tile_m as nat,
            tile_n as nat,
            tile_k as nat,
        ),
        res.0 ==> (
            (res.1.shmem_bytes as nat)
                == megakernel_shmem_bytes_spec(
                    head_dim as nat,
                    tile_m as nat,
                    tile_n as nat,
                    tile_k as nat,
                )
            && (res.1.shmem_bytes as nat) <= MEGAKERNEL_MAX_SHMEM_BYTES
            && (res.1.workgroup_size as nat) == MEGAKERNEL_WG_SIZE
            && (res.1.fused_stages as nat) == FUSED_PIPELINE_STAGES
            && (res.1.dispatch_count as nat) == FUSED_DISPATCH_COUNT
            && (res.1.launch_reduction_bps as nat) == LAUNCH_REDUCTION_BPS
            && (res.1.xor_swizzle_banks as nat) == XOR_SWIZZLE_BANKS
        ),
{
    let zero_plan = MegakernelTilePlanSpec {
        head_dim: 0u32,
        tile_m: 0u32,
        tile_n: 0u32,
        tile_k: 0u32,
        workgroup_size: 0u32,
        fused_stages: 0u32,
        dispatch_count: 0u32,
        launch_reduction_bps: 0u32,
        shmem_bytes: 0u32,
        xor_swizzle_banks: 0u32,
    };
    if head_dim == 0u32 || head_dim > 256u32 || (head_dim % 16u32) != 0u32 {
        return (false, zero_plan);
    }
    if tile_m != 16u32 && tile_m != 32u32 {
        return (false, zero_plan);
    }
    if tile_n != 16u32 && tile_n != 32u32 {
        return (false, zero_plan);
    }
    if tile_k != 16u32 && tile_k != 32u32 && tile_k != 64u32 {
        return (false, zero_plan);
    }
    proof {
        assert(6u32 * head_dim <= 1_536u32 && (6u32 * head_dim) * 4u32 <= 6_144u32)
            by (nonlinear_arith)
            requires
                head_dim <= 256u32,
        ;
        assert(tile_m * tile_n <= 1_024u32 && tile_m * tile_k <= 2_048u32)
            by (nonlinear_arith)
            requires
                tile_m <= 32u32,
                tile_n <= 32u32,
                tile_k <= 64u32,
        ;
    }
    let lut_bytes: u32 = 81u32 * 4u32;
    let stage_bytes: u32 = 6u32 * head_dim * 4u32;
    let coop_bytes: u32 = (tile_m * tile_n + tile_m * tile_k) * 4u32;
    let shmem_bytes: u32 = lut_bytes + stage_bytes + coop_bytes;
    if shmem_bytes > 16_384u32 {
        return (false, zero_plan);
    }
    let reduction_bps: u32 = ((5u32 - 1u32) * 10_000u32) / 5u32;
    (
        true,
        MegakernelTilePlanSpec {
            head_dim,
            tile_m,
            tile_n,
            tile_k,
            workgroup_size: 128u32,
            fused_stages: 5u32,
            dispatch_count: 1u32,
            launch_reduction_bps: reduction_bps,
            shmem_bytes,
            xor_swizzle_banks: 8u32,
        },
    )
}

}

fn main() {}
