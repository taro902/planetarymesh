#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"
#include "PmGir/Transforms/Passes.h"

#include "mlir/Pass/Pass.h"

namespace mlir::pmgir {

namespace {

struct EpilogueFusionPassImpl
    : public PassWrapper<EpilogueFusionPassImpl, OperationPass<ModuleOp>> {
  MLIR_DEFINE_EXPLICIT_INTERNAL_INLINE_TYPE_ID(EpilogueFusionPassImpl)

  StringRef getArgument() const final { return "pmgir-epilogue-fusion"; }
  StringRef getDescription() const final {
    return "Fuse deterministic Q8.24 Remez activations and bias additions into GEMM epilogues";
  }

  void runOnOperation() override {
    ModuleOp module = getOperation();
    SmallVector<Q824ActivationOp, 16> toErase;

    module.walk([&](Q824ActivationOp act) {
      auto producer = act.getInput().getDefiningOp<GemmOp>();
      if (!producer) {
        return;
      }
      if (!producer.getResult().hasOneUse()) {
        return;
      }
      if (producer.getEpilogue() != EpilogueKind::None) {
        return;
      }
      if (producer.getResult().getType() != act.getOutput().getType()) {
        return;
      }
      producer.setEpilogueAttr(act.getKindAttr());
      act.getOutput().replaceAllUsesWith(producer.getResult());
      toErase.push_back(act);
    });

    for (Q824ActivationOp act : toErase) {
      act.erase();
    }
  }
};

}

std::unique_ptr<Pass> createEpilogueFusionPass() {
  return std::make_unique<EpilogueFusionPassImpl>();
}

}