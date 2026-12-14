#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"
#include "PmGir/IR/PmGirTypes.h"

namespace mlir::pmgir {

namespace {

bool backendAllowedForTier(NumericBackend backend, DeterminismTier tier) {
  switch (tier) {
  case DeterminismTier::StrictBitExact:
    return backend == NumericBackend::RnsCrt8Prime ||
           backend == NumericBackend::MinamiOzaki ||
           backend == NumericBackend::Q824Remez;
  case DeterminismTier::BoundedHigham:
    return true;
  case DeterminismTier::VisualizationOnly:
    return true;
  }
  return false;
}

bool tierAtLeastAsStrict(DeterminismTier opTier, DeterminismTier kernelTier) {
  return static_cast<uint32_t>(opTier) <= static_cast<uint32_t>(kernelTier);
}

}

LogicalResult checkDeterminismTiers(Operation *root) {
  if (root == nullptr) {
    return failure();
  }
  bool failed = false;

  root->walk([&](KernelOp kernel) {
    const DeterminismTier kernelTier = kernel.getTier();
    kernel.walk([&](GemmOp gemm) {
      if (!tierAtLeastAsStrict(gemm.getTier(), kernelTier)) {
        gemm.emitOpError("GEMM op determinism tier is weaker than enclosing kernel tier");
        failed = true;
      }
      if (!backendAllowedForTier(gemm.getBackend(), kernelTier)) {
        gemm.emitOpError("numeric backend is forbidden under StrictBitExact kernel tier");
        failed = true;
      }
    });

    kernel.walk([&](Q824ActivationOp act) {
      if (kernelTier == DeterminismTier::StrictBitExact && act.getRemezDegree() != 5) {
        act.emitOpError("StrictBitExact Q8.24 activation requires exact Remez degree 5");
        failed = true;
      }
    });

    kernel.walk([&](ThreeBinReduceOp red) {
      if (kernelTier == DeterminismTier::StrictBitExact && red.getPrecisionBits() < 72) {
        red.emitOpError("StrictBitExact reduction requires >= 72-bit 3-bin superaccumulator");
        failed = true;
      }
    });

    kernel.walk([&](Operation *op) {
      for (Type resTy : op->getResultTypes()) {
        if (auto tensorTy = dyn_cast<PmGirTensorType>(resTy)) {
          if (!tierAtLeastAsStrict(tensorTy.getTier(), kernelTier)) {
            op->emitOpError("result tensor determinism tier weaker than kernel tier");
            failed = true;
          }
        }
      }
    });
  });

  return failed ? failure() : success();
}

}