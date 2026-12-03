use crate::egraph_cost_extractor::{
    HardwareProfileCost, RewriteCertificate, saturate_and_extract_program,
};
use crate::micro_ir_bytecode::{EpilogueOp, MicroIrProgram, PrecisionMode};
use crate::polyhedral_ilp_scheduler::{PolyhedralSchedule, synthesize_polyhedral_schedule};
use crate::uniformity_bounds_verifier::{Uniformity, WgslStmt, verify_kernel_ir};
use alloc::string::String;
use alloc::vec;
use core::fmt::Write;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledWgslArtifact {
    pub wgsl_source: String,
    pub schedule: PolyhedralSchedule,
    pub certificate: RewriteCertificate,
    pub cache_key: u64,
}

fn build_structured_ir(sched: &PolyhedralSchedule) -> alloc::vec::Vec<WgslStmt> {
    let c_row = sched.tile_k / 4;
    let cap_a = sched.tile_m * c_row;
    let cap_b = sched.tile_n * c_row;
    vec![WgslStmt::ForLoop {
        bound_uniformity: Uniformity::Uniform,
        body: vec![
            WgslStmt::If {
                cond_uniformity: Uniformity::NonUniform,
                then_branch: vec![
                    WgslStmt::SharedAccess {
                        row_bound: sched.tile_m,
                        col_v4_bound: c_row,
                        tile_m: sched.tile_m,
                        tile_k: sched.tile_k,
                        shared_capacity: cap_a,
                    },
                    WgslStmt::SharedAccess {
                        row_bound: sched.tile_n,
                        col_v4_bound: c_row,
                        tile_m: sched.tile_n,
                        tile_k: sched.tile_k,
                        shared_capacity: cap_b,
                    },
                ],
                else_branch: vec![WgslStmt::ComputeLocal],
            },
            WgslStmt::WorkgroupBarrier,
            WgslStmt::ComputeLocal,
            WgslStmt::WorkgroupBarrier,
        ],
    }]
}

