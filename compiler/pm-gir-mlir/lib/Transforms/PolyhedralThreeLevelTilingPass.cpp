#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"
#include "PmGir/Transforms/Passes.h"

#include "mlir/Pass/Pass.h"

namespace mlir::pmgir {

namespace {

TileScheduleAttr selectOptimalSchedule(MLIRContext *ctx, int64_t m, int64_t n, int64_t k,
                                       HardwareProfileAttr hwProfile) {
  const uint32_t smemBudget =
      hwProfile ? std::min(hwProfile.getMaxSmemBytes(), kPortableWorkgroupSmemLimitBytes)
                : kPortableWorkgroupSmemLimitBytes;
  const bool isTbdr = hwProfile && hwProfile.getIsTbdr();

  uint32_t wgM = (m >= 64 && !isTbdr) ? 64u : 32u;
  uint32_t wgN = (n >= 64 && !isTbdr) ? 64u : 32u;
  uint32_t wgK = (k >= 32 && smemBudget >= 16384u && wgM == 32u && wgN == 32u) ? 32u : 16u;

  bool doubleBuffered = true;
  uint64_t needed = 2ULL * (static_cast<uint64_t>(wgM) * wgK + static_cast<uint64_t>(wgK) * wgN) * 4ULL;
  if (needed > smemBudget) {
    doubleBuffered = false;
    needed = (static_cast<uint64_t>(wgM) * wgK + static_cast<uint64_t>(wgK) * wgN) * 4ULL;
  }
  while (needed > smemBudget && wgM > 16u) {
    wgM /= 2u;
    wgN /= 2u;
    needed = (static_cast<uint64_t>(wgM) * wgK + static_cast<uint64_t>(wgK) * wgN) * 4ULL;
  }

  const uint32_t wgSizeX = (wgN >= 64u) ? 16u : 8u;
  const uint32_t wgSizeY = (wgM >= 64u) ? 16u : 8u;
  const uint32_t threadM = wgM / wgSizeY;
  const uint32_t threadN = wgN / wgSizeX;

  return TileScheduleAttr::get(ctx, wgM, wgN, wgK, threadM, threadN, wgSizeX, wgSizeY,
                               static_cast<uint32_t>(needed), doubleBuffered);
}

struct PolyhedralThreeLevelTilingPassImpl
    : public PassWrapper<PolyhedralThreeLevelTilingPassImpl, OperationPass<ModuleOp>> {
  MLIR_DEFINE_EXPLICIT_INTERNAL_INLINE_TYPE_ID(PolyhedralThreeLevelTilingPassImpl)

  StringRef getArgument() const final { return "pmgir-polyhedral-tiling"; }
  StringRef getDescription() const final {
    return "Assign 3-level polyhedral workgroup, subgroup, and register tiling within 16 KiB shared memory";
  }

  void runOnOperation() override {
    ModuleOp module = getOperation();
    MLIRContext *ctx = &getContext();

    module.walk([&](KernelOp kernel) {
      HardwareProfileAttr hw = kernel.getHwProfileAttr();
      kernel.walk([&](GemmOp gemm) {
        if (!gemm.getTileScheduleAttr()) {
          TileScheduleAttr sched =
              selectOptimalSchedule(ctx, gemm.getM(), gemm.getN(), gemm.getK(), hw);
          gemm.setTileScheduleAttr(sched);
        }
      });
    });
  }
};

}

std::unique_ptr<Pass> createPolyhedralThreeLevelTilingPass() {
  return std::make_unique<PolyhedralThreeLevelTilingPassImpl>();
}

}