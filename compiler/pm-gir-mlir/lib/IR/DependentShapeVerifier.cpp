#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"
#include "PmGir/IR/PmGirTypes.h"

namespace mlir::pmgir {

namespace {

LogicalResult verifyGemmTensorShapes(GemmOp gemm) {
  auto lhsTy = dyn_cast<PmGirTensorType>(gemm.getLhs().getType());
  auto rhsTy = dyn_cast<PmGirTensorType>(gemm.getRhs().getType());
  auto resTy = dyn_cast<PmGirTensorType>(gemm.getResult().getType());

  if (lhsTy) {
    auto s = lhsTy.getShape();
    if (s.size() != 2 || s[0] != gemm.getM() || s[1] != gemm.getK()) {
      return gemm.emitOpError("lhs tensor shape disagrees with declared (M, K)");
    }
  }
  if (rhsTy) {
    auto s = rhsTy.getShape();
    if (s.size() != 2 || s[0] != gemm.getK() || s[1] != gemm.getN()) {
      return gemm.emitOpError("rhs tensor shape disagrees with declared (K, N)");
    }
  }
  if (resTy) {
    auto s = resTy.getShape();
    if (s.size() != 2 || s[0] != gemm.getM() || s[1] != gemm.getN()) {
      return gemm.emitOpError("result tensor shape disagrees with declared (M, N)");
    }
  }
  if (Value biasVal = gemm.getBias()) {
    if (auto biasTy = dyn_cast<PmGirTensorType>(biasVal.getType())) {
      auto s = biasTy.getShape();
      if (s.empty() || s.back() != gemm.getN()) {
        return gemm.emitOpError("bias innermost dimension must equal N");
      }
    }
  }
  return success();
}

LogicalResult verifyEllpackShapes(BlockedEllpackSpmmOp spmm) {
  auto lhsTy = spmm.getSparseLhs().getType();
  const uint32_t bs = static_cast<uint32_t>(spmm.getBlockSize());
  if (bs != 8u && bs != 16u && bs != 32u) {
    return spmm.emitOpError("Blocked-ELLPACK block_size must be in {8, 16, 32}");
  }
  if (lhsTy.getBlockSize() != bs) {
    return spmm.emitOpError("operand block_size mismatch with op attribute");
  }
  if ((lhsTy.getRows() % bs) != 0 || (lhsTy.getCols() % bs) != 0) {
    return spmm.emitOpError("Blocked-ELLPACK dimensions must be multiples of block_size");
  }
  if (auto rhsTy = dyn_cast<PmGirTensorType>(spmm.getDenseRhs().getType())) {
    auto s = rhsTy.getShape();
    if (s.size() != 2 || s[0] != lhsTy.getCols()) {
      return spmm.emitOpError("dense rhs rows must match sparse lhs cols");
    }
  }
  return success();
}

}

LogicalResult verifyDependentShapes(Operation *root) {
  if (root == nullptr) {
    return failure();
  }
  bool failed = false;

  root->walk([&](GemmOp gemm) {
    if (failed) {
      return;
    }
    if (mlir::failed(verifyGemmTensorShapes(gemm))) {
      failed = true;
    }
  });

  root->walk([&](BlockedEllpackSpmmOp spmm) {
    if (mlir::failed(verifyEllpackShapes(spmm))) {
      failed = true;
    }
  });

  root->walk([&](RnsFmaTileOp rnsOp) {
    auto l = rnsOp.getLhs().getType();
    auto r = rnsOp.getRhs().getType();
    auto a = rnsOp.getAccum().getType();
    if (l.getPrimeCount() != kRnsPrimeCount || r.getPrimeCount() != kRnsPrimeCount ||
        a.getPrimeCount() != kRnsPrimeCount) {
      rnsOp.emitOpError("RNS tiles must carry exact 8-prime residue count");
      failed = true;
    }
    if (l.getCols() != r.getRows() || a.getRows() != l.getRows() || a.getCols() != r.getCols()) {
      rnsOp.emitOpError("RNS tile contraction dimensions mismatch");
      failed = true;
    }
  });

  root->walk([&](OzakiFmaTileOp ozOp) {
    auto l = ozOp.getLhs().getType();
    auto r = ozOp.getRhs().getType();
    if (l.getCols() != r.getRows()) {
      ozOp.emitOpError("Minami-Ozaki tile contraction dimensions mismatch");
      failed = true;
    }
  });

  return failed ? failure() : success();
}

}