fn emit_rns4_or_two_pass_wgsl(prog: &MicroIrProgram, sched: &PolyhedralSchedule) -> String {
    let mut s = String::with_capacity(2048);
    let c_row = sched.tile_k / 4;
    let cap_a = sched.tile_m * c_row;
    let cap_b = sched.tile_n * c_row;
    let has_bias = prog.epilogue.contains(&EpilogueOp::BiasAdd);

    let _ = writeln!(s, "struct JitKernelParams {{");
    let _ = writeln!(s, "    m: u32,");
    let _ = writeln!(s, "    n: u32,");
    let _ = writeln!(s, "    k: u32,");
    let _ = writeln!(s, "    num_tiles: u32,");
    let _ = writeln!(s, "}};");
    let _ = writeln!(s, "@group(0) @binding(0) var<uniform> params: JitKernelParams;");
    let _ = writeln!(s, "@group(0) @binding(1) var<storage, read> mat_a: array<vec4<u32>>;");
    let _ = writeln!(s, "@group(0) @binding(2) var<storage, read> mat_b: array<vec4<u32>>;");
    let _ = writeln!(s, "@group(0) @binding(3) var<storage, read_write> mat_c: array<vec4<u32>>;");
    if has_bias {
        let _ = writeln!(s, "@group(0) @binding(4) var<storage, read> bias_vec: array<vec4<u32>>;");
    }
    let _ = writeln!(s, "var<workgroup> tile_a: array<vec4<u32>, {cap_a}>;");
    let _ = writeln!(s, "var<workgroup> tile_b: array<vec4<u32>, {cap_b}>;");
    let _ = writeln!(s, "const P4: vec4<u32> = vec4<u32>(251u, 241u, 239u, 233u);");
    let _ = writeln!(s, "fn swz_col(row: u32, col: u32) -> u32 {{");
    let _ = writeln!(
        s,
        "    return col ^ ((row >> {}u) & {}u);",
        sched.swizzle_shift, sched.swizzle_mask
    );
    let _ = writeln!(s, "}}");
    let _ = writeln!(s, "@compute @workgroup_size({}, {}, 1)", sched.wg_x, sched.wg_y);
    let _ = writeln!(s, "fn main(");
    let _ = writeln!(s, "    @builtin(global_invocation_id) gid: vec3<u32>,");
    let _ = writeln!(s, "    @builtin(local_invocation_id) lid: vec3<u32>,");
    let _ = writeln!(s, ") {{");
    let _ = writeln!(s, "    let row: u32 = gid.y;");
    let _ = writeln!(s, "    let col: u32 = gid.x;");
    let _ = writeln!(s, "    let lrow: u32 = lid.y;");
    let _ = writeln!(s, "    let lcol: u32 = lid.x;");
    let _ = writeln!(s, "    var acc: vec4<u32> = vec4<u32>(0u, 0u, 0u, 0u);");
    let _ = writeln!(s, "    let tiles: u32 = params.num_tiles;");
    let _ = writeln!(s, "    for (var tile: u32 = 0u; tile < tiles; tile = tile + 1u) {{");
    let _ = writeln!(s, "        let k_base: u32 = tile * {c_row}u;");
    let _ = writeln!(s, "        let c_idx: u32 = lcol % {c_row}u;");
    let _ = writeln!(s, "        let r_idx: u32 = lrow % {c_row}u;");
    let _ = writeln!(s, "        let sa: u32 = swz_col(lrow, c_idx);");
    let _ = writeln!(s, "        let sb: u32 = swz_col(lcol, r_idx);");
    let _ = writeln!(s, "        if (row < params.m && (k_base + c_idx) < params.k) {{");
    let _ = writeln!(
        s,
        "            tile_a[lrow * {c_row}u + sa] = mat_a[row * params.k + k_base + c_idx] % P4;"
    );
    let _ = writeln!(s, "        }} else {{");
    let _ = writeln!(s, "            tile_a[lrow * {c_row}u + sa] = vec4<u32>(0u, 0u, 0u, 0u);");
    let _ = writeln!(s, "        }}");
    let _ = writeln!(s, "        if ((k_base + r_idx) < params.k && col < params.n) {{");
    let _ = writeln!(
        s,
        "            tile_b[lcol * {c_row}u + sb] = mat_b[(k_base + r_idx) * params.n + col] % P4;"
    );
    let _ = writeln!(s, "        }} else {{");
    let _ = writeln!(s, "            tile_b[lcol * {c_row}u + sb] = vec4<u32>(0u, 0u, 0u, 0u);");
    let _ = writeln!(s, "        }}");
    let _ = writeln!(s, "        workgroupBarrier();");
    let _ = writeln!(s, "        for (var kk: u32 = 0u; kk < {c_row}u; kk = kk + 1u) {{");
    let _ = writeln!(s, "            let va: vec4<u32> = tile_a[lrow * {c_row}u + swz_col(lrow, kk)];");
    let _ = writeln!(s, "            let vb: vec4<u32> = tile_b[lcol * {c_row}u + swz_col(lcol, kk)];");
    let _ = writeln!(s, "            acc = acc + (va * vb);");
    let _ = writeln!(s, "        }}");
    let _ = writeln!(s, "        acc = acc % P4;");
    let _ = writeln!(s, "        workgroupBarrier();");
    let _ = writeln!(s, "    }}");
    let _ = writeln!(s, "    if (row < params.m && col < params.n) {{");
    if has_bias {
        let _ = writeln!(s, "        acc = (acc + (bias_vec[col] % P4)) % P4;");
    }
    let _ = writeln!(s, "        mat_c[row * params.n + col] = acc;");
    let _ = writeln!(s, "    }}");
    let _ = writeln!(s, "}}");
    s
}

