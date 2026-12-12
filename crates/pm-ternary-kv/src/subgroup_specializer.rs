use alloc::string::String;

use crate::{
    SUBGROUP_ENABLED_BARRIERS, SUBGROUP_ENABLED_SHMEM_ELEMS, SUBGROUP_FALLBACK_BARRIERS,
    SUBGROUP_FALLBACK_SHMEM_ELEMS,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct GpuSubgroupCaps {
    pub supports_subgroups: bool,
    pub subgroup_size: u32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ReductionPath {
    SubgroupsNative,
    XorSwizzleFallback,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecializedWgslModule {
    pub path: ReductionPath,
    pub barriers_per_reduction: u32,
    pub shmem_elements: u32,
    pub barrier_reduction_bps: u32,
    pub shmem_reduction_bps: u32,
    pub wgsl_source: String,
}

pub fn select_reduction_path(caps: GpuSubgroupCaps) -> ReductionPath {
    if caps.supports_subgroups && (caps.subgroup_size == 32 || caps.subgroup_size == 64) {
        ReductionPath::SubgroupsNative
    } else {
        ReductionPath::XorSwizzleFallback
    }
}

pub fn specialize_ternary_gemv_wgsl(caps: GpuSubgroupCaps) -> SpecializedWgslModule {
    let path = select_reduction_path(caps);
    match path {
        ReductionPath::SubgroupsNative => {
            let mut src = String::with_capacity(1400);
            src.push_str("enable subgroups;\n");
            src.push_str("struct GemvConfig { rows: u32, groups_k: u32, batch_stride: u32, scale_shift: u32 }\n");
            src.push_str("@group(0) @binding(0) var<uniform> gemv_cfg: GemvConfig;\n");
            src.push_str("@group(0) @binding(1) var<storage, read> packed_w4: array<u32>;\n");
            src.push_str("@group(0) @binding(2) var<storage, read> act_i32: array<i32>;\n");
            src.push_str("@group(1) @binding(0) var<storage, read_write> out_logits: array<i32>;\n");
            src.push_str("var<workgroup> sg_partials: array<i32, 8>;\n");
            src.push_str("@compute @workgroup_size(256, 1, 1)\n");
            src.push_str("fn main(@builtin(local_invocation_index) lid: u32, @builtin(workgroup_id) wid: vec3<u32>, @builtin(subgroup_invocation_id) sg_lane: u32, @builtin(subgroup_id) sg_id: u32) {\n");
            src.push_str("    var acc: i32 = 0i;\n");
            src.push_str("    let row: u32 = wid.x;\n");
            src.push_str("    let groups: u32 = min(gemv_cfg.groups_k, 4096u);\n");
            src.push_str("    for (var g: u32 = lid; g < groups; g = g + 256u) {\n");
            src.push_str("        let base: u32 = g * 4u;\n");
            src.push_str("        let word_idx: u32 = (row * groups + g) >> 2u;\n");
            src.push_str("        let byte_shift: u32 = ((row * groups + g) & 3u) * 8u;\n");
            src.push_str("        let code: u32 = (packed_w4[word_idx] >> byte_shift) & 255u;\n");
            src.push_str("        let d0: i32 = i32(code % 3u) - 1i;\n");
            src.push_str("        let q1: u32 = code / 3u;\n");
            src.push_str("        let d1: i32 = i32(q1 % 3u) - 1i;\n");
            src.push_str("        let q2: u32 = q1 / 3u;\n");
            src.push_str("        let d2: i32 = i32(q2 % 3u) - 1i;\n");
            src.push_str("        let d3: i32 = i32(q2 / 3u) - 1i;\n");
            src.push_str("        acc = acc + d0 * act_i32[base] + d1 * act_i32[base + 1u] + d2 * act_i32[base + 2u] + d3 * act_i32[base + 3u];\n");
            src.push_str("    }\n");
            src.push_str("    let sg_sum: i32 = subgroupAdd(acc);\n");
            src.push_str("    let sg_xor: i32 = subgroupShuffleXor(sg_sum, 1u);\n");
            src.push_str("    if (sg_lane == 0u && sg_id < 8u) {\n");
            src.push_str("        sg_partials[sg_id] = (sg_sum + sg_xor) >> 1u;\n");
            src.push_str("    }\n");
            src.push_str("    workgroupBarrier();\n");
            src.push_str("    if (lid == 0u && row < gemv_cfg.rows) {\n");
            src.push_str("        var total: i32 = 0i;\n");
            src.push_str("        for (var s: u32 = 0u; s < 8u; s = s + 1u) {\n");
            src.push_str("            total = total + sg_partials[s];\n");
            src.push_str("        }\n");
            src.push_str("        out_logits[row] = total;\n");
            src.push_str("    }\n");
            src.push_str("}\n");
            SpecializedWgslModule {
                path,
                barriers_per_reduction: SUBGROUP_ENABLED_BARRIERS,
                shmem_elements: SUBGROUP_ENABLED_SHMEM_ELEMS,
                barrier_reduction_bps: ((SUBGROUP_FALLBACK_BARRIERS - SUBGROUP_ENABLED_BARRIERS)
                    * 10_000)
                    / SUBGROUP_FALLBACK_BARRIERS,
                shmem_reduction_bps: ((SUBGROUP_FALLBACK_SHMEM_ELEMS
                    - SUBGROUP_ENABLED_SHMEM_ELEMS)
                    * 10_000)
                    / SUBGROUP_FALLBACK_SHMEM_ELEMS,
                wgsl_source: src,
            }
        }
        ReductionPath::XorSwizzleFallback => {
            let mut src = String::with_capacity(1400);
            src.push_str("struct GemvConfig { rows: u32, groups_k: u32, batch_stride: u32, scale_shift: u32 }\n");
            src.push_str("@group(0) @binding(0) var<uniform> gemv_cfg: GemvConfig;\n");
            src.push_str("@group(0) @binding(1) var<storage, read> packed_w4: array<u32>;\n");
            src.push_str("@group(0) @binding(2) var<storage, read> act_i32: array<i32>;\n");
            src.push_str("@group(1) @binding(0) var<storage, read_write> out_logits: array<i32>;\n");
            src.push_str("var<workgroup> red_smem: array<i32, 256>;\n");
            src.push_str("@compute @workgroup_size(256, 1, 1)\n");
            src.push_str("fn main(@builtin(local_invocation_index) lid: u32, @builtin(workgroup_id) wid: vec3<u32>) {\n");
            src.push_str("    var acc: i32 = 0i;\n");
            src.push_str("    let row: u32 = wid.x;\n");
            src.push_str("    let groups: u32 = min(gemv_cfg.groups_k, 4096u);\n");
            src.push_str("    for (var g: u32 = lid; g < groups; g = g + 256u) {\n");
            src.push_str("        let base: u32 = g * 4u;\n");
            src.push_str("        let word_idx: u32 = (row * groups + g) >> 2u;\n");
            src.push_str("        let byte_shift: u32 = ((row * groups + g) & 3u) * 8u;\n");
            src.push_str("        let code: u32 = (packed_w4[word_idx] >> byte_shift) & 255u;\n");
            src.push_str("        let d0: i32 = i32(code % 3u) - 1i;\n");
            src.push_str("        let q1: u32 = code / 3u;\n");
            src.push_str("        let d1: i32 = i32(q1 % 3u) - 1i;\n");
            src.push_str("        let q2: u32 = q1 / 3u;\n");
            src.push_str("        let d2: i32 = i32(q2 % 3u) - 1i;\n");
            src.push_str("        let d3: i32 = i32(q2 / 3u) - 1i;\n");
            src.push_str("        acc = acc + d0 * act_i32[base] + d1 * act_i32[base + 1u] + d2 * act_i32[base + 2u] + d3 * act_i32[base + 3u];\n");
            src.push_str("    }\n");
            src.push_str("    let swz: u32 = lid ^ ((lid >> 4u) & 15u);\n");
            src.push_str("    red_smem[swz] = acc;\n");
            src.push_str("    for (var step: u32 = 0u; step < 7u; step = step + 1u) {\n");
            src.push_str("        workgroupBarrier();\n");
            src.push_str("        let stride: u32 = 128u >> step;\n");
            src.push_str("        if (lid < stride) {\n");
            src.push_str("            let s0: u32 = lid ^ ((lid >> 4u) & 15u);\n");
            src.push_str("            let peer: u32 = lid + stride;\n");
            src.push_str("            let s1: u32 = peer ^ ((peer >> 4u) & 15u);\n");
            src.push_str("            red_smem[s0] = red_smem[s0] + red_smem[s1];\n");
            src.push_str("        }\n");
            src.push_str("    }\n");
            src.push_str("    workgroupBarrier();\n");
            src.push_str("    if (lid == 0u && row < gemv_cfg.rows) {\n");
            src.push_str("        out_logits[row] = red_smem[0u] + red_smem[1u];\n");
            src.push_str("    }\n");
            src.push_str("}\n");
            SpecializedWgslModule {
                path,
                barriers_per_reduction: SUBGROUP_FALLBACK_BARRIERS,
                shmem_elements: SUBGROUP_FALLBACK_SHMEM_ELEMS,
                barrier_reduction_bps: 0,
                shmem_reduction_bps: 0,
                wgsl_source: src,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paged_kv_tlsf::{PagedKvTlsfArena, SabCl15TernaryKvTelemetry};
    use crate::{
        KV_BLOCK_TOKENS, LUT4_ENTRIES, SAB_CL15_MAGIC, SAB_CL15_VERSION, SAB_CL15_WORD_COUNT,
        SAB_CL15_WORD_OFFSET, TRITS_PER_BYTE, TernaryKvError,
    };
    use alloc::vec;

    fn ensure(cond: bool) -> Result<(), TernaryKvError> {
        if cond {
            Ok(())
        } else {
            Err(TernaryKvError::VerificationFailed)
        }
    }

    #[test]
    fn test_dual_path_subgroup_specializer_and_sab_cl15() -> Result<(), TernaryKvError> {
        let sg_mod = specialize_ternary_gemv_wgsl(GpuSubgroupCaps {
            supports_subgroups: true,
            subgroup_size: 32,
        });
        ensure(sg_mod.path == ReductionPath::SubgroupsNative)?;
        ensure(sg_mod.barriers_per_reduction == 1)?;
        ensure(sg_mod.shmem_elements == 8)?;
        ensure(sg_mod.barrier_reduction_bps == 8571)?;
        ensure(sg_mod.shmem_reduction_bps == 9685)?;
        ensure(sg_mod.wgsl_source.contains("enable subgroups;"))?;
        ensure(sg_mod.wgsl_source.contains("subgroupAdd"))?;
        ensure(sg_mod.wgsl_source.contains("subgroupShuffleXor"))?;
        ensure(!sg_mod.wgsl_source.contains(concat!("/", "/")))?;

        let fb_mod = specialize_ternary_gemv_wgsl(GpuSubgroupCaps {
            supports_subgroups: false,
            subgroup_size: 0,
        });
        ensure(fb_mod.path == ReductionPath::XorSwizzleFallback)?;
        ensure(fb_mod.barriers_per_reduction == 7)?;
        ensure(fb_mod.shmem_elements == 254)?;
        ensure(!fb_mod.wgsl_source.contains("enable subgroups;"))?;
        ensure(fb_mod.wgsl_source.contains("red_smem"))?;

        let mut arena = PagedKvTlsfArena::new(32)?;
        arena.create_sequence(10)?;
        let _ = arena.append_tokens(10, 32, &[1, -1, 2, -2, 3, -3, 0, 1])?;
        arena.verify_no_aliasing()?;

        let telemetry = SabCl15TernaryKvTelemetry {
            magic: SAB_CL15_MAGIC,
            version: SAB_CL15_VERSION,
            trits_per_byte: TRITS_PER_BYTE as u32,
            lut4_entries: LUT4_ENTRIES as u32,
            kv_block_tokens: KV_BLOCK_TOKENS as u32,
            total_kv_blocks: arena.total_blocks() as u32,
            allocated_kv_blocks: arena.allocated_blocks() as u32,
            active_sequences: arena.active_sequences() as u32,
            weight_reduction_x100: 1_000,
            kv_reduction_x100: 800,
            subgroups_enabled: 1,
            active_barriers: sg_mod.barriers_per_reduction,
            active_shmem_elems: sg_mod.shmem_elements,
            aliasing_checks_passed: 1,
        };
        let mut sab = vec![0i32; SAB_CL15_WORD_OFFSET + SAB_CL15_WORD_COUNT];
        telemetry.write_to_sab_cl15(&mut sab)?;
        let restored = SabCl15TernaryKvTelemetry::read_from_sab_cl15(&sab)?;
        ensure(restored == telemetry)
    }
}