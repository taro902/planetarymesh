#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"
#include "PmGir/IR/PmGirTypes.h"
#include "PmGir/Transforms/Passes.h"

#include "mlir/IR/Builders.h"
#include "mlir/Pass/Pass.h"

namespace mlir::pmgir {

namespace {

struct MinamiOzakiIterativeLoweringPassImpl
    : public PassWrapper<MinamiOzakiIterativeLoweringPassImpl, OperationPass<ModuleOp>> {
  MLIR_DEFINE_EXPLICIT_INTERNAL_INLINE_TYPE_ID(MinamiOzakiIterativeLoweringPassImpl)

  StringRef getArgument() const final { return "pmgir-minami-ozaki-lowering"; }
  StringRef getDescription() const final {
    return "Lower outlier-tolerant GEMM into 4-slice Minami-Ozaki K<=256 FMA tiles";
  }

  void runOnOperation() override {
    ModuleOp module = getOperation();
    MLIRContext *ctx = &getContext();
    SmallVector<GemmOp, 16> targets;

    module.walk([&](GemmOp gemm) {
      if (gemm.getBackend() == NumericBackend::MinamiOzaki) {
        targets.push_back(gemm);
      }
    });

    for (GemmOp gemm : targets) {
      OpBuilder builder(gemm);
      Location loc = gemm.getLoc();
      constexpr uint32_t kExactSliceCount = 4u;
      const uint32_t tileK = static_cast<uint32_t>(
          std::min<int64_t>(gemm.getK(), static_cast<int64_t>(kOzakiFmaTileK)));

      auto lhsSliceTy = OzakiSliceType::get(ctx, gemm.getM(), gemm.getK(), kExactSliceCount);
      auto rhsSliceTy = OzakiSliceType::get(ctx, gemm.getK(), gemm.getN(), kExactSliceCount);

      auto sliceLhs = builder.create<OzakiSliceOp>(
          loc, lhsSliceTy, gemm.getLhs(),
          builder.getI32IntegerAttr(static_cast<int32_t>(kExactSliceCount)),
          builder.getI32IntegerAttr(static_cast<int32_t>(kOzakiDeltaShift)));
      auto sliceRhs = builder.create<OzakiSliceOp>(
          loc, rhsSliceTy, gemm.getRhs(),
          builder.getI32IntegerAttr(static_cast<int32_t>(kExactSliceCount)),
          builder.getI32IntegerAttr(static_cast<int32_t>(kOzakiDeltaShift)));

      auto fma = builder.create<OzakiFmaTileOp>(
          loc, gemm.getResult().getType(), sliceLhs.getSlices(), sliceRhs.getSlices(),
          builder.getI32IntegerAttr(static_cast<int32_t>(tileK)),
          builder.getI32IntegerAttr(static_cast<int32_t>(kOzakiMaxDigit)));

      auto reduced = builder.create<ThreeBinReduceOp>(
          loc, gemm.getResult().getType(), fma.getAccum(), builder.getI32IntegerAttr(72));

      Value finalVal = reduced.getOutput();
      if (gemm.getEpilogue() != EpilogueKind::None) {
        auto act = builder.create<Q824ActivationOp>(
            loc, gemm.getResult().getType(), finalVal, gemm.getEpilogueAttr(),
            builder.getI32IntegerAttr(5));
        finalVal = act.getOutput();
      }

      gemm.getResult().replaceAllUsesWith(finalVal);
      gemm.erase();
    }
  }
};

}

std::unique_ptr<Pass> createMinamiOzakiIterativeLoweringPass() {
  return std::make_unique<MinamiOzakiIterativeLoweringPassImpl>();
}

}