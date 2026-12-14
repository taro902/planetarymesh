#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"
#include "PmGir/Transforms/Passes.h"

#include "mlir/IR/Builders.h"
#include "mlir/Pass/Pass.h"

namespace mlir::pmgir {

namespace {

uint32_t sanitizeSubgroupSize(uint32_t raw) {
  if (raw == 8u || raw == 16u || raw == 32u || raw == 64u) {
    return raw;
  }
  return 32u;
}

struct WavefrontBvhCompactionPassImpl
    : public PassWrapper<WavefrontBvhCompactionPassImpl, OperationPass<ModuleOp>> {
  MLIR_DEFINE_EXPLICIT_INTERNAL_INLINE_TYPE_ID(WavefrontBvhCompactionPassImpl)

  StringRef getArgument() const final { return "pmgir-wavefront-bvh-compaction"; }
  StringRef getDescription() const final {
    return "Lower wavefront BVH ray traversal queues into subgroup-compacted Philox-4x32-10 dispatches";
  }

  void runOnOperation() override {
    ModuleOp module = getOperation();

    module.walk([&](KernelOp kernel) {
      uint32_t hwSubgroup = 32u;
      if (HardwareProfileAttr hw = kernel.getHwProfileAttr()) {
        hwSubgroup = sanitizeSubgroupSize(hw.getSubgroupSize());
      }
      SmallVector<WavefrontRayCompactOp, 8> ops;
      kernel.walk([&](WavefrontRayCompactOp op) { ops.push_back(op); });

      for (WavefrontRayCompactOp op : ops) {
        OpBuilder builder(op);
        op.setSubgroupSizeAttr(builder.getI32IntegerAttr(static_cast<int32_t>(hwSubgroup)));
        if (op.getPhiloxSeed() == 0) {
          op.setPhiloxSeedAttr(builder.getI32IntegerAttr(0x504D5259));
        }
        builder.setInsertionPointAfter(op);
        if (!isa_and_nonnull<BarrierOp>(op->getNextNode())) {
          builder.create<BarrierOp>(op.getLoc(), builder.getStringAttr("workgroup"));
        }
      }
    });
  }
};

}

std::unique_ptr<Pass> createWavefrontBvhCompactionPass() {
  return std::make_unique<WavefrontBvhCompactionPassImpl>();
}

}