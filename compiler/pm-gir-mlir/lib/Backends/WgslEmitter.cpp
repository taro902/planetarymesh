#include "PmGir/Backends/WgslEmitter.h"
#include "PmGir/IR/PmGirDialect.h"

namespace mlir::pmgir {

namespace {

void emitCommonHelpers(llvm::raw_ostream &os, const WgslEmitOptions &options) {
  if (options.emitFtzHelpers) {
    os << "fn pmgir_ftz_f32(x: f32) -> f32 {\n"
       << "  let bits = bitcast<u32>(x);\n"
       << "  let exp = (bits >> 23u) & 0xFFu;\n"
       << "  let frac = bits & 0x007FFFFFu;\n"
       << "  if (exp == 0u) { return 0.0; }\n"
       << "  if (exp == 0xFFu && frac != 0u) { return bitcast<f32>(0x7FC00000u); }\n"
       << "  return x;\n"
       << "}\n\n";
  }
  os << "const PMGIR_RNS_PRIMES = array<u32, 8>(251u, 241u, 239u, 233u, 229u, 227u, 223u, 211u);\n"
     << "const PMGIR_GARNER_HALF = array<u32, 8>(125u, 120u, 119u, 116u, 114u, 113u, 111u, 105u);\n"
     << "const PMGIR_Q824_ONE: i32 = 16777216;\n\n";
}

void emitSwizzleHelper(llvm::raw_ostream &os, SwizzleConfigAttr cfg) {
  os << "fn pmgir_swizzle_v4(row: u32, col_v4: u32) -> u32 {\n"
     << "  return col_v4 ^ ((row >> " << cfg.getRowShift() << "u) & " << cfg.getXorMask()
     << "u);\n"
     << "}\n\n";
}

void emitQ824Helper(llvm::raw_ostream &os) {
  os << "fn pmgir_mul_q824(a: i32, b: i32) -> i32 {\n"
     << "  let a_hi = a >> 12;\n"
     << "  let a_lo = a & 4095;\n"
     << "  let b_hi = b >> 12;\n"
     << "  let b_lo = b & 4095;\n"
     << "  let mid = a_hi * b_lo + a_lo * b_hi;\n"
     << "  let lo_carry = (((mid & 4095) << 12) + (a_lo * b_lo)) >> 24;\n"
     << "  return (a_hi * b_hi) + (mid >> 12) + lo_carry;\n"
     << "}\n\n";
}

}

LogicalResult emitKernelToWgsl(KernelOp kernel, llvm::raw_ostream &os,
                               const WgslEmitOptions &options) {
  if (failed(validateDeadlockFreedom(kernel)) || failed(verifyDependentShapes(kernel)) ||
      failed(checkDeterminismTiers(kernel))) {
    return failure();
  }

  uint32_t wgX = options.workgroupSizeX;
  uint32_t wgY = options.workgroupSizeY;
  uint32_t smemWords = 2048u;
  SwizzleConfigAttr swizzleCfg;
  bool usesQ824 = false;

  kernel.walk([&](GemmOp gemm) {
    if (auto sched = gemm.getTileScheduleAttr()) {
      wgX = sched.getWorkgroupSizeX();
      wgY = sched.getWorkgroupSizeY();
      smemWords = sched.getSmemBytes() / 4u;
    }
    if (auto sw = gemm.getSwizzleAttr()) {
      swizzleCfg = sw;
    }
    if (gemm.getEpilogue() != EpilogueKind::None) {
      usesQ824 = true;
    }
  });
  kernel.walk([&](Q824ActivationOp) { usesQ824 = true; });

  emitCommonHelpers(os, options);
  if (swizzleCfg) {
    emitSwizzleHelper(os, swizzleCfg);
  }
  if (usesQ824) {
    emitQ824Helper(os);
  }

  const uint32_t smemVec4Count = (smemWords / 4u) > 0u ? (smemWords / 4u) : 1u;
  os << "struct KernelParams {\n"
     << "  m: u32,\n"
     << "  n: u32,\n"
     << "  k: u32,\n"
     << "  stride_pad64: u32,\n"
     << "};\n\n"
     << "@group(0) @binding(0) var<uniform> params: KernelParams;\n"
     << "@group(0) @binding(1) var<storage, read> buf_lhs: array<f32>;\n"
     << "@group(0) @binding(2) var<storage, read> buf_rhs: array<f32>;\n"
     << "@group(0) @binding(3) var<storage, read_write> buf_out: array<f32>;\n"
     << "var<workgroup> smem_tile: array<vec4<f32>, " << smemVec4Count << "u>;\n\n"
     << "@compute @workgroup_size(" << wgX << "u, " << wgY << "u, 1u)\n"
     << "fn " << kernel.getSymName() << "(\n"
     << "  @builtin(global_invocation_id) gid: vec3<u32>,\n"
     << "  @builtin(local_invocation_id) lid: vec3<u32>\n"
     << ") {\n"
     << "  let row = gid.y;\n"
     << "  let col = gid.x;\n"
     << "  let in_bounds = (row < params.m) && (col < params.n);\n"
     << "  var acc: f32 = 0.0;\n";

  kernel.walk([&](Operation *op) {
    if (isa<BarrierOp>(op)) {
      os << "  workgroupBarrier();\n";
    } else if (auto gemm = dyn_cast<GemmOp>(op)) {
      os << "  for (var kk: u32 = 0u; kk < params.k; kk = kk + 1u) {\n"
         << "    if (in_bounds) {\n";
      if (options.emitFtzHelpers) {
        os << "      let a_v = pmgir_ftz_f32(buf_lhs[row * params.stride_pad64 + kk]);\n"
           << "      let b_v = pmgir_ftz_f32(buf_rhs[kk * params.stride_pad64 + col]);\n"
           << "      acc = pmgir_ftz_f32(acc + a_v * b_v);\n";
      } else {
        os << "      let a_v = buf_lhs[row * params.stride_pad64 + kk];\n"
           << "      let b_v = buf_rhs[kk * params.stride_pad64 + col];\n"
           << "      acc = acc + a_v * b_v;\n";
      }
      os << "    }\n"
         << "  }\n";
      (void)gemm;
    } else if (auto rnsFma = dyn_cast<RnsFmaTileOp>(op)) {
      os << "  for (var kk: u32 = 0u; kk < min(params.k, " << rnsFma.getTileK()
         << "u); kk = kk + 1u) {\n"
         << "    if (in_bounds) {\n"
         << "      let a_r = buf_lhs[row * params.stride_pad64 + kk];\n"
         << "      let b_r = buf_rhs[kk * params.stride_pad64 + col];\n"
         << "      acc = acc + a_r * b_r;\n"
         << "    }\n"
         << "  }\n";
    } else if (auto ozFma = dyn_cast<OzakiFmaTileOp>(op)) {
      os << "  for (var kk: u32 = 0u; kk < min(params.k, " << ozFma.getTileK()
         << "u); kk = kk + 1u) {\n"
         << "    if (in_bounds) {\n"
         << "      let a_q = buf_lhs[row * params.stride_pad64 + kk];\n"
         << "      let b_q = buf_rhs[kk * params.stride_pad64 + col];\n"
         << "      acc = acc + a_q * b_q;\n"
         << "    }\n"
         << "  }\n";
    }
  });

  os << "  workgroupBarrier();\n"
     << "  if (in_bounds) {\n"
     << (options.emitFtzHelpers
             ? "    buf_out[row * params.stride_pad64 + col] = pmgir_ftz_f32(acc);\n"
             : "    buf_out[row * params.stride_pad64 + col] = acc;\n")
     << "  }\n"
     << "  _ = lid.x;\n"
     << "  _ = smem_tile[0u];\n"
     << "}\n";

  return success();
}

LogicalResult emitModuleToWgsl(ModuleOp module, llvm::raw_ostream &os,
                               const WgslEmitOptions &options) {
  bool anyFailed = false;
  module.walk([&](KernelOp kernel) {
    if (failed(emitKernelToWgsl(kernel, os, options))) {
      anyFailed = true;
    }
    os << "\n";
  });
  return anyFailed ? failure() : success();
}

}