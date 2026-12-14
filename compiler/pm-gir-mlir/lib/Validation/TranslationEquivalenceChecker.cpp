#include "PmGir/Validation/TranslationEquivalenceChecker.h"
#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"

namespace mlir::pmgir {

namespace {

uint64_t fnv1aMix(uint64_t hash, uint64_t value) {
  constexpr uint64_t kPrime = 1099511628211ULL;
  for (uint32_t i = 0; i < 8u; ++i) {
    hash ^= (value >> (i * 8u)) & 0xFFu;
    hash *= kPrime;
  }
  return hash;
}

bool checkSwizzleConfig(SwizzleConfigAttr cfg) {
  const uint32_t tk = cfg.getTileK();
  const uint32_t cRow = cfg.getCRowV4();
  const uint32_t shift = cfg.getRowShift();
  const uint32_t mask = cfg.getXorMask();
  if (tk != 16u && tk != 32u && tk != 64u) {
    return false;
  }
  for (uint32_t r = 0; r < 64u; ++r) {
    uint32_t seen = 0u;
    for (uint32_t c = 0; c < cRow; ++c) {
      const uint32_t mapped = c ^ ((r >> shift) & mask);
      if (mapped >= cRow) {
        return false;
      }
      seen |= (1u << mapped);
    }
    if (seen != ((1u << cRow) - 1u)) {
      return false;
    }
  }
  return true;
}

}

SemanticFingerprint computeSemanticFingerprint(ModuleOp module) {
  SemanticFingerprint fp;
  fp.shapesValid = succeeded(verifyDependentShapes(module));
  fp.deadlockFree = succeeded(validateDeadlockFreedom(module));
  fp.tiersValid = succeeded(checkDeterminismTiers(module));

  module.walk([&](KernelOp kernel) {
    ++fp.kernelCount;
    if (kernel.getTier() == DeterminismTier::StrictBitExact) {
      ++fp.strictKernelCount;
    }
  });

  module.walk([&](GemmOp gemm) {
    fp.totalGemmMacs += static_cast<uint64_t>(gemm.getM()) *
                        static_cast<uint64_t>(gemm.getN()) *
                        static_cast<uint64_t>(gemm.getK());
    if (SwizzleConfigAttr sw = gemm.getSwizzleAttr()) {
      if (!checkSwizzleConfig(sw)) {
        fp.swizzleBijective = false;
      }
    }
  });

  module.walk([&](RnsFmaTileOp rnsOp) {
    auto l = rnsOp.getLhs().getType();
    auto r = rnsOp.getRhs().getType();
    fp.totalGemmMacs += static_cast<uint64_t>(l.getRows()) *
                        static_cast<uint64_t>(r.getCols()) *
                        static_cast<uint64_t>(l.getCols());
    const uint32_t tk = static_cast<uint32_t>(rnsOp.getTileK());
    if (tk > fp.maxRnsTileK) {
      fp.maxRnsTileK = tk;
    }
  });

  module.walk([&](OzakiFmaTileOp ozOp) {
    auto l = ozOp.getLhs().getType();
    auto r = ozOp.getRhs().getType();
    fp.totalGemmMacs += static_cast<uint64_t>(l.getRows()) *
                        static_cast<uint64_t>(r.getCols()) *
                        static_cast<uint64_t>(l.getCols());
    const uint32_t tk = static_cast<uint32_t>(ozOp.getTileK());
    if (tk > fp.maxOzakiTileK) {
      fp.maxOzakiTileK = tk;
    }
  });

  module.walk([&](SplitKReduceOp splitK) {
    const uint32_t chunk = static_cast<uint32_t>(splitK.getKPerPass());
    if (chunk > fp.splitKMaxChunk) {
      fp.splitKMaxChunk = chunk;
    }
  });

  return fp;
}

EquivalenceReport checkTranslationEquivalence(ModuleOp beforeModule, ModuleOp afterModule) {
  EquivalenceReport report;
  report.before = computeSemanticFingerprint(beforeModule);
  report.after = computeSemanticFingerprint(afterModule);

  const bool macPreserved = report.before.totalGemmMacs == report.after.totalGemmMacs;
  const bool kernelPreserved = report.before.kernelCount == report.after.kernelCount;
  const bool tierNonWeakened = report.after.strictKernelCount >= report.before.strictKernelCount;
  const bool boundsRespected =
      report.after.splitKMaxChunk <= static_cast<uint32_t>(kRnsSplitKCeiling) &&
      report.after.maxRnsTileK <= kRnsFmaTileK &&
      report.after.maxOzakiTileK <= kOzakiFmaTileK;
  const bool structuralOk = report.after.shapesValid && report.after.deadlockFree &&
                            report.after.tiersValid && report.after.swizzleBijective;

  report.equivalent =
      macPreserved && kernelPreserved && tierNonWeakened && boundsRespected && structuralOk;

  uint64_t h = 14695981039346656037ULL;
  h = fnv1aMix(h, report.before.totalGemmMacs);
  h = fnv1aMix(h, report.after.totalGemmMacs);
  h = fnv1aMix(h, report.after.kernelCount);
  h = fnv1aMix(h, report.after.strictKernelCount);
  h = fnv1aMix(h, report.after.splitKMaxChunk);
  h = fnv1aMix(h, report.after.maxRnsTileK);
  h = fnv1aMix(h, report.after.maxOzakiTileK);
  h = fnv1aMix(h, report.equivalent ? 1ULL : 0ULL);
  report.certificateHash = h;
  return report;
}

void emitLean4CertificateJson(const EquivalenceReport &report, llvm::raw_ostream &os) {
  os << "{\n"
     << "  \"equivalent\": " << (report.equivalent ? "true" : "false") << ",\n"
     << "  \"before_total_macs\": " << report.before.totalGemmMacs << ",\n"
     << "  \"after_total_macs\": " << report.after.totalGemmMacs << ",\n"
     << "  \"kernel_count\": " << report.after.kernelCount << ",\n"
     << "  \"strict_kernel_count\": " << report.after.strictKernelCount << ",\n"
     << "  \"split_k_max_chunk\": " << report.after.splitKMaxChunk << ",\n"
     << "  \"max_rns_tile_k\": " << report.after.maxRnsTileK << ",\n"
     << "  \"max_ozaki_tile_k\": " << report.after.maxOzakiTileK << ",\n"
     << "  \"swizzle_bijective\": " << (report.after.swizzleBijective ? "true" : "false") << ",\n"
     << "  \"deadlock_free\": " << (report.after.deadlockFree ? "true" : "false") << ",\n"
     << "  \"shapes_valid\": " << (report.after.shapesValid ? "true" : "false") << ",\n"
     << "  \"tiers_valid\": " << (report.after.tiersValid ? "true" : "false") << ",\n"
     << "  \"certificate_fnv1a64\": " << report.certificateHash << "\n"
     << "}\n";
}

}