#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"
#include "PmGir/Transforms/Passes.h"

#include "mlir/Pass/Pass.h"

#include <algorithm>
#include <cstdint>
#include <limits>
#include <memory>

namespace mlir::pmgir {

namespace {

constexpr uint32_t kMinWorkgroupSmemBytes = 2048u;
constexpr uint32_t kSmemAlignmentBytes = 16u;

bool computeTileSmemBytes(uint32_t wgM, uint32_t wgN, uint32_t wgK, bool doubleBuffered,
                          uint64_t &outBytes) {
  const uint64_t aElems = static_cast<uint64_t>(wgM) * static_cast<uint64_t>(wgK);
  const uint64_t bElems = static_cast<uint64_t>(wgK) * static_cast<uint64_t>(wgN);
  if (aElems > std::numeric_limits<uint64_t>::max() - bElems) {
    return false;
  }
  const uint64_t sumElems = aElems + bElems;
  const uint64_t factor = doubleBuffered ? 8ULL : 4ULL;
  if (sumElems > std::numeric_limits<uint64_t>::max() / factor) {
    return false;
  }
  outBytes = sumElems * factor;
  return true;
}

TileScheduleAttr selectOptimalSchedule(MLIRContext *ctx, int64_t m, int64_t n, int64_t k,
                                       HardwareProfileAttr hwProfile) {
  if (m <= 0 || n <= 0 || k <= 0) {
    return TileScheduleAttr{};
  }
  const uint32_t smemBudget =
      hwProfile ? std::min(hwProfile.getMaxSmemBytes(), kPortableWorkgroupSmemLimitBytes)
                : kPortableWorkgroupSmemLimitBytes;
  if (smemBudget < kMinWorkgroupSmemBytes) {
    return TileScheduleAttr{};
  }
  const bool isTbdr = hwProfile && hwProfile.getIsTbdr();

  uint32_t wgM = (m >= 64 && !isTbdr) ? 64u : 32u;
  uint32_t wgN = (n >= 64 && !isTbdr) ? 64u : 32u;
  uint32_t wgK = (k >= 32 && smemBudget >= 16384u && wgM == 32u && wgN == 32u) ? 32u : 16u;

  bool doubleBuffered = true;
  uint64_t needed = 0ULL;
  if (!computeTileSmemBytes(wgM, wgN, wgK, true, needed) || needed > smemBudget) {
    doubleBuffered = false;
    if (!computeTileSmemBytes(wgM, wgN, wgK, false, needed)) {
      return TileScheduleAttr{};
    }
  }
  while (needed > smemBudget && (wgM > 16u || wgN > 16u)) {
    if (wgM > 16u) {
      wgM /= 2u;
    }
    if (wgN > 16u) {
      wgN /= 2u;
    }
    if (!computeTileSmemBytes(wgM, wgN, wgK, false, needed)) {
      return TileScheduleAttr{};
    }
  }
  if (needed < kMinWorkgroupSmemBytes || needed > smemBudget ||
      needed > std::numeric_limits<uint32_t>::max() ||
      (needed % kSmemAlignmentBytes) != 0ULL) {
    return TileScheduleAttr{};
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
    bool failed = false;

    module.walk([&](KernelOp kernel) {
      if (failed) {
        return;
      }
      HardwareProfileAttr hw = kernel.getHwProfileAttr();
      if (hw && hw.getMaxSmemBytes() < kMinWorkgroupSmemBytes) {
        kernel.emitOpError("hardware profile max_smem_bytes is below minimum required ")
            << kMinWorkgroupSmemBytes << " bytes";
        failed = true;
        return;
      }
      kernel.walk([&](GemmOp gemm) {
        if (failed) {
          return;
        }
        if (!gemm.getTileScheduleAttr()) {
          TileScheduleAttr sched =
              selectOptimalSchedule(ctx, gemm.getM(), gemm.getN(), gemm.getK(), hw);
          if (!sched) {
            gemm.emitOpError("unable to select polyhedral tile schedule within shared memory budget");
            failed = true;
            return;
          }
          gemm.setTileScheduleAttr(sched);
        }
      });
    });

    if (failed) {
      signalPassFailure();
    }
  }
};

}

std::unique_ptr<Pass> createPolyhedralThreeLevelTilingPass() {
  return std::make_unique<PolyhedralThreeLevelTilingPassImpl>();
}

}