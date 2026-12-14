#ifndef PMGIR_TRANSFORMS_PASSES_TD
#define PMGIR_TRANSFORMS_PASSES_TD

include "mlir/Pass/PassBase.td"

def PolyhedralThreeLevelTilingPass : Pass<"pmgir-polyhedral-tiling", "mlir::ModuleOp"> {
  let summary = "Assign 3-level polyhedral workgroup, subgroup, and register tiling within 16 KiB shared memory";
  let constructor = "mlir::pmgir::createPolyhedralThreeLevelTilingPass()";
}

def XorSwizzleBankConflictPass : Pass<"pmgir-xor-swizzle", "mlir::ModuleOp"> {
  let summary = "Attach conflict-free in-bounds vec4 XOR shared memory swizzle for T_K in {16, 32, 64}";
  let constructor = "mlir::pmgir::createXorSwizzleBankConflictPass()";
}

def RnsCrtEightPrimeLoweringPass : Pass<"pmgir-rns-crt-lowering", "mlir::ModuleOp"> {
  let summary = "Lower StrictBitExact RNS-CRT GEMM into 8-prime K<=1024 FMA tiles and Garner MRC reconstruction";
  let constructor = "mlir::pmgir::createRnsCrtEightPrimeLoweringPass()";
}

def SplitKMultiPassLowerer : Pass<"pmgir-split-k-lowerer", "mlir::ModuleOp"> {
  let summary = "Enforce RNS-CRT Split-K hard ceiling K_split <= 8192 across multi-pass reductions";
  let constructor = "mlir::pmgir::createSplitKMultiPassLowererPass()";
}

def MinamiOzakiIterativeLoweringPass : Pass<"pmgir-minami-ozaki-lowering", "mlir::ModuleOp"> {
  let summary = "Lower outlier-tolerant GEMM into 4-slice Minami-Ozaki K<=256 FMA tiles";
  let constructor = "mlir::pmgir::createMinamiOzakiIterativeLoweringPass()";
}

def EpilogueFusionPass : Pass<"pmgir-epilogue-fusion", "mlir::ModuleOp"> {
  let summary = "Fuse deterministic Q8.24 Remez activations and bias additions into GEMM epilogues";
  let constructor = "mlir::pmgir::createEpilogueFusionPass()";
}

def BlockedEllpackSparsePass : Pass<"pmgir-blocked-ellpack-sparse", "mlir::ModuleOp"> {
  let summary = "Normalize and tile Blocked-ELLPACK sparse matrix multiplications for uniform SIMD execution";
  let constructor = "mlir::pmgir::createBlockedEllpackSparsePass()";
}

def WavefrontBvhCompactionPass : Pass<"pmgir-wavefront-bvh-compaction", "mlir::ModuleOp"> {
  let summary = "Lower wavefront BVH ray traversal queues into subgroup-compacted Philox-4x32-10 dispatches";
  let constructor = "mlir::pmgir::createWavefrontBvhCompactionPass()";
}

def VirtualPadTo64AlignmentPass : Pass<"pmgir-virtual-pad64", "mlir::ModuleOp"> {
  let summary = "Pad inner tensor dimensions to 64-element multiples for 256-byte coalesced WebGPU storage access";
  let constructor = "mlir::pmgir::createVirtualPadTo64AlignmentPass()";
}

def RegisterPressureOccupancyPass : Pass<"pmgir-register-pressure-occupancy", "mlir::ModuleOp"> {
  let summary = "Bound per-thread virtual register pressure and adapt tile schedule for target GPU occupancy";
  let constructor = "mlir::pmgir::createRegisterPressureOccupancyPass()";
}

#endif

