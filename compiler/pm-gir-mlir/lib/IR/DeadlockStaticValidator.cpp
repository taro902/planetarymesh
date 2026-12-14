#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"

#include "mlir/IR/Operation.h"

namespace mlir::pmgir {

namespace {

bool isInsideNonUniformBranch(Operation *op) {
  Operation *parent = op->getParentOp();
  while (parent != nullptr) {
    if (auto branch = dyn_cast<ThreadBranchOp>(parent)) {
      if (!branch.getIsUniform()) {
        return true;
      }
    }
    if (isa<KernelOp>(parent)) {
      break;
    }
    parent = parent->getParentOp();
  }
  return false;
}

bool hasBalancedBarriersInUniformBranch(ThreadBranchOp branch) {
  if (branch.getElseRegion().empty()) {
    bool hasBarrier = false;
    branch.getThenRegion().walk([&](BarrierOp) { hasBarrier = true; });
    return !hasBarrier;
  }
  uint32_t thenBarriers = 0;
  uint32_t elseBarriers = 0;
  branch.getThenRegion().walk([&](BarrierOp) { ++thenBarriers; });
  branch.getElseRegion().walk([&](BarrierOp) { ++elseBarriers; });
  return thenBarriers == elseBarriers;
}

}

LogicalResult validateDeadlockFreedom(Operation *root) {
  if (root == nullptr) {
    return failure();
  }
  bool failed = false;

  root->walk([&](BarrierOp barrier) {
    if (isInsideNonUniformBranch(barrier)) {
      barrier.emitOpError("workgroup barrier reachable inside non-uniform thread branch");
      failed = true;
    }
  });

  root->walk([&](ThreadBranchOp branch) {
    if (branch.getIsUniform() && !hasBalancedBarriersInUniformBranch(branch)) {
      branch.emitOpError("uniform branch has asymmetric workgroup barrier counts");
      failed = true;
    }
  });

  root->walk([&](WavefrontRayCompactOp compact) {
    if (isInsideNonUniformBranch(compact)) {
      compact.emitOpError("subgroup ray compaction cannot execute inside divergent control flow");
      failed = true;
    }
  });

  return failed ? failure() : success();
}

}