fn emit_ozaki_q824_wgsl(prog: &MicroIrProgram, sched: &PolyhedralSchedule) -> String {
    let mut s = String::with_capacity(2048);
    let c_row = sched.tile_k / 4;
    let cap_a = sched.tile_m * c_row;
    let cap_b = sched.tile_n * c_row;
    let has_bias = prog.epilogue.contains(&EpilogueOp::BiasAdd);
    let has_gelu = prog.epilogue.contains(&EpilogueOp::GeluQ824);
    let has_requant = prog.epilogue.contains(&EpilogueOp::ReQuantInt8);

    let _ = writeln!(s, "struct OzakiJitParams {{");
    let _ = writeln!(s, "    m: u32,");
    let _ = writeln!(s, "    n: u32,");
    let _ = writeln!(s, "    k: u32,");
    let _ = writeln!(s, "    num_tiles: u32,");
    let _ = writeln!(s, "}};");
    let _ = writeln!(s, "@group(0) @binding(0) var<uniform> params: OzakiJitParams;");
    let _ = writeln!(s, "@group(0) @binding(1) var<storage, read> mat_a: array<i32>;");
    let _ = writeln!(s, "@group(0) @binding(2) var<storage, read> mat_b: array<i32>;");
    let _ = writeln!(s, "@group(0) @binding(3) var<storage, read_write> mat_c: array<i32>;");
    if has_bias {
        let _ = writeln!(s, "@group(0) @binding(4) var<storage, read> bias_vec: array<i32>;");
    }
    let _ = writeln!(s, "var<workgroup> tile_a: array<i32, {cap_a}>;");
    let _ = writeln!(s, "var<workgroup> tile_b: array<i32, {cap_b}>;");
    let _ = writeln!(s, "fn swz_col(row: u32, col: u32) -> u32 {{");
    let _ = writeln!(
        s,
        "    return col ^ ((row >> {}u) & {}u);",
        sched.swizzle_shift, sched.swizzle_mask
    );
    let _ = writeln!(s, "}}");
    let _ = writeln!(s, "@compute @workgroup_size({}, {}, 1)", sched.wg_x, sched.wg_y);
    let _ = writeln!(s, "fn main(");
    let _ = writeln!(s, "    @builtin(global_invocation_id) gid: vec3<u32>,");
    let _ = writeln!(s, "    @builtin(local_invocation_id) lid: vec3<u32>,");
    let _ = writeln!(s, ") {{");
    let _ = writeln!(s, "    let row: u32 = gid.y;");
    let _ = writeln!(s, "    let col: u32 = gid.x;");
    let _ = writeln!(s, "    let lrow: u32 = lid.y;");
    let _ = writeln!(s, "    let lcol: u32 = lid.x;");
    let _ = writeln!(s, "    var acc: i32 = 0i;");
    let _ = writeln!(s, "    let tiles: u32 = params.num_tiles;");
    let _ = writeln!(s, "    for (var tile: u32 = 0u; tile < tiles; tile = tile + 1u) {{");
    let _ = writeln!(s, "        let k_base: u32 = tile * {c_row}u;");
    let _ = writeln!(s, "        let c_idx: u32 = lcol % {c_row}u;");
    let _ = writeln!(s, "        let r_idx: u32 = lrow % {c_row}u;");
    let _ = writeln!(s, "        let sa: u32 = swz_col(lrow, c_idx);");
    let _ = writeln!(s, "        let sb: u32 = swz_col(lcol, r_idx);");
    let _ = writeln!(s, "        if (row < params.m && (k_base + c_idx) < params.k) {{");
    let _ = writeln!(
        s,
        "            tile_a[lrow * {c_row}u + sa] = mat_a[row * params.k + k_base + c_idx];"
    );
    let _ = writeln!(s, "        }} else {{");
    let _ = writeln!(s, "            tile_a[lrow * {c_row}u + sa] = 0i;");
    let _ = writeln!(s, "        }}");
    let _ = writeln!(s, "        if ((k_base + r_idx) < params.k && col < params.n) {{");
    let _ = writeln!(
        s,
        "            tile_b[lcol * {c_row}u + sb] = mat_b[(k_base + r_idx) * params.n + col];"
    );
    let _ = writeln!(s, "        }} else {{");
    let _ = writeln!(s, "            tile_b[lcol * {c_row}u + sb] = 0i;");
    let _ = writeln!(s, "        }}");
    let _ = writeln!(s, "        workgroupBarrier();");
    let _ = writeln!(s, "        for (var kk: u32 = 0u; kk < {c_row}u; kk = kk + 1u) {{");
    let _ = writeln!(s, "            let va: i32 = tile_a[lrow * {c_row}u + swz_col(lrow, kk)];");
    let _ = writeln!(s, "            let vb: i32 = tile_b[lcol * {c_row}u + swz_col(lcol, kk)];");
    let _ = writeln!(s, "            acc = acc + (va * vb);");
    let _ = writeln!(s, "        }}");
    let _ = writeln!(s, "        workgroupBarrier();");
    let _ = writeln!(s, "    }}");
    let _ = writeln!(s, "    if (row < params.m && col < params.n) {{");
    if has_bias {
        let _ = writeln!(s, "        acc = acc + bias_vec[col];");
    }
    if has_gelu {
        let _ = writeln!(s, "        acc = select(0i, acc, acc > 0i) + (acc >> 3u);");
    }
    if has_requant {
        let _ = writeln!(s, "        acc = clamp(acc >> 8u, -127i, 127i);");
    }
    let _ = writeln!(s, "        mat_c[row * params.n + col] = acc;");
    let _ = writeln!(s, "    }}");
    let _ = writeln!(s, "}}");
    s
}

