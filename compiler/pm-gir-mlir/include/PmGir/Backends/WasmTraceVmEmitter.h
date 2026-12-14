#ifndef PMGIR_BACKENDS_WASMTRACEVMEMITTER_H
#define PMGIR_BACKENDS_WASMTRACEVMEMITTER_H

#include <cstdint>
#include <vector>

#include "PmGir/IR/PmGirOps.h"
#include "mlir/IR/BuiltinOps.h"
#include "mlir/Support/LogicalResult.h"
#include "llvm/Support/raw_ostream.h"

namespace mlir::pmgir {

enum class TraceOpcode : uint8_t {
  Nop = 0,
  LoadInput = 1,
  RnsEncode = 2,
  RnsFmaTile = 3,
  GarnerReconstruct = 4,
  SplitKReduce = 5,
  OzakiSlice = 6,
  OzakiFmaTile = 7,
  ThreeBinReduce = 8,
  Q824Activation = 9,
  BlockedEllpackSpmm = 10,
  WavefrontCompact = 11,
  SwizzleLoad = 12,
  SwizzleStore = 13,
  Barrier = 14,
  PadTo64 = 15,
  Halt = 255
};

struct TraceInstruction {
  uint8_t opcode;
  uint8_t flags;
  uint16_t dstReg;
  uint16_t srcRegA;
  uint16_t srcRegB;
  uint32_t imm0;
  uint32_t imm1;
};

static_assert(sizeof(TraceInstruction) == 16);

struct TraceProgram {
  uint32_t magic = 0x504D5456u;
  uint32_t version = 1u;
  uint32_t determinismTier = 0u;
  std::vector<TraceInstruction> instructions;
};

mlir::LogicalResult emitKernelToTraceProgram(KernelOp kernel, TraceProgram &outProgram);
mlir::LogicalResult emitModuleToTraceBytes(mlir::ModuleOp module, llvm::raw_ostream &os);
std::vector<uint8_t> serializeTraceProgram(const TraceProgram &program);

}

#endif