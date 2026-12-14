#include "PmGir/Transforms/EGraphPolyhedralSynthesis.h"

#include <array>

namespace planetarymesh::gir {

namespace {

constexpr std::size_t kHeaderBytes = 32;
constexpr std::size_t kMaxEpilogueOps = 8;
constexpr std::size_t kMaxCertRules = 32;

void appendLe16(std::vector<std::uint8_t> &out, std::uint16_t v) {
  out.push_back(static_cast<std::uint8_t>(v & 0xFFU));
  out.push_back(static_cast<std::uint8_t>((v >> 8U) & 0xFFU));
}

void appendLe32(std::vector<std::uint8_t> &out, std::uint32_t v) {
  out.push_back(static_cast<std::uint8_t>(v & 0xFFU));
  out.push_back(static_cast<std::uint8_t>((v >> 8U) & 0xFFU));
  out.push_back(static_cast<std::uint8_t>((v >> 16U) & 0xFFU));
  out.push_back(static_cast<std::uint8_t>((v >> 24U) & 0xFFU));
}

bool validateSpec(const PortableKernelSpec &spec) {
  if (spec.m == 0U || spec.n == 0U || spec.k == 0U || spec.kSplit == 0U) {
    return false;
  }
  if (spec.kSplit > spec.k) {
    return false;
  }
  if ((spec.precision == PrecisionMode::Rns8Full || spec.precision == PrecisionMode::Rns5Fast) &&
      spec.kSplit > kRnsSplitKCeiling) {
    return false;
  }
  if (spec.epilogue.size() > kMaxEpilogueOps || spec.certRules.size() > kMaxCertRules) {
    return false;
  }
  return true;
}

bool hasEpilogueOp(const std::vector<EpilogueOp> &ops, EpilogueOp target) {
  for (EpilogueOp op : ops) {
    if (op == target) {
      return true;
    }
  }
  return false;
}

}

std::optional<PolyhedralSchedulePlan> synthesizePolyhedralPlan(
    const HardwareCostModel &hw,
    PrecisionMode precision,
    std::uint32_t kTotal) {
  if (hw.sharedMemBytes < 4096U || hw.subgroupSize == 0U || hw.maxRegsNoSpill < 16U ||
      kTotal == 0U) {
    return std::nullopt;
  }

  std::array<std::pair<std::uint32_t, bool>, 2> passModes{};
  std::size_t numModes = 1U;
  if (precision == PrecisionMode::Ozaki4Int8 || precision == PrecisionMode::Q824Fixed) {
    passModes[0] = {4U, false};
  } else if (precision == PrecisionMode::Rns4Vec4) {
    passModes[0] = {16U, false};
  } else {
    passModes[0] = {32U, false};
    passModes[1] = {16U, true};
    numModes = 2U;
  }

  constexpr std::array<std::uint32_t, 3> kTkChoices = {16U, 32U, 64U};
  constexpr std::array<std::uint32_t, 4> kWgXChoices = {4U, 8U, 16U, 32U};
  constexpr std::array<std::uint32_t, 5> kWgYChoices = {1U, 2U, 4U, 8U, 16U};
  constexpr std::array<std::uint32_t, 3> kRegChoices = {1U, 2U, 4U};

  for (std::size_t modeIdx = 0U; modeIdx < numModes; ++modeIdx) {
    const std::uint32_t elemBytes = passModes[modeIdx].first;
    const bool twoPass = passModes[modeIdx].second;
    const std::uint32_t lanesPerElem = (elemBytes / 4U) > 1U ? (elemBytes / 4U) : 1U;
    std::optional<PolyhedralSchedulePlan> best = std::nullopt;

    for (std::uint32_t tk : kTkChoices) {
      const std::uint32_t swzShift = (tk == 16U) ? 1U : 0U;
      const std::uint32_t swzMask = (tk == 16U) ? 3U : 7U;
      for (std::uint32_t wgX : kWgXChoices) {
        for (std::uint32_t wgY : kWgYChoices) {
          const std::uint32_t threads = wgX * wgY;
          if (threads < hw.subgroupSize || threads > 256U || (threads % hw.subgroupSize) != 0U) {
            continue;
          }
          for (std::uint32_t regM : kRegChoices) {
            for (std::uint32_t regN : kRegChoices) {
              const std::uint32_t tm = wgY * regM;
              const std::uint32_t tn = wgX * regN;
              if (tm > 64U || tn > 64U) {
                continue;
              }
              const std::uint32_t sharedBytes = (tm * tk + tk * tn) * elemBytes;
              if (sharedBytes > hw.sharedMemBytes) {
                continue;
              }
              const std::uint32_t regs = (regM * regN + regM + regN) * lanesPerElem + 8U;
              if (regs > hw.maxRegsNoSpill) {
                continue;
              }
              const std::uint32_t aiScore = (2U * tm * tn * 1024U) / (tm + tn);
              std::uint32_t score = aiScore + tk * 64U;
              if (hw.isTbdr && sharedBytes > (hw.sharedMemBytes / 2U)) {
                score = (score * 7U) / 8U;
              }
              if (!best.has_value() || score > best->objectiveScore) {
                const std::uint32_t kSplit =
                    kTotal < kRnsSplitKCeiling ? kTotal : kRnsSplitKCeiling;
                best = PolyhedralSchedulePlan{
                    tm,
                    tn,
                    tk,
                    wgX,
                    wgY,
                    regM,
                    regN,
                    sharedBytes,
                    regs,
                    swzShift,
                    swzMask,
                    kSplit,
                    twoPass,
                    score,
                };
              }
            }
          }
        }
      }
    }
    if (best.has_value()) {
      return best;
    }
  }
  return std::nullopt;
}

std::optional<std::vector<std::uint8_t>> encodePortableBytecode(const PortableKernelSpec &spec) {
  if (!validateSpec(spec)) {
    return std::nullopt;
  }
  std::vector<std::uint8_t> out;
  out.reserve(kHeaderBytes + spec.epilogue.size() + spec.certRules.size());
  appendLe32(out, kPmirMagic);
  appendLe16(out, kPmirVersion);
  appendLe16(out, spec.flags);
  out.push_back(static_cast<std::uint8_t>(spec.precision));
  out.push_back(static_cast<std::uint8_t>(spec.prologue));
  out.push_back(static_cast<std::uint8_t>(spec.epilogue.size()));
  out.push_back(static_cast<std::uint8_t>(spec.certRules.size()));
  appendLe32(out, spec.m);
  appendLe32(out, spec.n);
  appendLe32(out, spec.k);
  appendLe32(out, spec.kSplit);
  appendLe32(out, spec.graphFingerprint);
  for (EpilogueOp op : spec.epilogue) {
    out.push_back(static_cast<std::uint8_t>(op));
  }
  for (RewriteRuleId rule : spec.certRules) {
    out.push_back(static_cast<std::uint8_t>(rule));
  }
  return out;
}

std::optional<SynthesisOutcome> runEGraphPolyhedralSynthesis(
    const PortableKernelSpec &inputSpec,
    const HardwareCostModel &hw,
    bool int8DomainProven) {
  if (!validateSpec(inputSpec)) {
    return std::nullopt;
  }
  PortableKernelSpec opt = inputSpec;
  opt.certRules.clear();

  const std::uint32_t aluBase = (inputSpec.precision == PrecisionMode::Rns4Vec4)
                                    ? hw.aluCostRns4
                                    : hw.aluCostRns8;
  std::uint32_t initialCost = hw.globalMemCostPerPass * 5U + aluBase;
  for (EpilogueOp op : inputSpec.epilogue) {
    switch (op) {
      case EpilogueOp::BiasAdd:
        initialCost += hw.globalMemCostPerPass + 6U;
        break;
      case EpilogueOp::SiluQ824:
        initialCost += hw.globalMemCostPerPass + 18U;
        break;
      case EpilogueOp::GeluQ824:
        initialCost += hw.globalMemCostPerPass + 22U;
        break;
      case EpilogueOp::ReQuantInt8:
        initialCost += hw.globalMemCostPerPass + 10U;
        break;
      case EpilogueOp::ClampSubnormalFtz:
        break;
    }
  }

  if (int8DomainProven &&
      (opt.precision == PrecisionMode::Rns8Full || opt.precision == PrecisionMode::Rns5Fast) &&
      opt.k <= 102800U) {
    opt.precision = PrecisionMode::Rns4Vec4;
    opt.certRules.push_back(RewriteRuleId::PromoteRns4FastPath);
  }
  if (opt.prologue != PrologueOp::None) {
    opt.certRules.push_back(RewriteRuleId::FuseDeQuantRns);
  }
  if (hasEpilogueOp(opt.epilogue, EpilogueOp::BiasAdd)) {
    opt.certRules.push_back(RewriteRuleId::FuseMatMulBias);
  }
  if (hasEpilogueOp(opt.epilogue, EpilogueOp::SiluQ824)) {
    opt.certRules.push_back(RewriteRuleId::FuseEpilogueSilu);
  }
  if (hasEpilogueOp(opt.epilogue, EpilogueOp::GeluQ824)) {
    opt.certRules.push_back(RewriteRuleId::FuseEpilogueGelu);
  }
  if (hasEpilogueOp(opt.epilogue, EpilogueOp::ReQuantInt8)) {
    opt.certRules.push_back(RewriteRuleId::FuseEpilogueReQuant);
  }

  std::uint32_t extractedCost =
      hw.globalMemCostPerPass * 2U +
      ((opt.precision == PrecisionMode::Rns4Vec4) ? hw.aluCostRns4 : hw.aluCostRns8);
  if (opt.prologue != PrologueOp::None) {
    extractedCost += 8U;
  }
  if (hasEpilogueOp(opt.epilogue, EpilogueOp::BiasAdd)) {
    extractedCost += 3U;
  }
  if (hasEpilogueOp(opt.epilogue, EpilogueOp::SiluQ824)) {
    extractedCost += 10U;
  }
  if (hasEpilogueOp(opt.epilogue, EpilogueOp::GeluQ824)) {
    extractedCost += 12U;
  }
  if (hasEpilogueOp(opt.epilogue, EpilogueOp::ReQuantInt8)) {
    extractedCost += 5U;
  }

  auto sched = synthesizePolyhedralPlan(hw, opt.precision, opt.k);
  if (!sched.has_value()) {
    return std::nullopt;
  }
  opt.kSplit = sched->kSplit;
  auto bytecode = encodePortableBytecode(opt);
  if (!bytecode.has_value()) {
    return std::nullopt;
  }
  return SynthesisOutcome{
      opt,
      *sched,
      initialCost,
      extractedCost,
      *bytecode,
  };
}

}