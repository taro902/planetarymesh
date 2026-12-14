#pragma once

#include <cstdint>
#include <optional>
#include <vector>

namespace planetarymesh::gir {

inline constexpr std::uint32_t kPmirMagic = 0x504D4952U;
inline constexpr std::uint16_t kPmirVersion = 1U;
inline constexpr std::uint32_t kRnsSplitKCeiling = 8192U;

enum class PrecisionMode : std::uint8_t {
  Rns4Vec4 = 0,
  Rns5Fast = 1,
  Rns8Full = 2,
  Ozaki4Int8 = 3,
  Q824Fixed = 4,
};

enum class PrologueOp : std::uint8_t {
  None = 0,
  DeQuantInt4 = 1,
  DeQuantInt8 = 2,
};

enum class EpilogueOp : std::uint8_t {
  BiasAdd = 1,
  SiluQ824 = 2,
  GeluQ824 = 3,
  ReQuantInt8 = 4,
  ClampSubnormalFtz = 5,
};

enum class RewriteRuleId : std::uint8_t {
  FuseDeQuantRns = 1,
  FuseMatMulBias = 2,
  FuseEpilogueSilu = 3,
  FuseEpilogueGelu = 4,
  FuseEpilogueReQuant = 5,
  ElideIdentityRoundtrip = 6,
  PromoteRns4FastPath = 7,
};

struct HardwareCostModel {
  std::uint32_t sharedMemBytes;
  std::uint32_t subgroupSize;
  std::uint32_t maxRegsNoSpill;
  bool isTbdr;
  std::uint32_t globalMemCostPerPass;
  std::uint32_t aluCostRns4;
  std::uint32_t aluCostRns8;
};

struct PolyhedralSchedulePlan {
  std::uint32_t tileM;
  std::uint32_t tileN;
  std::uint32_t tileK;
  std::uint32_t wgX;
  std::uint32_t wgY;
  std::uint32_t regM;
  std::uint32_t regN;
  std::uint32_t sharedMemUsedBytes;
  std::uint32_t regsPerThread;
  std::uint32_t swizzleShift;
  std::uint32_t swizzleMask;
  std::uint32_t kSplit;
  bool rns8TwoPassVec4;
  std::uint32_t objectiveScore;
};

struct PortableKernelSpec {
  std::uint16_t flags;
  PrecisionMode precision;
  PrologueOp prologue;
  std::uint32_t m;
  std::uint32_t n;
  std::uint32_t k;
  std::uint32_t kSplit;
  std::uint32_t graphFingerprint;
  std::vector<EpilogueOp> epilogue;
  std::vector<RewriteRuleId> certRules;
};

struct SynthesisOutcome {
  PortableKernelSpec optimizedSpec;
  PolyhedralSchedulePlan schedule;
  std::uint32_t initialCost;
  std::uint32_t extractedCost;
  std::vector<std::uint8_t> portableBytecode;
};

std::optional<PolyhedralSchedulePlan> synthesizePolyhedralPlan(
    const HardwareCostModel &hw,
    PrecisionMode precision,
    std::uint32_t kTotal);

std::optional<std::vector<std::uint8_t>> encodePortableBytecode(
    const PortableKernelSpec &spec);

std::optional<SynthesisOutcome> runEGraphPolyhedralSynthesis(
    const PortableKernelSpec &inputSpec,
    const HardwareCostModel &hw,
    bool int8DomainProven);

}