#ifndef PMGIR_TRANSFORMS_FUSE_MEGAKERNEL_PASS_TD
#define PMGIR_TRANSFORMS_FUSE_MEGAKERNEL_PASS_TD

include "mlir/Pass/PassBase.td"

def FuseMegakernelPass : Pass<"pmgir-fuse-megakernel", "mlir::ModuleOp"> {
  let summary = "Fuse RMSNorm, QKV ternary LUT-4, RoPE, PagedKV append, and Flash/Ring attention into one dispatch";
  let constructor = "mlir::pmgir::createFuseMegakernelPass()";
  let options = [
    Option<"maxSharedMemBytes", "max-shared-mem-bytes", "uint32_t", "16384",
           "Maximum portable workgroup shared memory budget in bytes">,
    Option<"tileK", "tile-k", "uint32_t", "32",
           "Shared memory K tile size in {16, 32, 64}">,
    Option<"workgroupSize", "workgroup-size", "uint32_t", "128",
           "Persistent fused layer workgroup invocation count">,
    Option<"fuseStageCount", "fuse-stage-count", "uint32_t", "5",
           "Number of sequential decoder stages fused into a single dispatch">
  ];
}

#endif

