#include "PmGir/Backends/WasmTraceVmEmitter.h"
#include "PmGir/IR/PmGirDialect.h"

#include "llvm/ADT/DenseMap.h"

namespace mlir::pmgir {

namespace {

void appendU16Le(std::vector<uint8_t> &buf, uint16_t v) {
  buf.push_back(static_cast<uint8_t>(v & 0xFFu));
  buf.push_back(static_cast<uint8_t>((v >> 8) & 0xFFu));
}

void appendU32Le(std::vector<uint8_t> &buf, uint32_t v) {
  buf.push_back(static_cast<uint8_t>(v & 0xFFu));
  buf.push_back(static_cast<uint8_t>((v >> 8) & 0xFFu));
  buf.push_back(static_cast<uint8_t>((v >> 16) & 0xFFu));
  buf.push_back(static_cast<uint8_t>((v >> 24) & 0xFFu));
}

uint16_t assignReg(llvm::DenseMap<Value, uint16_t> &regMap, uint16_t &nextReg, Value val) {
  if (!val) {
    return 0u;
  }
  auto it = regMap.find(val);
  if (it != regMap.end()) {
    return it->second;
  }
  const uint16_t id = nextReg++;
  regMap[val] = id;
  return id;
}

}

LogicalResult emitKernelToTraceProgram(KernelOp kernel, TraceProgram &outProgram) {
  if (failed(validateDeadlockFreedom(kernel)) || failed(verifyDependentShapes(kernel)) ||
      failed(checkDeterminismTiers(kernel))) {
    return failure();
  }

  outProgram.instructions.clear();
  outProgram.determinismTier = static_cast<uint32_t>(kernel.getTier());

  llvm::DenseMap<Value, uint16_t> regMap;
  uint16_t nextReg = 1u;

  for (BlockArgument arg : kernel.getBody().front().getArguments()) {
    const uint16_t dst = assignReg(regMap, nextReg, arg);
    outProgram.instructions.push_back(TraceInstruction{
        static_cast<uint8_t>(TraceOpcode::LoadInput),
        0u,
        dst,
        0u,
        0u,
        arg.getArgNumber(),
        0u,
    });
  }

  kernel.walk([&](Operation *op) {
    if (auto rnsEnc = dyn_cast<RnsEncodeOp>(op)) {
      const uint16_t src = assignReg(regMap, nextReg, rnsEnc.getInput());
      const uint16_t dst = assignReg(regMap, nextReg, rnsEnc.getResidues());
      outProgram.instructions.push_back(TraceInstruction{
          static_cast<uint8_t>(TraceOpcode::RnsEncode),
          0u,
          dst,
          src,
          0u,
          static_cast<uint32_t>(rnsEnc.getPrimeCount()),
          0u,
      });
    } else if (auto rnsFma = dyn_cast<RnsFmaTileOp>(op)) {
      const uint16_t lhs = assignReg(regMap, nextReg, rnsFma.getLhs());
      const uint16_t rhs = assignReg(regMap, nextReg, rnsFma.getRhs());
      const uint16_t dst = assignReg(regMap, nextReg, rnsFma.getAccum());
      outProgram.instructions.push_back(TraceInstruction{
          static_cast<uint8_t>(TraceOpcode::RnsFmaTile),
          0u,
          dst,
          lhs,
          rhs,
          static_cast<uint32_t>(rnsFma.getTileK()),
          static_cast<uint32_t>(rnsFma.getCenteredBound()),
      });
    } else if (auto garner = dyn_cast<GarnerReconstructOp>(op)) {
      const uint16_t src = assignReg(regMap, nextReg, garner.getResidues());
      const uint16_t dst = assignReg(regMap, nextReg, garner.getOutput());
      outProgram.instructions.push_back(TraceInstruction{
          static_cast<uint8_t>(TraceOpcode::GarnerReconstruct),
          static_cast<uint8_t>(garner.getProjectMersenne61() ? 1u : 0u),
          dst,
          src,
          0u,
          kRnsPrimeCount,
          0u,
      });
    } else if (auto splitK = dyn_cast<SplitKReduceOp>(op)) {
      const uint16_t s0 = splitK.getPartials().empty()
                              ? 0u
                              : assignReg(regMap, nextReg, splitK.getPartials()[0]);
      const uint16_t dst = assignReg(regMap, nextReg, splitK.getReduced());
      outProgram.instructions.push_back(TraceInstruction{
          static_cast<uint8_t>(TraceOpcode::SplitKReduce),
          0u,
          dst,
          s0,
          static_cast<uint16_t>(splitK.getPartials().size()),
          static_cast<uint32_t>(splitK.getKPerPass()),
          static_cast<uint32_t>(splitK.getTotalK()),
      });
    } else if (auto ozSlice = dyn_cast<OzakiSliceOp>(op)) {
      const uint16_t src = assignReg(regMap, nextReg, ozSlice.getInput());
      const uint16_t dst = assignReg(regMap, nextReg, ozSlice.getSlices());
      outProgram.instructions.push_back(TraceInstruction{
          static_cast<uint8_t>(TraceOpcode::OzakiSlice),
          0u,
          dst,
          src,
          0u,
          static_cast<uint32_t>(ozSlice.getSliceCount()),
          static_cast<uint32_t>(ozSlice.getDeltaExpOffset()),
      });
    } else if (auto ozFma = dyn_cast<OzakiFmaTileOp>(op)) {
      const uint16_t lhs = assignReg(regMap, nextReg, ozFma.getLhs());
      const uint16_t rhs = assignReg(regMap, nextReg, ozFma.getRhs());
      const uint16_t dst = assignReg(regMap, nextReg, ozFma.getAccum());
      outProgram.instructions.push_back(TraceInstruction{
          static_cast<uint8_t>(TraceOpcode::OzakiFmaTile),
          0u,
          dst,
          lhs,
          rhs,
          static_cast<uint32_t>(ozFma.getTileK()),
          static_cast<uint32_t>(ozFma.getMaxAbsDigit()),
      });
    } else if (auto red = dyn_cast<ThreeBinReduceOp>(op)) {
      const uint16_t src = assignReg(regMap, nextReg, red.getInput());
      const uint16_t dst = assignReg(regMap, nextReg, red.getOutput());
      outProgram.instructions.push_back(TraceInstruction{
          static_cast<uint8_t>(TraceOpcode::ThreeBinReduce),
          0u,
          dst,
          src,
          0u,
          static_cast<uint32_t>(red.getPrecisionBits()),
          0u,
      });
    } else if (auto act = dyn_cast<Q824ActivationOp>(op)) {
      const uint16_t src = assignReg(regMap, nextReg, act.getInput());
      const uint16_t dst = assignReg(regMap, nextReg, act.getOutput());
      outProgram.instructions.push_back(TraceInstruction{
          static_cast<uint8_t>(TraceOpcode::Q824Activation),
          static_cast<uint8_t>(act.getKind()),
          dst,
          src,
          0u,
          static_cast<uint32_t>(act.getRemezDegree()),
          0u,
      });
    } else if (auto pad = dyn_cast<PadTo64Op>(op)) {
      const uint16_t src = assignReg(regMap, nextReg, pad.getInput());
      const uint16_t dst = assignReg(regMap, nextReg, pad.getPadded());
      outProgram.instructions.push_back(TraceInstruction{
          static_cast<uint8_t>(TraceOpcode::PadTo64),
          0u,
          dst,
          src,
          0u,
          static_cast<uint32_t>(pad.getLogicalInnerDim()),
          static_cast<uint32_t>(pad.getPaddedInnerDim()),
      });
    } else if (isa<BarrierOp>(op)) {
      outProgram.instructions.push_back(TraceInstruction{
          static_cast<uint8_t>(TraceOpcode::Barrier),
          0u,
          0u,
          0u,
          0u,
          0u,
          0u,
      });
    }
  });

  outProgram.instructions.push_back(TraceInstruction{
      static_cast<uint8_t>(TraceOpcode::Halt),
      0u,
      0u,
      0u,
      0u,
      0u,
      0u,
  });
  return success();
}

std::vector<uint8_t> serializeTraceProgram(const TraceProgram &program) {
  std::vector<uint8_t> bytes;
  bytes.reserve(16u + program.instructions.size() * 16u);
  appendU32Le(bytes, program.magic);
  appendU32Le(bytes, program.version);
  appendU32Le(bytes, program.determinismTier);
  appendU32Le(bytes, static_cast<uint32_t>(program.instructions.size()));
  for (const TraceInstruction &inst : program.instructions) {
    bytes.push_back(inst.opcode);
    bytes.push_back(inst.flags);
    appendU16Le(bytes, inst.dstReg);
    appendU16Le(bytes, inst.srcRegA);
    appendU16Le(bytes, inst.srcRegB);
    appendU32Le(bytes, inst.imm0);
    appendU32Le(bytes, inst.imm1);
  }
  return bytes;
}

LogicalResult emitModuleToTraceBytes(ModuleOp module, llvm::raw_ostream &os) {
  bool failedAny = false;
  module.walk([&](KernelOp kernel) {
    TraceProgram prog;
    if (failed(emitKernelToTraceProgram(kernel, prog))) {
      failedAny = true;
      return;
    }
    std::vector<uint8_t> raw = serializeTraceProgram(prog);
    os.write(reinterpret_cast<const char *>(raw.data()), raw.size());
  });
  return failedAny ? failure() : success();
}

}