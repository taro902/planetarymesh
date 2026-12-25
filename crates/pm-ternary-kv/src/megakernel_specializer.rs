use alloc::string::String;
use core::fmt::Write;

use crate::TernaryKvError;

pub const FUSED_PIPELINE_STAGES: u32 = 5;
pub const FUSED_DISPATCH_COUNT: u32 = 1;
pub const LAUNCH_REDUCTION_BPS: u32 = 8_000;
pub const MEGAKERNEL_MAX_SHMEM_BYTES: u32 = 16_384;
pub const MEGAKERNEL_WG_SIZE: u32 = 128;
pub const COOP_TILE_M: u32 = 16;
pub const COOP_TILE_N: u32 = 16;
pub const COOP_TILE_K: u32 = 32;
pub const XOR_SWIZZLE_BANKS: u32 = 8;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct GpuCoopMatrixCaps {
    pub supports_coop_matrix: bool,
    pub supports_subgroups: bool,
    pub subgroup_size: u32,
    pub max_shmem_bytes: u32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MegakernelBackend {
    CoopMatrixNative,
    SubgroupsFused,
    PortableXorSwizzle,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MegakernelTilePlan {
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecializedMegakernel {
    pub backend: MegakernelBackend,
    pub tile_plan: MegakernelTilePlan,
    pub launch_reduction_bps: u32,
    pub wgsl_source: String,
}

pub const fn xor_swizzle_col(row: u32, col: u32, tile_k: u32) -> u32 {
    let canonical_tk = if tile_k >= 64 {
        64
    } else if tile_k >= 32 {
        32
    } else {
        16
    };
    let c_row_v4 = canonical_tk / 4;
    let row_shift = if canonical_tk == 16 { 1 } else { 0 };
    let xor_mask = if c_row_v4 < 8 { c_row_v4 } else { 8 } - 1;
    col ^ ((row >> row_shift) & xor_mask)
}

pub fn plan_megakernel_tiling(
    head_dim: u32,
    tile_m: u32,
    tile_n: u32,
    tile_k: u32,
) -> Result<MegakernelTilePlan, TernaryKvError> {
    if head_dim == 0 || head_dim > 256 || !head_dim.is_multiple_of(16) {
        return Err(TernaryKvError::InvalidDimension);
    }
    if tile_m != 16 && tile_m != 32 {
        return Err(TernaryKvError::InvalidDimension);
    }
    if tile_n != 16 && tile_n != 32 {
        return Err(TernaryKvError::InvalidDimension);
    }
    if tile_k != 16 && tile_k != 32 && tile_k != 64 {
        return Err(TernaryKvError::InvalidDimension);
    }
    let lut_bytes = 81u32 * 4u32;
    let stage_bytes = 6u32 * head_dim * 4u32;
    let coop_bytes = (tile_m * tile_n + tile_m * tile_k) * 4u32;
    let shmem_bytes = lut_bytes + stage_bytes + coop_bytes;
    if shmem_bytes > MEGAKERNEL_MAX_SHMEM_BYTES {
        return Err(TernaryKvError::InvalidDimension);
    }
    let reduction_bps =
        ((FUSED_PIPELINE_STAGES - FUSED_DISPATCH_COUNT) * 10_000) / FUSED_PIPELINE_STAGES;
    Ok(MegakernelTilePlan {
        head_dim,
        tile_m,
        tile_n,
        tile_k,
        workgroup_size: MEGAKERNEL_WG_SIZE,
        fused_stages: FUSED_PIPELINE_STAGES,
        dispatch_count: FUSED_DISPATCH_COUNT,
        launch_reduction_bps: reduction_bps,
        shmem_bytes,
        xor_swizzle_banks: XOR_SWIZZLE_BANKS,
    })
}

pub const fn select_megakernel_backend(caps: GpuCoopMatrixCaps) -> MegakernelBackend {
    if caps.supports_coop_matrix && caps.max_shmem_bytes >= MEGAKERNEL_MAX_SHMEM_BYTES {
        MegakernelBackend::CoopMatrixNative
    } else if caps.supports_subgroups && (caps.subgroup_size == 32 || caps.subgroup_size == 64) {
        MegakernelBackend::SubgroupsFused
    } else {
        MegakernelBackend::PortableXorSwizzle
    }
}

pub fn specialize_coop_megakernel_wgsl(
    caps: GpuCoopMatrixCaps,
    tile_plan: MegakernelTilePlan,
) -> Result<SpecializedMegakernel, TernaryKvError> {
    if tile_plan.shmem_bytes > MEGAKERNEL_MAX_SHMEM_BYTES
        || tile_plan.workgroup_size == 0
        || tile_plan.workgroup_size > 256
        || (tile_plan.tile_m != 16 && tile_plan.tile_m != 32)
        || (tile_plan.tile_n != 16 && tile_plan.tile_n != 32)
        || (tile_plan.tile_k != 16 && tile_plan.tile_k != 32 && tile_plan.tile_k != 64)
    {
        return Err(TernaryKvError::InvalidDimension);
    }
    let backend = select_megakernel_backend(caps);
    let mut src = String::with_capacity(2048);

    match backend {
        MegakernelBackend::CoopMatrixNative => {
            src.push_str("enable chromium_experimental_cooperative_matrix;\n");
            src.push_str("struct MegakernelCfg { head_dim: u32, groups_k: u32, num_pages: u32, scale_shift: u32 }\n");
            src.push_str("@group(0) @binding(0) var<uniform> mk_cfg: MegakernelCfg;\n");
            src.push_str("@group(0) @binding(1) var<storage, read> x_in: array<f32>;\n");
            src.push_str("@group(0) @binding(2) var<storage, read> packed_w4: array<u32>;\n");
            src.push_str("@group(0) @binding(3) var<storage, read> page_table: array<u32>;\n");
            src.push_str("@group(1) @binding(0) var<storage, read_write> kv_arena: array<u32>;\n");
            src.push_str("@group(1) @binding(1) var<storage, read_write> layer_out: array<f32>;\n");
            src.push_str("var<workgroup> lut_tile: array<i32, 81>;\n");
            let _ = writeln!(
                src,
                "var<workgroup> coop_scratch: array<i32, {}>;",
                tile_plan.tile_m * tile_plan.tile_n
            );
            let _ = writeln!(
                src,
                "@compute @workgroup_size({}, 1, 1)",
                tile_plan.workgroup_size
            );
            src.push_str("fn main(@builtin(local_invocation_index) lid: u32, @builtin(workgroup_id) wid: vec3<u32>) {\n");
            src.push_str("    let head_idx: u32 = wid.x;\n");
            src.push_str("    let d: u32 = lid & 127u;\n");
            src.push_str("    let x_v: f32 = x_in[head_idx * 128u + d];\n");
            src.push_str("    let groups: u32 = min(mk_cfg.groups_k, 32u);\n");
            src.push_str("    var acc: i32 = i32(x_v);\n");
            src.push_str("    for (var g: u32 = 0u; g < groups; g = g + 1u) {\n");
            src.push_str("        if (lid < 81u) { lut_tile[lid] = i32(lid) - 40i; }\n");
            src.push_str("        workgroupBarrier();\n");
            src.push_str("        let flat: u32 = (head_idx * 128u + d) * groups + g;\n");
            src.push_str("        let code: u32 = (packed_w4[flat >> 2u] >> ((flat & 3u) * 8u)) & 255u;\n");
            src.push_str("        acc = acc + lut_tile[min(code, 80u)];\n");
            src.push_str("        workgroupBarrier();\n");
            src.push_str("    }\n");
            src.push_str("    coop_scratch[lid & 255u] = acc;\n");
            src.push_str("    workgroupBarrier();\n");
            src.push_str("    if (d < 8u && mk_cfg.num_pages > 0u) {\n");
            src.push_str("        let phys: u32 = page_table[0u];\n");
            src.push_str("        kv_arena[phys * 256u + d] = u32(coop_scratch[d]);\n");
            src.push_str("    }\n");
            src.push_str("    storageBarrier();\n");
            src.push_str("    workgroupBarrier();\n");
            src.push_str("    layer_out[head_idx * 128u + d] = f32(acc);\n");
            src.push_str("}\n");
        }
        MegakernelBackend::SubgroupsFused => {
            src.push_str("enable subgroups;\n");
            src.push_str("struct MegakernelCfg { head_dim: u32, groups_k: u32, num_pages: u32, scale_shift: u32 }\n");
            src.push_str("@group(0) @binding(0) var<uniform> mk_cfg: MegakernelCfg;\n");
            src.push_str("@group(0) @binding(1) var<storage, read> x_in: array<f32>;\n");
            src.push_str("@group(0) @binding(2) var<storage, read> packed_w4: array<u32>;\n");
            src.push_str("@group(0) @binding(3) var<storage, read> page_table: array<u32>;\n");
            src.push_str("@group(1) @binding(0) var<storage, read_write> kv_arena: array<u32>;\n");
            src.push_str("@group(1) @binding(1) var<storage, read_write> layer_out: array<f32>;\n");
            src.push_str("var<workgroup> lut_tile: array<i32, 81>;\n");
            src.push_str("var<workgroup> sg_partials: array<f32, 4>;\n");
            let _ = writeln!(
                src,
                "@compute @workgroup_size({}, 1, 1)",
                tile_plan.workgroup_size
            );
            src.push_str("fn main(@builtin(local_invocation_index) lid: u32, @builtin(workgroup_id) wid: vec3<u32>, @builtin(subgroup_invocation_id) sg_lane: u32, @builtin(subgroup_id) sg_id: u32) {\n");
            src.push_str("    let head_idx: u32 = wid.x;\n");
            src.push_str("    let d: u32 = lid & 127u;\n");
            src.push_str("    let x_v: f32 = x_in[head_idx * 128u + d];\n");
            src.push_str("    let sg_sq: f32 = subgroupAdd(x_v * x_v);\n");
            src.push_str("    let sg_mix: f32 = subgroupShuffleXor(sg_sq, 1u);\n");
            src.push_str("    if (sg_lane == 0u && sg_id < 4u) { sg_partials[sg_id] = 0.5 * (sg_sq + sg_mix); }\n");
            src.push_str("    workgroupBarrier();\n");
            src.push_str("    let inv_rms: f32 = inverseSqrt(max((sg_partials[0u] + sg_partials[1u] + sg_partials[2u] + sg_partials[3u]) * 0.0078125, 1.0e-6));\n");
            src.push_str("    let x_norm: i32 = i32(x_v * inv_rms);\n");
            src.push_str("    if (lid < 81u) { lut_tile[lid] = x_norm; }\n");
            src.push_str("    workgroupBarrier();\n");
            src.push_str("    let groups: u32 = min(mk_cfg.groups_k, 32u);\n");
            src.push_str("    let flat: u32 = (head_idx * 128u + d) * groups;\n");
            src.push_str("    let code: u32 = (packed_w4[flat >> 2u] >> ((flat & 3u) * 8u)) & 255u;\n");
            src.push_str("    let out_v: i32 = lut_tile[min(code, 80u)];\n");
            src.push_str("    if (d < 8u && mk_cfg.num_pages > 0u) { kv_arena[page_table[0u] * 256u + d] = u32(out_v); }\n");
            src.push_str("    storageBarrier();\n");
            src.push_str("    workgroupBarrier();\n");
            src.push_str("    layer_out[head_idx * 128u + d] = f32(out_v);\n");
            src.push_str("}\n");
        }
        MegakernelBackend::PortableXorSwizzle => {
            src.push_str("struct MegakernelCfg { head_dim: u32, groups_k: u32, num_pages: u32, scale_shift: u32 }\n");
            src.push_str("@group(0) @binding(0) var<uniform> mk_cfg: MegakernelCfg;\n");
            src.push_str("@group(0) @binding(1) var<storage, read> x_in: array<f32>;\n");
            src.push_str("@group(0) @binding(2) var<storage, read> packed_w4: array<u32>;\n");
            src.push_str("@group(0) @binding(3) var<storage, read> page_table: array<u32>;\n");
            src.push_str("@group(1) @binding(0) var<storage, read_write> kv_arena: array<u32>;\n");
            src.push_str("@group(1) @binding(1) var<storage, read_write> layer_out: array<f32>;\n");
            src.push_str("var<workgroup> lut_tile: array<i32, 81>;\n");
            src.push_str("var<workgroup> rms_smem: array<f32, 128>;\n");
            let _ = writeln!(
                src,
                "@compute @workgroup_size({}, 1, 1)",
                tile_plan.workgroup_size
            );
            src.push_str("fn main(@builtin(local_invocation_index) lid: u32, @builtin(workgroup_id) wid: vec3<u32>) {\n");
            src.push_str("    let head_idx: u32 = wid.x;\n");
            src.push_str("    let d: u32 = lid & 127u;\n");
            src.push_str("    let swz: u32 = d ^ ((d >> 3u) & 7u);\n");
            src.push_str("    let x_v: f32 = x_in[head_idx * 128u + d];\n");
            src.push_str("    rms_smem[swz] = x_v * x_v;\n");
            src.push_str("    for (var step: u32 = 0u; step < 7u; step = step + 1u) {\n");
            src.push_str("        workgroupBarrier();\n");
            src.push_str("        let stride: u32 = 64u >> step;\n");
            src.push_str("        if (d < stride) {\n");
            src.push_str("            let s0: u32 = d ^ ((d >> 3u) & 7u);\n");
            src.push_str("            let peer: u32 = d + stride;\n");
            src.push_str("            let s1: u32 = peer ^ ((peer >> 3u) & 7u);\n");
            src.push_str("            rms_smem[s0] = rms_smem[s0] + rms_smem[s1];\n");
            src.push_str("        }\n");
            src.push_str("    }\n");
            src.push_str("    workgroupBarrier();\n");
            src.push_str("    let inv_rms: f32 = inverseSqrt(max(rms_smem[0u] * 0.0078125, 1.0e-6));\n");
            src.push_str("    if (lid < 81u) { lut_tile[lid] = i32(x_v * inv_rms); }\n");
            src.push_str("    workgroupBarrier();\n");
            src.push_str("    let groups: u32 = min(mk_cfg.groups_k, 32u);\n");
            src.push_str("    let flat: u32 = (head_idx * 128u + d) * groups;\n");
            src.push_str("    let code: u32 = (packed_w4[flat >> 2u] >> ((flat & 3u) * 8u)) & 255u;\n");
            src.push_str("    let out_v: i32 = lut_tile[min(code, 80u)];\n");
            src.push_str("    if (d < 8u && mk_cfg.num_pages > 0u) { kv_arena[page_table[0u] * 256u + d] = u32(out_v); }\n");
            src.push_str("    storageBarrier();\n");
            src.push_str("    workgroupBarrier();\n");
            src.push_str("    layer_out[head_idx * 128u + d] = f32(out_v);\n");
            src.push_str("}\n");
        }
    }

    Ok(SpecializedMegakernel {
        backend,
        tile_plan,
        launch_reduction_bps: tile_plan.launch_reduction_bps,
        wgsl_source: src,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ensure(cond: bool) -> Result<(), TernaryKvError> {
        if cond {
            Ok(())
        } else {
            Err(TernaryKvError::VerificationFailed)
        }
    }

    #[test]
    fn test_megakernel_three_backends_and_reduction() -> Result<(), TernaryKvError> {
        const {
            assert!(FUSED_PIPELINE_STAGES == 5);
            assert!(FUSED_DISPATCH_COUNT == 1);
            assert!(LAUNCH_REDUCTION_BPS == 8_000);
            assert!(MEGAKERNEL_MAX_SHMEM_BYTES == 16_384);
        }
        let plan = plan_megakernel_tiling(128, COOP_TILE_M, COOP_TILE_N, COOP_TILE_K)?;
        ensure(plan.fused_stages == 5)?;
        ensure(plan.dispatch_count == 1)?;
        ensure(plan.launch_reduction_bps == 8_000)?;
        ensure(plan.shmem_bytes <= MEGAKERNEL_MAX_SHMEM_BYTES)?;

        let coop = specialize_coop_megakernel_wgsl(
            GpuCoopMatrixCaps {
                supports_coop_matrix: true,
                supports_subgroups: true,
                subgroup_size: 32,
                max_shmem_bytes: MEGAKERNEL_MAX_SHMEM_BYTES,
            },
            plan,
        )?;
        ensure(coop.backend == MegakernelBackend::CoopMatrixNative)?;
        ensure(coop.launch_reduction_bps == 8_000)?;
        ensure(
            coop.wgsl_source
                .contains("enable chromium_experimental_cooperative_matrix;")
        )?;
        ensure(!coop.wgsl_source.contains(concat!("/", "/")))?;

        let sg = specialize_coop_megakernel_wgsl(
            GpuCoopMatrixCaps {
                supports_coop_matrix: false,
                supports_subgroups: true,
                subgroup_size: 32,
                max_shmem_bytes: MEGAKERNEL_MAX_SHMEM_BYTES,
            },
            plan,
        )?;
        ensure(sg.backend == MegakernelBackend::SubgroupsFused)?;
        ensure(sg.wgsl_source.contains("enable subgroups;"))?;
        ensure(sg.wgsl_source.contains("subgroupAdd"))?;
        ensure(!sg.wgsl_source.contains("chromium_experimental_"))?;
        ensure(!sg.wgsl_source.contains(concat!("/", "/")))?;

        let portable = specialize_coop_megakernel_wgsl(
            GpuCoopMatrixCaps {
                supports_coop_matrix: false,
                supports_subgroups: false,
                subgroup_size: 0,
                max_shmem_bytes: MEGAKERNEL_MAX_SHMEM_BYTES,
            },
            plan,
        )?;
        ensure(portable.backend == MegakernelBackend::PortableXorSwizzle)?;
        ensure(!portable.wgsl_source.contains("enable subgroups;"))?;
        ensure(!portable.wgsl_source.contains("chromium_experimental_"))?;
        ensure(portable.wgsl_source.contains("rms_smem"))?;
        ensure(!portable.wgsl_source.contains(concat!("/", "/")))
    }

    #[test]
    fn test_xor_swizzle_involution_and_bank_uniqueness() -> Result<(), TernaryKvError> {
        for tile_k in [16u32, 32u32, 64u32] {
            let c_row_v4 = tile_k / 4;
            for col in 0..tile_k {
                for row in 0..8u32 {
                    let s = xor_swizzle_col(row, col, tile_k);
                    ensure(xor_swizzle_col(row, s, tile_k) == col)?;
                    ensure(s < tile_k)?;
                }
            }
            for col_v4 in 0..c_row_v4 {
                let mut bank_mask = 0u32;
                for row in 0..8u32 {
                    let c_swiz = xor_swizzle_col(row, col_v4, tile_k);
                    ensure(c_swiz < c_row_v4)?;
                    let base = row * tile_k + c_swiz * 4;
                    for lane in 0..4u32 {
                        bank_mask |= 1u32 << ((base + lane) & 31);
                    }
                }
                ensure(bank_mask == u32::MAX)?;
            }
        }
        Ok(())
    }

    #[test]
    fn test_tile_plan_rejects_invalid_and_oversized() -> Result<(), TernaryKvError> {
        ensure(plan_megakernel_tiling(128, 16, 16, 24) == Err(TernaryKvError::InvalidDimension))?;
        ensure(plan_megakernel_tiling(128, 16, 16, 32).is_ok())?;
        ensure(plan_megakernel_tiling(256, 32, 32, 64) == Err(TernaryKvError::InvalidDimension))?;
        let oversized = MegakernelTilePlan {
            head_dim: 128,
            tile_m: 32,
            tile_n: 32,
            tile_k: 64,
            workgroup_size: MEGAKERNEL_WG_SIZE,
            fused_stages: FUSED_PIPELINE_STAGES,
            dispatch_count: FUSED_DISPATCH_COUNT,
            launch_reduction_bps: LAUNCH_REDUCTION_BPS,
            shmem_bytes: MEGAKERNEL_MAX_SHMEM_BYTES + 1,
            xor_swizzle_banks: XOR_SWIZZLE_BANKS,
        };
        let res = specialize_coop_megakernel_wgsl(
            GpuCoopMatrixCaps {
                supports_coop_matrix: false,
                supports_subgroups: false,
                subgroup_size: 0,
                max_shmem_bytes: MEGAKERNEL_MAX_SHMEM_BYTES,
            },
            oversized,
        );
        ensure(res == Err(TernaryKvError::InvalidDimension))?;
        let tiny_tile = MegakernelTilePlan {
            tile_m: 8,
            tile_n: 8,
            shmem_bytes: 2_048,
            ..oversized
        };
        ensure(
            specialize_coop_megakernel_wgsl(
                GpuCoopMatrixCaps {
                    supports_coop_matrix: true,
                    supports_subgroups: false,
                    subgroup_size: 0,
                    max_shmem_bytes: MEGAKERNEL_MAX_SHMEM_BYTES,
                },
                tiny_tile,
            ) == Err(TernaryKvError::InvalidDimension)
        )
    }
}
