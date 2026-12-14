#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"
#include "PmGir/Transforms/Passes.h"

#include "mlir/IR/Builders.h"
#include "mlir/Pass/Pass.h"

namespace mlir::pmgir {

namespace {

uint32_t chooseOptimalEllpackBlock(uint32_t requested, uint32_t subgroupSize) {
  if (requested == 8u || requested == 16u || requested == 32u) {
    return requested;
  }
  return (subgroupSize >= 32u) ? 16u : 8u;
}

struct BlockedEllpackSparsePassImpl
    : public PassWrapper<BlockedEllpackSparsePassImpl, OperationPass<ModuleOp>> {
  MLIR_DEFINE_EXPLICIT_INTERNAL_INLINE_TYPE_ID(BlockedEllpackSparsePassImpl)

  StringRef getArgument() const final { return "pmgir-blocked-ellpack-sparse"; }
  StringRef getDescription() const final {
    return "Normalize and tile Blocked-ELLPACK sparse matrix multiplications for uniform SIMD execution";
  }

  void runOnOperation() override {
    ModuleOp module = getOperation();
    OpBuilder builder(&getContext());

    module.walk([&](KernelOp kernel) {
      uint32_t subgroupSize = 32u;
      if (HardwareProfileAttr hw = kernel.getHwProfileAttr()) {
        subgroupSize = hw.getSubgroupSize();
      }
      kernel.walk([&](BlockedEllpackSpmmOp spmm) {
        const uint32_t bs =
            chooseOptimalEllpackBlock(static_cast<uint32_t>(spmm.getBlockSize()), subgroupSize);
        spmm.setBlockSizeAttr(builder.getI32IntegerAttr(static_cast<int32_t>(bs)));
        const uint32_t maxBlocks = static_cast<uint32_t>(spmm.getMaxBlocksPerRow());
        const uint32_t paddedMaxBlocks = (maxBlocks == 0u) ? 1u : ((maxBlocks + 3u) & ~3u);
        spmm.setMaxBlocksPerRowAttr(
            builder.getI32IntegerAttr(static_cast<int32_t>(paddedMaxBlocks)));
      });
    });
  }
};

}

std::unique_ptr<Pass> createBlockedEllpackSparsePass() {
  return std::make_unique<BlockedEllpackSparsePassImpl>();
}

}