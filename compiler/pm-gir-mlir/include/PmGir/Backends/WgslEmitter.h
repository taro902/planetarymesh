#ifndef PMGIR_BACKENDS_WGSLEMITTER_H
#define PMGIR_BACKENDS_WGSLEMITTER_H

#include "PmGir/IR/PmGirOps.h"
#include "mlir/IR/BuiltinOps.h"
#include "mlir/Support/LogicalResult.h"
#include "llvm/Support/raw_ostream.h"

namespace mlir::pmgir {

struct WgslEmitOptions {
  bool emitFtzHelpers = true;
  bool emitSubgroupHints = false;
  uint32_t workgroupSizeX = 16;
  uint32_t workgroupSizeY = 16;
};

mlir::LogicalResult emitKernelToWgsl(KernelOp kernel, llvm::raw_ostream &os,
                                     const WgslEmitOptions &options = {});
mlir::LogicalResult emitModuleToWgsl(mlir::ModuleOp module, llvm::raw_ostream &os,
                                     const WgslEmitOptions &options = {});

}

#endif