#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"
#include "PmGir/Transforms/Passes.h"

#include "mlir/IR/Builders.h"
#include "mlir/Pass/Pass.h"

namespace mlir::pmgir {

namespace {

struct SplitKMultiPassLowererImpl
    : public PassWrapper<SplitKMultiPassLowererImpl, OperationPass<ModuleOp>> {
  MLIR_DEFINE_EXPLICIT_INTERNAL_INLINE_TYPE_ID(SplitKMultiPassLowererImpl)

  StringRef getArgument() const final { return "pmgir-split-k-lowerer"; }
  StringRef getDescription() const final {
    return "Enforce RNS-CRT Split-K hard ceiling K_split <= 8192 across multi-pass reductions";
  }

  void runOnOperation() override {
    ModuleOp module = getOperation();
    SmallVector<GemmOp, 16> oversized;

    module.walk([&](GemmOp gemm) {
      if (gemm.getBackend() == NumericBackend::RnsCrt8Prime &&
          gemm.getK() > kRnsSplitKCeiling) {
        oversized.push_back(gemm);
      }
    });

    for (GemmOp gemm : oversized) {
      const int64_t totalK = gemm.getK();
      const int64_t passCount = (totalK + kRnsSplitKCeiling - 1) / kRnsSplitKCeiling;
      OpBuilder builder(gemm);
      Location loc = gemm.getLoc();
      SmallVector<Value, 8> partials;

      for (int64_t passIdx = 0; passIdx < passCount; ++passIdx) {
        const int64_t remaining = totalK - passIdx * kRnsSplitKCeiling;
        const int64_t chunkK = (remaining < kRnsSplitKCeiling) ? remaining : kRnsSplitKCeiling;
        auto subGemm = builder.create<GemmOp>(
            loc, gemm.getResult().getType(), gemm.getLhs(), gemm.getRhs(), Value(),
            builder.getI64IntegerAttr(gemm.getM()), builder.getI64IntegerAttr(gemm.getN()),
            builder.getI64IntegerAttr(chunkK), gemm.getTierAttr(), gemm.getBackendAttr(),
            EpilogueKindAttr::get(&getContext(), EpilogueKind::None),
            builder.getI32IntegerAttr(1), gemm.getTileScheduleAttr(), gemm.getSwizzleAttr());
        partials.push_back(subGemm.getResult());
      }

      auto reduced = builder.create<SplitKReduceOp>(
          loc, gemm.getResult().getType(), partials,
          builder.getI64IntegerAttr(kRnsSplitKCeiling), builder.getI64IntegerAttr(totalK));

      Value finalVal = reduced.getReduced();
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

std::unique_ptr<Pass> createSplitKMultiPassLowererPass() {
  return std::make_unique<SplitKMultiPassLowererImpl>();
}

}