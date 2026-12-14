#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"
#include "PmGir/IR/PmGirTypes.h"
#include "PmGir/Transforms/Passes.h"

#include "mlir/IR/Builders.h"
#include "mlir/Pass/Pass.h"

namespace mlir::pmgir {

namespace {

struct RnsCrtEightPrimeLoweringPassImpl
    : public PassWrapper<RnsCrtEightPrimeLoweringPassImpl, OperationPass<ModuleOp>> {
  MLIR_DEFINE_EXPLICIT_INTERNAL_INLINE_TYPE_ID(RnsCrtEightPrimeLoweringPassImpl)

  StringRef getArgument() const final { return "pmgir-rns-crt-lowering"; }
  StringRef getDescription() const final {
    return "Lower StrictBitExact RNS-CRT GEMM into 8-prime K<=1024 FMA tiles and Garner MRC reconstruction";
  }

  void runOnOperation() override {
    ModuleOp module = getOperation();
    MLIRContext *ctx = &getContext();
    SmallVector<GemmOp, 16> targets;

    module.walk([&](GemmOp gemm) {
      if (gemm.getBackend() == NumericBackend::RnsCrt8Prime) {
        targets.push_back(gemm);
      }
    });

    for (GemmOp gemm : targets) {
      const int64_t kPerPass =
          (gemm.getK() + gemm.getSplitKPasses() - 1) / gemm.getSplitKPasses();
      if (kPerPass > kRnsSplitKCeiling) {
        gemm.emitOpError("run pmgir-split-k-lowerer before RNS-CRT lowering when K > 8192");
        signalPassFailure();
        return;
      }

      OpBuilder builder(gemm);
      Location loc = gemm.getLoc();
      const uint32_t tileK = static_cast<uint32_t>(
          std::min<int64_t>(kPerPass, static_cast<int64_t>(kRnsFmaTileK)));

      auto lhsTileTy = RnsTileType::get(ctx, gemm.getM(), gemm.getK(), kRnsPrimeCount);
      auto rhsTileTy = RnsTileType::get(ctx, gemm.getK(), gemm.getN(), kRnsPrimeCount);
      auto accTileTy = RnsTileType::get(ctx, gemm.getM(), gemm.getN(), kRnsPrimeCount);

      auto encLhs = builder.create<RnsEncodeOp>(loc, lhsTileTy, gemm.getLhs(),
                                                builder.getI32IntegerAttr(kRnsPrimeCount));
      auto encRhs = builder.create<RnsEncodeOp>(loc, rhsTileTy, gemm.getRhs(),
                                                builder.getI32IntegerAttr(kRnsPrimeCount));
      auto fmaTile = builder.create<RnsFmaTileOp>(
          loc, accTileTy, encLhs.getResidues(), encRhs.getResidues(),
          builder.getI32IntegerAttr(static_cast<int32_t>(tileK)),
          builder.getI32IntegerAttr(static_cast<int32_t>(kRnsCenteredMaxAbs)));

      const bool projectM61 = gemm.getTier() == DeterminismTier::StrictBitExact;
      auto recon = builder.create<GarnerReconstructOp>(
          loc, gemm.getResult().getType(), fmaTile.getAccum(),
          builder.getBoolAttr(projectM61));

      Value finalVal = recon.getOutput();
      if (gemm.getEpilogue() != EpilogueKind::None) {
        auto act = builder.create<Q824ActivationOp>(
            loc, gemm.getResult().getType(), finalVal,
            EpilogueKindAttr::get(ctx, gemm.getEpilogue()), builder.getI32IntegerAttr(5));
        finalVal = act.getOutput();
      }

      gemm.getResult().replaceAllUsesWith(finalVal);
      gemm.erase();
    }
  }
};

}

std::unique_ptr<Pass> createRnsCrtEightPrimeLoweringPass() {
  return std::make_unique<RnsCrtEightPrimeLoweringPassImpl>();
}

}