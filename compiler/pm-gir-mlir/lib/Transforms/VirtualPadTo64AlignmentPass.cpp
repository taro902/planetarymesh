#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"
#include "PmGir/IR/PmGirTypes.h"
#include "PmGir/Transforms/Passes.h"

#include "mlir/IR/Builders.h"
#include "mlir/Pass/Pass.h"

namespace mlir::pmgir {

namespace {

int64_t alignUp64(int64_t dim) {
  if (dim <= 0) {
    return kVirtualPadAlignment;
  }
  return ((dim + kVirtualPadAlignment - 1) / kVirtualPadAlignment) * kVirtualPadAlignment;
}

struct VirtualPadTo64AlignmentPassImpl
    : public PassWrapper<VirtualPadTo64AlignmentPassImpl, OperationPass<ModuleOp>> {
  MLIR_DEFINE_EXPLICIT_INTERNAL_INLINE_TYPE_ID(VirtualPadTo64AlignmentPassImpl)

  StringRef getArgument() const final { return "pmgir-virtual-pad64"; }
  StringRef getDescription() const final {
    return "Pad inner tensor dimensions to 64-element multiples for 256-byte coalesced WebGPU storage access";
  }

  void runOnOperation() override {
    ModuleOp module = getOperation();
    MLIRContext *ctx = &getContext();
    SmallVector<GemmOp, 16> gemms;

    module.walk([&](GemmOp gemm) { gemms.push_back(gemm); });

    for (GemmOp gemm : gemms) {
      OpBuilder builder(gemm);
      Location loc = gemm.getLoc();

      auto maybePadOperand = [&](Value operand, int64_t logicalInner) -> Value {
        if ((logicalInner % kVirtualPadAlignment) == 0) {
          return operand;
        }
        if (operand.getDefiningOp<PadTo64Op>()) {
          return operand;
        }
        const int64_t paddedInner = alignUp64(logicalInner);
        Type outTy = operand.getType();
        if (auto tTy = dyn_cast<PmGirTensorType>(outTy)) {
          outTy = PmGirTensorType::get(ctx, tTy.getShape(), tTy.getElementType(), paddedInner,
                                       tTy.getTier());
        }
        auto padOp = builder.create<PadTo64Op>(loc, outTy, operand,
                                               builder.getI64IntegerAttr(logicalInner),
                                               builder.getI64IntegerAttr(paddedInner));
        return padOp.getPadded();
      };

      Value newLhs = maybePadOperand(gemm.getLhs(), gemm.getK());
      Value newRhs = maybePadOperand(gemm.getRhs(), gemm.getN());
      gemm.getLhsMutable().assign(newLhs);
      gemm.getRhsMutable().assign(newRhs);
    }
  }
};

}

std::unique_ptr<Pass> createVirtualPadTo64AlignmentPass() {
  return std::make_unique<VirtualPadTo64AlignmentPassImpl>();
}

}