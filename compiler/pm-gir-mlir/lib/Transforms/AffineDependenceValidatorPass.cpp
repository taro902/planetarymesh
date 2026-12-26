#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"
#include "PmGir/Transforms/Passes.h"

#include "mlir/IR/BuiltinAttributes.h"
#include "mlir/Pass/Pass.h"

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <limits>
#include <memory>
#include <vector>

namespace mlir::pmgir {

namespace {

constexpr uint32_t kDefaultMinSmemBytes = 2048u;
constexpr uint32_t kDefaultMaxSmemBytes = 16384u;
constexpr uint32_t kDefaultAlignBytes = 16u;
constexpr uint32_t kDefaultElemBytes = 4u;
constexpr uint32_t kBankStripeBytes = 128u;

bool isLexPositive(const std::vector<int64_t> &vec) {
  for (int64_t entry : vec) {
    if (entry > 0) {
      return true;
    }
    if (entry < 0) {
      return false;
    }
  }
  return false;
}

bool checkedMulI64(int64_t a, int64_t b, int64_t &out) {
  if (a == 0 || b == 0) {
    out = 0;
    return true;
  }
  if (a > 0) {
    if (b > 0) {
      if (a > std::numeric_limits<int64_t>::max() / b) {
        return false;
      }
    } else {
      if (b < std::numeric_limits<int64_t>::min() / a) {
        return false;
      }
    }
  } else {
    if (b > 0) {
      if (a < std::numeric_limits<int64_t>::min() / b) {
        return false;
      }
    } else {
      if (a < std::numeric_limits<int64_t>::max() / b) {
        return false;
      }
    }
  }
  out = a * b;
  return true;
}

bool checkedAddI64(int64_t a, int64_t b, int64_t &out) {
  if (b > 0 && a > std::numeric_limits<int64_t>::max() - b) {
    return false;
  }
  if (b < 0 && a < std::numeric_limits<int64_t>::min() - b) {
    return false;
  }
  out = a + b;
  return true;
}

bool isTransformedDependenceValid(const std::vector<std::vector<int64_t>> &transform,
                                  const std::vector<int64_t> &dep) {
  if (transform.empty() || dep.empty()) {
    return false;
  }
  std::vector<int64_t> transformed;
  transformed.reserve(transform.size());
  for (const auto &row : transform) {
    if (row.size() != dep.size()) {
      return false;
    }
    int64_t acc = 0;
    for (size_t col = 0; col < dep.size(); ++col) {
      int64_t prod = 0;
      if (!checkedMulI64(row[col], dep[col], prod)) {
        return false;
      }
      if (!checkedAddI64(acc, prod, acc)) {
        return false;
      }
    }
    transformed.push_back(acc);
  }
  return isLexPositive(transformed);
}

bool isSmemEnvelopeValid(uint32_t smemBytes, uint32_t minBytes, uint32_t maxBytes,
                         uint32_t alignBytes) {
  if (alignBytes < kDefaultAlignBytes || (alignBytes % kDefaultAlignBytes) != 0u) {
    return false;
  }
  if (smemBytes < minBytes || smemBytes > maxBytes) {
    return false;
  }
  return (smemBytes % kDefaultAlignBytes) == 0u && (smemBytes % alignBytes) == 0u;
}

bool isBankConflictFreeStride(uint32_t bk, uint32_t elemBytes, uint32_t padBytes) {
  if (bk == 0u || elemBytes == 0u) {
    return false;
  }
  const uint64_t prod = static_cast<uint64_t>(bk) * static_cast<uint64_t>(elemBytes);
  if (prod > std::numeric_limits<uint64_t>::max() - static_cast<uint64_t>(padBytes)) {
    return false;
  }
  const uint64_t strideBytes = prod + static_cast<uint64_t>(padBytes);
  return (strideBytes % kBankStripeBytes) != 0u;
}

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
  uint32_t thenBarriers = 0u;
  uint32_t elseBarriers = 0u;
  branch.getThenRegion().walk([&](BarrierOp) { ++thenBarriers; });
  branch.getElseRegion().walk([&](BarrierOp) { ++elseBarriers; });
  return thenBarriers == elseBarriers;
}

bool extractNonNegU32Attr(Operation *op, StringRef name, uint32_t defaultVal, uint32_t &out) {
  Attribute raw = op->getAttr(name);
  if (!raw) {
    out = defaultVal;
    return true;
  }
  auto intAttr = dyn_cast<IntegerAttr>(raw);
  if (!intAttr) {
    return false;
  }
  const unsigned width = intAttr.getValue().getBitWidth();
  if (width == 0u || width > 64u) {
    return false;
  }
  if (intAttr.getType().isUnsignedInteger()) {
    const uint64_t val = intAttr.getValue().getZExtValue();
    if (val > std::numeric_limits<uint32_t>::max()) {
      return false;
    }
    out = static_cast<uint32_t>(val);
    return true;
  }
  const int64_t val = intAttr.getValue().getSExtValue();
  if (val < 0 || static_cast<uint64_t>(val) > std::numeric_limits<uint32_t>::max()) {
    return false;
  }
  out = static_cast<uint32_t>(val);
  return true;
}

bool extractIntVector(ArrayAttr attr, std::vector<int64_t> &out) {
  if (!attr || attr.empty()) {
    return false;
  }
  out.clear();
  out.reserve(attr.size());
  for (Attribute elem : attr) {
    auto intAttr = dyn_cast<IntegerAttr>(elem);
    if (!intAttr) {
      return false;
    }
    const unsigned width = intAttr.getValue().getBitWidth();
    if (width == 0u || width > 64u) {
      return false;
    }
    if (intAttr.getType().isUnsignedInteger()) {
      const uint64_t uval = intAttr.getValue().getZExtValue();
      if (uval > static_cast<uint64_t>(std::numeric_limits<int64_t>::max())) {
        return false;
      }
      out.push_back(static_cast<int64_t>(uval));
    } else {
      out.push_back(intAttr.getValue().getSExtValue());
    }
  }
  return true;
}

bool extractIntMatrix(ArrayAttr attr, std::vector<std::vector<int64_t>> &out) {
  if (!attr || attr.empty()) {
    return false;
  }
  out.clear();
  out.reserve(attr.size());
  size_t expectedCols = 0u;
  for (Attribute rowAttr : attr) {
    auto rowArray = dyn_cast<ArrayAttr>(rowAttr);
    if (!rowArray) {
      return false;
    }
    std::vector<int64_t> row;
    if (!extractIntVector(rowArray, row)) {
      return false;
    }
    if (expectedCols == 0u) {
      expectedCols = row.size();
    } else if (row.size() != expectedCols) {
      return false;
    }
    out.push_back(std::move(row));
  }
  return true;
}

bool validateDependenceAttrs(Operation *op,
                             const std::vector<std::vector<int64_t>> *inheritedTransform) {
  Attribute rawTransform = op->getAttr("pmgir.affine_transform");
  std::vector<std::vector<int64_t>> localTransform;
  const std::vector<std::vector<int64_t>> *activeTransform = inheritedTransform;
  if (rawTransform) {
    auto transformAttr = dyn_cast<ArrayAttr>(rawTransform);
    if (!transformAttr || !extractIntMatrix(transformAttr, localTransform)) {
      op->emitOpError("invalid pmgir.affine_transform matrix attribute");
      return false;
    }
    activeTransform = &localTransform;
  }

  Attribute rawDeps = op->getAttr("pmgir.affine_dependences");
  if (!rawDeps) {
    return true;
  }
  auto depsAttr = dyn_cast<ArrayAttr>(rawDeps);
  if (!depsAttr) {
    op->emitOpError("invalid pmgir.affine_dependences array attribute");
    return false;
  }
  for (Attribute depAttr : depsAttr) {
    auto depArray = dyn_cast<ArrayAttr>(depAttr);
    std::vector<int64_t> depVec;
    if (!depArray || !extractIntVector(depArray, depVec)) {
      op->emitOpError("invalid affine dependence vector entry");
      return false;
    }
    if (activeTransform != nullptr) {
      if (!isTransformedDependenceValid(*activeTransform, depVec)) {
        op->emitOpError("transformed affine dependence vector is not lexicographically positive");
        return false;
      }
    } else if (!isLexPositive(depVec)) {
      op->emitOpError("affine dependence vector is not lexicographically positive");
      return false;
    }
  }
  return true;
}

struct AffineDependenceValidatorPassImpl
    : public PassWrapper<AffineDependenceValidatorPassImpl, OperationPass<ModuleOp>> {
  MLIR_DEFINE_EXPLICIT_INTERNAL_INLINE_TYPE_ID(AffineDependenceValidatorPassImpl)

  uint32_t minSmemBytes;
  uint32_t maxSmemBytes;
  uint32_t alignBytes;

  AffineDependenceValidatorPassImpl()
      : minSmemBytes(kDefaultMinSmemBytes),
        maxSmemBytes(kDefaultMaxSmemBytes),
        alignBytes(kDefaultAlignBytes) {}

  StringRef getArgument() const final { return "pmgir-affine-dependence-validator"; }
  StringRef getDescription() const final {
    return "Verify affine dependence lexicographic positivity, shared memory envelope, and uniform barrier dominance";
  }

  void runOnOperation() override {
    ModuleOp module = getOperation();

    if (minSmemBytes < kDefaultMinSmemBytes || maxSmemBytes > kPortableWorkgroupSmemLimitBytes ||
        minSmemBytes > maxSmemBytes) {
      module.emitOpError("invalid shared memory bounds for affine dependence validator");
      signalPassFailure();
      return;
    }
    if (alignBytes < kDefaultAlignBytes || (alignBytes % kDefaultAlignBytes) != 0u ||
        (alignBytes & (alignBytes - 1u)) != 0u) {
      module.emitOpError("alignBytes must be a power of two multiple of 16");
      signalPassFailure();
      return;
    }

    bool failed = false;

    module.walk([&](KernelOp kernel) {
      if (failed) {
        return;
      }
      HardwareProfileAttr hw = kernel.getHwProfileAttr();
      const uint32_t effectiveMaxSmem =
          hw ? std::min(hw.getMaxSmemBytes(), maxSmemBytes) : maxSmemBytes;
      if (effectiveMaxSmem < minSmemBytes) {
        kernel.emitOpError("hardware shared memory ceiling falls below minimum envelope of ")
            << minSmemBytes << " bytes";
        failed = true;
        return;
      }
      if (!validateDependenceAttrs(kernel.getOperation(), nullptr)) {
        failed = true;
        return;
      }
    });

    module.walk([&](GemmOp gemm) {
      if (failed) {
        return;
      }
      KernelOp parentKernel = gemm->getParentOfType<KernelOp>();
      const std::vector<std::vector<int64_t>> *inheritedTransformPtr = nullptr;
      std::vector<std::vector<int64_t>> inheritedTransform;
      uint32_t effectiveMaxSmem = maxSmemBytes;
      if (parentKernel) {
        if (HardwareProfileAttr hw = parentKernel.getHwProfileAttr()) {
          effectiveMaxSmem = std::min(hw.getMaxSmemBytes(), maxSmemBytes);
        }
        if (auto parentTransformAttr =
                parentKernel->getAttrOfType<ArrayAttr>("pmgir.affine_transform")) {
          if (extractIntMatrix(parentTransformAttr, inheritedTransform)) {
            inheritedTransformPtr = &inheritedTransform;
          }
        }
      }
      if (!validateDependenceAttrs(gemm.getOperation(), inheritedTransformPtr)) {
        failed = true;
        return;
      }
      if (TileScheduleAttr sched = gemm.getTileScheduleAttr()) {
        if (!isSmemEnvelopeValid(sched.getSmemBytes(), minSmemBytes, effectiveMaxSmem,
                                 alignBytes)) {
          gemm.emitOpError("tile schedule smem_bytes violates envelope [")
              << minSmemBytes << ", " << effectiveMaxSmem << "] or " << alignBytes
              << "-byte alignment";
          failed = true;
          return;
        }
        uint32_t elemBytes = kDefaultElemBytes;
        uint32_t padBytes = 0u;
        if (!extractNonNegU32Attr(gemm.getOperation(), "pmgir.elem_bytes", kDefaultElemBytes,
                                  elemBytes) ||
            elemBytes == 0u) {
          gemm.emitOpError("invalid pmgir.elem_bytes attribute");
          failed = true;
          return;
        }
        if (!extractNonNegU32Attr(gemm.getOperation(), "pmgir.smem_pad_bytes", 0u, padBytes)) {
          gemm.emitOpError("invalid pmgir.smem_pad_bytes attribute");
          failed = true;
          return;
        }
        if ((!gemm.getSwizzleAttr() || gemm->hasAttr("pmgir.smem_pad_bytes")) &&
            !isBankConflictFreeStride(sched.getWgTileK(), elemBytes, padBytes)) {
          gemm.emitOpError("tile schedule stride violates bank-conflict guard mod 128");
          failed = true;
          return;
        }
      }
    });

    module.walk([&](BarrierOp barrier) {
      if (failed) {
        return;
      }
      if (isInsideNonUniformBranch(barrier)) {
        barrier.emitOpError("workgroup barrier reachable inside non-uniform thread branch");
        failed = true;
      }
    });

    module.walk([&](ThreadBranchOp branch) {
      if (failed) {
        return;
      }
      if (branch.getIsUniform() && !hasBalancedBarriersInUniformBranch(branch)) {
        branch.emitOpError("uniform branch has asymmetric workgroup barrier counts");
        failed = true;
      }
    });

    module.walk([&](WavefrontRayCompactOp compact) {
      if (failed) {
        return;
      }
      if (isInsideNonUniformBranch(compact)) {
        compact.emitOpError("subgroup ray compaction cannot execute inside divergent control flow");
        failed = true;
      }
    });

    if (failed) {
      signalPassFailure();
    }
  }
};

}

std::unique_ptr<Pass> createAffineDependenceValidatorPass() {
  return std::make_unique<AffineDependenceValidatorPassImpl>();
}

}
