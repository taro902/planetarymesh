#ifndef PMGIR_TRANSFORMS_PASSES_H
#define PMGIR_TRANSFORMS_PASSES_H

#include <memory>

#include "mlir/IR/BuiltinOps.h"
#include "mlir/Pass/Pass.h"

namespace mlir::pmgir {

#define GEN_PASS_DECL
#include "PmGir/Transforms/Passes.h.inc"
#define GEN_PASS_DECL
#include "PmGir/Transforms/AffineDependenceValidator.h.inc"

std::unique_ptr<mlir::Pass> createPolyhedralThreeLevelTilingPass();
std::unique_ptr<mlir::Pass> createXorSwizzleBankConflictPass();
std::unique_ptr<mlir::Pass> createRnsCrtEightPrimeLoweringPass();
std::unique_ptr<mlir::Pass> createSplitKMultiPassLowererPass();
std::unique_ptr<mlir::Pass> createMinamiOzakiIterativeLoweringPass();
std::unique_ptr<mlir::Pass> createEpilogueFusionPass();
std::unique_ptr<mlir::Pass> createFuseMegakernelPass();
std::unique_ptr<mlir::Pass> createBlockedEllpackSparsePass();
std::unique_ptr<mlir::Pass> createWavefrontBvhCompactionPass();
std::unique_ptr<mlir::Pass> createVirtualPadTo64AlignmentPass();
std::unique_ptr<mlir::Pass> createRegisterPressureOccupancyPass();
std::unique_ptr<mlir::Pass> createAffineDependenceValidatorPass();

#define GEN_PASS_REGISTRATION
#include "PmGir/Transforms/Passes.h.inc"
#define GEN_PASS_REGISTRATION
#include "PmGir/Transforms/AffineDependenceValidator.h.inc"

}

#endif