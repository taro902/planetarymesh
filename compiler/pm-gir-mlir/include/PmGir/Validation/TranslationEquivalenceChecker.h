#ifndef PMGIR_VALIDATION_TRANSLATIONEQUIVALENCECHECKER_H
#define PMGIR_VALIDATION_TRANSLATIONEQUIVALENCECHECKER_H

#include <cstdint>

#include "mlir/IR/BuiltinOps.h"
#include "mlir/Support/LogicalResult.h"
#include "llvm/Support/raw_ostream.h"

namespace mlir::pmgir {

struct SemanticFingerprint {
  uint64_t totalGemmMacs = 0;
  uint32_t kernelCount = 0;
  uint32_t strictKernelCount = 0;
  uint32_t splitKMaxChunk = 0;
  uint32_t maxRnsTileK = 0;
  uint32_t maxOzakiTileK = 0;
  bool swizzleBijective = true;
  bool shapesValid = true;
  bool deadlockFree = true;
  bool tiersValid = true;
};

struct EquivalenceReport {
  SemanticFingerprint before;
  SemanticFingerprint after;
  bool equivalent = false;
  uint64_t certificateHash = 0;
};

SemanticFingerprint computeSemanticFingerprint(mlir::ModuleOp module);
EquivalenceReport checkTranslationEquivalence(mlir::ModuleOp beforeModule,
                                              mlir::ModuleOp afterModule);
void emitLean4CertificateJson(const EquivalenceReport &report, llvm::raw_ostream &os);

}

#endif