pub fn compile_micro_ir_to_wgsl(
    bytecode: &[u8],
    hw: &HardwareProfileCost,
    adapter_fingerprint: u64,
    int8_domain_proven: bool,
) -> Option<CompiledWgslArtifact> {
    let decoded = MicroIrProgram::decode(bytecode)?;
    let (optimized, certificate) = saturate_and_extract_program(&decoded, hw, int8_domain_proven)?;
    if !certificate.verified {
        return None;
    }
    let schedule = synthesize_polyhedral_schedule(hw, optimized.precision, optimized.k)?;
    let ir_body = build_structured_ir(&schedule);
    if verify_kernel_ir(&ir_body).is_err() {
        return None;
    }
    let wgsl_source = match optimized.precision {
        PrecisionMode::Rns4Vec4 | PrecisionMode::Rns5Fast | PrecisionMode::Rns8Full => {
            emit_rns4_or_two_pass_wgsl(&optimized, &schedule)
        }
        PrecisionMode::Ozaki4Int8 | PrecisionMode::Q824Fixed => {
            emit_ozaki_q824_wgsl(&optimized, &schedule)
        }
    };
    let cache_key = optimized.pipeline_cache_key(adapter_fingerprint);
    Some(CompiledWgslArtifact {
        wgsl_source,
        schedule,
        certificate,
        cache_key,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::micro_ir_bytecode::PrologueOp;

    #[test]
    fn micro_compiler_emits_verified_comment_free_wgsl_across_profiles() {
        let prog = MicroIrProgram {
            flags: 0,
            precision: PrecisionMode::Rns8Full,
            prologue: PrologueOp::DeQuantInt4,
            m: 1024,
            n: 1024,
            k: 4096,
            k_split: 4096,
            graph_fingerprint: 0xAA55,
            epilogue: vec![EpilogueOp::BiasAdd, EpilogueOp::ReQuantInt8],
            cert_rules: alloc::vec::Vec::new(),
        };
        let Some(bytes) = prog.encode() else {
            assert!(core::hint::black_box(false));
            return;
        };
        for hw in [
            HardwareProfileCost::mobile_tbdr_16k(),
            HardwareProfileCost::desktop_imr_32k(32),
            HardwareProfileCost::desktop_imr_32k(64),
        ] {
            let Some(art) = compile_micro_ir_to_wgsl(&bytes, &hw, 0xCAFE, true) else {
                assert!(core::hint::black_box(false));
                return;
            };
            assert!(art.certificate.verified);
            assert!(art.wgsl_source.contains("@compute @workgroup_size("));
            assert!(art.wgsl_source.contains("workgroupBarrier();"));
            assert!(!art.wgsl_source.contains(concat!("/", "/")));
            assert!(!art.wgsl_source.contains(concat!("/", "*")));
        }
    }
}