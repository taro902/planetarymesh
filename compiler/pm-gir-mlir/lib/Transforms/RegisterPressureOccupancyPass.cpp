#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"
#include "PmGir/Transforms/Passes.h"

#include "mlir/IR/Builders.h"
#include "mlir/Pass/Pass.h"

namespace mlir::pmgir {

namespace {

uint32_t estimateRegistersForTile(TileScheduleAttr sched, NumericBackend backend) {
  const uint32_t accRegs = sched.getThreadTileM() * sched.getThreadTileN();
  const uint32_t fragRegs = sched.getThreadTileM() + sched.getThreadTileN();
  const uint32_t backendOverhead =
      (backend == NumericBackend::RnsCrt8Prime) ? 14u : ((backend == NumericBackend::MinamiOzaki) ? 12u : 8u);
  return accRegs + fragRegs + backendOverhead;
}

TileScheduleAttr shrinkThreadTileIfSpilling(MLIRContext *ctx, TileScheduleAttr sched,
                                            uint32_t regBudget, NumericBackend backend) {
  uint32_t tm = sched.getThreadTileM();
  uint32_t tn = sched.getThreadTileN();
  uint32_t wgM = sched.getWgTileM();
  uint32_t wgN = sched.getWgTileN();
  uint32_t wgK = sched.getWgTileK();
  uint32_t wgX = sched.getWorkgroupSizeX();
  uint32_t wgY = sched.getWorkgroupSizeY();
  bool dbl = sched.getDoubleBuffered();

  TileScheduleAttr cur = sched;
  while (estimateRegistersForTile(cur, backend) > regBudget && (tm > 2u || tn > 2u)) {
    if (tm >= tn && tm > 2u) {
      tm /= 2u;
      wgM = tm * wgY;
    } else if (tn > 2u) {
      tn /= 2u;
      wgN = tn * wgX;
    }
    const uint32_t factor = dbl ? 2u : 1u;
    const uint32_t smem = factor * (wgM * wgK + wgK * wgN) * 4u;
    cur = TileScheduleAttr::get(ctx, wgM, wgN, wgK, tm, tn, wgX, wgY, smem, dbl);
  }
  return cur;
}

struct RegisterPressureOccupancyPassImpl
    : public PassWrapper<RegisterPressureOccupancyPassImpl, OperationPass<ModuleOp>> {
  MLIR_DEFINE_EXPLICIT_INTERNAL_INLINE_TYPE_ID(RegisterPressureOccupancyPassImpl)

  StringRef getArgument() const final { return "pmgir-register-pressure-occupancy"; }
  StringRef getDescription() const final {
    return "Bound per-thread virtual register pressure and adapt tile schedule for target GPU occupancy";
  }

  void runOnOperation() override {
    ModuleOp module = getOperation();
    MLIRContext *ctx = &getContext();
    OpBuilder builder(ctx);

    module.walk([&](KernelOp kernel) {
      uint32_t regBudget = 64u;
      if (HardwareProfileAttr hw = kernel.getHwProfileAttr()) {
        regBudget = hw.getMaxRegsPerThread();
        if (hw.getIsTbdr() && regBudget > 48u) {
          regBudget = 48u;
        }
      }

      uint32_t peakRegs = 16u;
      kernel.walk([&](GemmOp gemm) {
        if (TileScheduleAttr sched = gemm.getTileScheduleAttr()) {
          TileScheduleAttr fitted =
              shrinkThreadTileIfSpilling(ctx, sched, regBudget, gemm.getBackend());
          gemm.setTileScheduleAttr(fitted);
          const uint32_t regs = estimateRegistersForTile(fitted, gemm.getBackend());
          if (regs > peakRegs) {
            peakRegs = regs;
          }
        }
      });

      const float ratio = static_cast<float>(regBudget) / static_cast<float>(peakRegs);
      const float occupancy = (ratio >= 1.0f) ? 1.0f : ratio;
      kernel.setEstimatedRegsPerThreadAttr(
          builder.getI32IntegerAttr(static_cast<int32_t>(peakRegs)));
      kernel.setEstimatedOccupancyAttr(builder.getF32FloatAttr(occupancy));
    });
  }
};

}

std::unique_ptr<Pass> createRegisterPressureOccupancyPass() {
  return std::make_unique<RegisterPressureOccupancyPassImpl>();
}

}