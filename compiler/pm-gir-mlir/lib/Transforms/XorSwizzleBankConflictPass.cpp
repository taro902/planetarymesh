#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"
#include "PmGir/Transforms/Passes.h"

#include "mlir/Pass/Pass.h"

namespace mlir::pmgir {

namespace {

SwizzleConfigAttr computeConflictFreeSwizzle(MLIRContext *ctx, uint32_t tileK) {
  const uint32_t canonicalTk = (tileK == 64u) ? 64u : ((tileK == 32u) ? 32u : 16u);
  const uint32_t cRowV4 = canonicalTk / 4u;
  const uint32_t rowShift = (canonicalTk == 16u) ? 1u : 0u;
  const uint32_t xorMask = ((cRowV4 < 8u) ? cRowV4 : 8u) - 1u;
  return SwizzleConfigAttr::get(ctx, canonicalTk, cRowV4, rowShift, xorMask);
}

bool verifySwizzleBijectionAndBanks(SwizzleConfigAttr cfg) {
  const uint32_t tk = cfg.getTileK();
  const uint32_t cRow = cfg.getCRowV4();
  const uint32_t shift = cfg.getRowShift();
  const uint32_t mask = cfg.getXorMask();
  for (uint32_t c = 0; c < cRow; ++c) {
    uint32_t bankMask = 0u;
    for (uint32_t r = 0; r < 8u; ++r) {
      const uint32_t cSwiz = c ^ ((r >> shift) & mask);
      if (cSwiz >= cRow) {
        return false;
      }
      const uint32_t baseWord = r * tk + cSwiz * 4u;
      for (uint32_t lane = 0; lane < 4u; ++lane) {
        bankMask |= (1u << ((baseWord + lane) & 31u));
      }
    }
    if (bankMask != 0xFFFFFFFFu) {
      return false;
    }
  }
  return true;
}

struct XorSwizzleBankConflictPassImpl
    : public PassWrapper<XorSwizzleBankConflictPassImpl, OperationPass<ModuleOp>> {
  MLIR_DEFINE_EXPLICIT_INTERNAL_INLINE_TYPE_ID(XorSwizzleBankConflictPassImpl)

  StringRef getArgument() const final { return "pmgir-xor-swizzle"; }
  StringRef getDescription() const final {
    return "Attach conflict-free in-bounds vec4 XOR shared memory swizzle for T_K in {16, 32, 64}";
  }

  void runOnOperation() override {
    ModuleOp module = getOperation();
    MLIRContext *ctx = &getContext();
    bool failed = false;

    module.walk([&](GemmOp gemm) {
      uint32_t tk = 16u;
      if (TileScheduleAttr sched = gemm.getTileScheduleAttr()) {
        tk = sched.getWgTileK();
      }
      SwizzleConfigAttr cfg = computeConflictFreeSwizzle(ctx, tk);
      if (!verifySwizzleBijectionAndBanks(cfg)) {
        gemm.emitOpError("XOR swizzle verification failed bank uniqueness invariant");
        failed = true;
        return;
      }
      gemm.setSwizzleAttr(cfg);
    });

    if (failed) {
      signalPassFailure();
    }
  }
};

}

std::unique_ptr<Pass> createXorSwizzleBankConflictPass() {
  return std::make_unique<XorSwizzleBankConflictPassImpl>();
}

}