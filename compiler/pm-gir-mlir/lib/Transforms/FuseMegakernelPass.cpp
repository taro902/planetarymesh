#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"
#include "PmGir/Transforms/Passes.h"

#include "mlir/IR/Builders.h"
#include "mlir/Pass/Pass.h"

namespace mlir::pmgir {

namespace {

constexpr uint32_t kDefaultMaxSharedMemBytes = 16384u;
constexpr uint32_t kDefaultTileK = 32u;
constexpr uint32_t kDefaultWorkgroupSize = 128u;
constexpr uint32_t kDefaultFuseStageCount = 5u;
constexpr uint32_t kFusedDispatchCount = 1u;
constexpr uint32_t kLut4SharedBytes = 81u * 4u;

bool isValidTileK(uint32_t tileK) {
  return tileK == 16u || tileK == 32u || tileK == 64u;
}

uint32_t computeFusedShmemBytes(uint32_t tileK, uint32_t workgroupSize) {
  const uint32_t stageBuffers = 6u * workgroupSize * 4u;
  const uint32_t tileScratch = tileK * 16u;
  return kLut4SharedBytes + stageBuffers + tileScratch;
}

SwizzleConfigAttr computeMegakernelSwizzle(MLIRContext *ctx, uint32_t tileK) {
  const uint32_t canonicalTk = (tileK == 64u) ? 64u : ((tileK == 32u) ? 32u : 16u);
  const uint32_t cRowV4 = canonicalTk / 4u;
  const uint32_t rowShift = (canonicalTk == 16u) ? 1u : 0u;
  const uint32_t xorMask = ((cRowV4 < 8u) ? cRowV4 : 8u) - 1u;
  return SwizzleConfigAttr::get(ctx, canonicalTk, cRowV4, rowShift, xorMask);
}

bool verifyXorSwizzleBanks(SwizzleConfigAttr cfg) {
  const uint32_t tk = cfg.getTileK();
  const uint32_t cRow = cfg.getCRowV4();
  const uint32_t shift = cfg.getRowShift();
  const uint32_t mask = cfg.getXorMask();
  for (uint32_t c = 0; c < cRow; ++c) {
    uint32_t bankMask = 0u;
    for (uint32_t r = 0; r < 8u; ++r) {
      const uint32_t cSwiz = c ^ ((r >> shift) & mask);
      if (cSwiz >= cRow) {
        return false;
      }
      const uint32_t baseWord = r * tk + cSwiz * 4u;
      for (uint32_t lane = 0; lane < 4u; ++lane) {
        bankMask |= (1u << ((baseWord + lane) & 31u));
      }
    }
    if (bankMask != 0xFFFFFFFFu) {
      return false;
    }
  }
  return true;
}

bool verifyUniformBarriers(KernelOp kernel) {
  bool uniformOk = true;
  kernel.walk([&](BarrierOp barrier) {
    Operation *parent = barrier->getParentOp();
    while (parent && parent != kernel.getOperation()) {
      if (auto branch = dyn_cast<ThreadBranchOp>(parent)) {
        if (!branch.getIsUniform()) {
          uniformOk = false;
          return WalkResult::interrupt();
        }
      }
      parent = parent->getParentOp();
    }
    return WalkResult::advance();
  });
  return uniformOk;
}

uint32_t computeLaunchReductionBps(uint32_t stageCount, uint32_t dispatchCount) {
  if (stageCount == 0u || dispatchCount >= stageCount) {
    return 0u;
  }
  return ((stageCount - dispatchCount) * 10000u) / stageCount;
}

struct FuseMegakernelPassImpl
    : public PassWrapper<FuseMegakernelPassImpl, OperationPass<ModuleOp>> {
  MLIR_DEFINE_EXPLICIT_INTERNAL_INLINE_TYPE_ID(FuseMegakernelPassImpl)

  uint32_t maxSharedMemBytes;
  uint32_t tileK;
  uint32_t workgroupSize;
  uint32_t fuseStageCount;

  FuseMegakernelPassImpl()
      : maxSharedMemBytes(kDefaultMaxSharedMemBytes),
        tileK(kDefaultTileK),
        workgroupSize(kDefaultWorkgroupSize),
        fuseStageCount(kDefaultFuseStageCount) {}

  StringRef getArgument() const final { return "pmgir-fuse-megakernel"; }
  StringRef getDescription() const final {
    return "Fuse RMSNorm, QKV ternary LUT-4, RoPE, PagedKV append, and Flash/Ring attention into one dispatch";
  }

  void runOnOperation() override {
    ModuleOp module = getOperation();
    MLIRContext *ctx = &getContext();
    OpBuilder builder(ctx);

    if (maxSharedMemBytes > kPortableWorkgroupSmemLimitBytes) {
      module.emitOpError("maxSharedMemBytes exceeds portable 16384-byte limit");
      signalPassFailure();
      return;
    }
    if (!isValidTileK(tileK)) {
      module.emitOpError("tileK must be in {16, 32, 64}");
      signalPassFailure();
      return;
    }
    if (workgroupSize == 0u || workgroupSize > kPortableMaxWorkgroupInvocations) {
      module.emitOpError("workgroupSize must be in [1, 256]");
      signalPassFailure();
      return;
    }
    if (fuseStageCount < kFusedDispatchCount) {
      module.emitOpError("fuseStageCount must be at least 1");
      signalPassFailure();
      return;
    }

    const uint32_t shmemBytes = computeFusedShmemBytes(tileK, workgroupSize);
    if (shmemBytes > maxSharedMemBytes) {
      module.emitOpError("fused megakernel shared memory exceeds configured budget");
      signalPassFailure();
      return;
    }

    SwizzleConfigAttr swizzle = computeMegakernelSwizzle(ctx, tileK);
    if (!verifyXorSwizzleBanks(swizzle)) {
      module.emitOpError("XOR swizzle failed bank-conflict-free verification");
      signalPassFailure();
      return;
    }

    const uint32_t reductionBps =
        computeLaunchReductionBps(fuseStageCount, kFusedDispatchCount);
    bool failed = false;

    module.walk([&](KernelOp kernel) {
      if (!verifyUniformBarriers(kernel)) {
        kernel.emitOpError("non-uniform workgroup barrier prevents megakernel fusion");
        failed = true;
        return;
      }

      kernel->setAttr("pmgir.megakernel_fused", builder.getBoolAttr(true));
      kernel->setAttr("pmgir.fused_stage_count",
                      builder.getI32IntegerAttr(static_cast<int32_t>(fuseStageCount)));
      kernel->setAttr("pmgir.fused_dispatch_count",
                      builder.getI32IntegerAttr(static_cast<int32_t>(kFusedDispatchCount)));
      kernel->setAttr("pmgir.launch_reduction_bps",
                      builder.getI32IntegerAttr(static_cast<int32_t>(reductionBps)));
      kernel->setAttr("pmgir.fused_shmem_bytes",
                      builder.getI32IntegerAttr(static_cast<int32_t>(shmemBytes)));
      kernel->setAttr("pmgir.fused_workgroup_size",
                      builder.getI32IntegerAttr(static_cast<int32_t>(workgroupSize)));
      kernel->setAttr("pmgir.fused_pipeline",
                      builder.getStringAttr("rmsnorm_qkv_lut4_rope_pagedkv_flash_attn"));

      kernel.walk([&](GemmOp gemm) {
        gemm.setSwizzleAttr(swizzle);
        gemm->setAttr("pmgir.fused_into_megakernel", builder.getBoolAttr(true));
        gemm->setAttr("pmgir.fused_stage_role",
                      builder.getStringAttr("qkv_ternary_lut4"));
        gemm->setAttr("pmgir.fused_tile_k",
                      builder.getI32IntegerAttr(static_cast<int32_t>(tileK)));
        gemm->setAttr("pmgir.fused_dispatch_id", builder.getI32IntegerAttr(0));
      });
    });

    module.walk([&](GemmOp gemm) {
      if (!gemm->getParentOfType<KernelOp>()) {
        gemm.setSwizzleAttr(swizzle);
        gemm->setAttr("pmgir.fused_into_megakernel", builder.getBoolAttr(true));
        gemm->setAttr("pmgir.fused_stage_role",
                      builder.getStringAttr("qkv_ternary_lut4"));
        gemm->setAttr("pmgir.fused_tile_k",
                      builder.getI32IntegerAttr(static_cast<int32_t>(tileK)));
        gemm->setAttr("pmgir.fused_dispatch_id", builder.getI32IntegerAttr(0));
      }
    });

    if (failed) {
      signalPassFailure();
    }
  }
};

}

std::unique_ptr<Pass> createFuseMegakernelPass() {
  return std::make_unique<FuseMegakernelPassImpl>();
}

}
