#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirOps.h"
#include "PmGir/IR/PmGirTypes.h"

#include "mlir/IR/Builders.h"
#include "mlir/IR/DialectImplementation.h"
#include "llvm/ADT/TypeSwitch.h"

using namespace mlir;
using namespace mlir::pmgir;

#include "PmGir/IR/PmGirDialect.cpp.inc"
#include "PmGir/IR/PmGirEnums.cpp.inc"

#define GET_ATTRDEF_CLASSES
#include "PmGir/IR/PmGirAttrDefs.cpp.inc"

#define GET_TYPEDEF_CLASSES
#include "PmGir/IR/PmGirTypeDefs.cpp.inc"

#define GET_OP_CLASSES
#include "PmGir/IR/PmGirOps.cpp.inc"

void PmGirDialect::initialize() {
  addAttributes<
#define GET_ATTRDEF_LIST
#include "PmGir/IR/PmGirAttrDefs.cpp.inc"
      >();
  addTypes<
#define GET_TYPEDEF_LIST
#include "PmGir/IR/PmGirTypeDefs.cpp.inc"
      >();
  addOperations<
#define GET_OP_LIST
#include "PmGir/IR/PmGirOps.cpp.inc"
      >();
}

LogicalResult SwizzleConfigAttr::verify(function_ref<InFlightDiagnostic()> emitError,
                                        uint32_t tileK, uint32_t cRowV4,
                                        uint32_t rowShift, uint32_t xorMask) {
  if (tileK != 16u && tileK != 32u && tileK != 64u) {
    return emitError() << "tileK must be in {16, 32, 64}, got " << tileK;
  }
  const uint32_t expectedCRow = tileK / 4u;
  if (cRowV4 != expectedCRow) {
    return emitError() << "cRowV4 must equal tileK / 4 (" << expectedCRow
                       << "), got " << cRowV4;
  }
  const uint32_t expectedShift = (tileK == 16u) ? 1u : 0u;
  const uint32_t expectedMask = ((expectedCRow < 8u) ? expectedCRow : 8u) - 1u;
  if (rowShift != expectedShift || xorMask != expectedMask) {
    return emitError() << "invalid XOR swizzle parameters for tileK=" << tileK;
  }
  return success();
}

LogicalResult TileScheduleAttr::verify(function_ref<InFlightDiagnostic()> emitError,
                                       uint32_t wgTileM, uint32_t wgTileN, uint32_t wgTileK,
                                       uint32_t threadTileM, uint32_t threadTileN,
                                       uint32_t workgroupSizeX, uint32_t workgroupSizeY,
                                       uint32_t smemBytes, bool doubleBuffered) {
  if (wgTileM == 0u || wgTileN == 0u || wgTileK == 0u) {
    return emitError() << "workgroup tile dimensions must be positive";
  }
  if (threadTileM == 0u || threadTileN == 0u) {
    return emitError() << "thread tile dimensions must be positive";
  }
  if (workgroupSizeX == 0u || workgroupSizeY == 0u ||
      static_cast<uint64_t>(workgroupSizeX) * static_cast<uint64_t>(workgroupSizeY) >
          kPortableMaxWorkgroupInvocations) {
    return emitError() << "workgroup invocations exceed portable ceiling of "
                       << kPortableMaxWorkgroupInvocations;
  }
  if (smemBytes > kPortableWorkgroupSmemLimitBytes) {
    return emitError() << "shared memory usage " << smemBytes
                       << " exceeds portable 16384-byte ceiling";
  }
  const uint32_t bufFactor = doubleBuffered ? 2u : 1u;
  const uint64_t requiredBytes =
      static_cast<uint64_t>(bufFactor) *
      (static_cast<uint64_t>(wgTileM) * wgTileK + static_cast<uint64_t>(wgTileK) * wgTileN) * 4u;
  if (requiredBytes > smemBytes) {
    return emitError() << "declared smemBytes " << smemBytes
                       << " is smaller than required tile storage " << requiredBytes;
  }
  return success();
}

LogicalResult PmGirTensorType::verify(function_ref<InFlightDiagnostic()> emitError,
                                      ArrayRef<int64_t> shape, Type elementType,
                                      int64_t paddedStride64, DeterminismTier tier) {
  (void)tier;
  if (!elementType) {
    return emitError() << "tensor element type must be non-null";
  }
  if (shape.empty()) {
    return emitError() << "tensor rank must be at least 1";
  }
  for (int64_t d : shape) {
    if (d <= 0) {
      return emitError() << "tensor dimensions must be strictly positive";
    }
  }
  if (paddedStride64 <= 0 || (paddedStride64 % kVirtualPadAlignment) != 0) {
    return emitError() << "paddedStride64 must be a positive multiple of 64";
  }
  if (paddedStride64 < shape.back()) {
    return emitError() << "paddedStride64 must be >= innermost logical dimension";
  }
  return success();
}

LogicalResult GemmOp::verify() {
  if (getM() <= 0 || getN() <= 0 || getK() <= 0) {
    return emitOpError("M, N, K dimensions must be strictly positive");
  }
  if (getSplitKPasses() <= 0) {
    return emitOpError("split_k_passes must be strictly positive");
  }
  if (getBackend() == NumericBackend::RnsCrt8Prime) {
    const int64_t kPerPass = (getK() + getSplitKPasses() - 1) / getSplitKPasses();
    if (kPerPass > kRnsSplitKCeiling && getSplitKPasses() > 1) {
      return emitOpError("RNS-CRT per-pass K exceeds 8192 hard ceiling");
    }
  }
  return success();
}

LogicalResult RnsFmaTileOp::verify() {
  if (getTileK() <= 0 || static_cast<uint32_t>(getTileK()) > kRnsFmaTileK) {
    return emitOpError("RNS FMA tile_k must satisfy 1 <= tile_k <= 1024");
  }
  if (getCenteredBound() <= 0 || static_cast<uint32_t>(getCenteredBound()) > kRnsCenteredMaxAbs) {
    return emitOpError("RNS centered residue bound must satisfy 1 <= bound <= 125");
  }
  const uint64_t maxSum = static_cast<uint64_t>(getTileK()) *
                          static_cast<uint64_t>(getCenteredBound()) *
                          static_cast<uint64_t>(getCenteredBound());
  if (maxSum >= (1ULL << 24)) {
    return emitOpError("RNS FMA tile sum exceeds exact 24-bit FP32 significand bound");
  }
  return success();
}

LogicalResult SplitKReduceOp::verify() {
  if (getKPerPass() <= 0 || getKPerPass() > kRnsSplitKCeiling) {
    return emitOpError("split-K per-pass reduction exceeds hard ceiling 8192");
  }
  if (getTotalK() <= 0) {
    return emitOpError("total_k must be strictly positive");
  }
  const int64_t minPasses = (getTotalK() + getKPerPass() - 1) / getKPerPass();
  if (static_cast<int64_t>(getPartials().size()) < minPasses) {
    return emitOpError("insufficient split-K partial operands for total_k");
  }
  return success();
}

LogicalResult OzakiSliceOp::verify() {
  if (getSliceCount() <= 0 || getSliceCount() > 8) {
    return emitOpError("Minami-Ozaki slice_count must be in [1, 8]");
  }
  if (static_cast<uint32_t>(getDeltaExpOffset()) != kOzakiDeltaShift) {
    return emitOpError("Minami-Ozaki delta exponent offset must equal 6");
  }
  return success();
}

LogicalResult OzakiFmaTileOp::verify() {
  if (getTileK() <= 0 || static_cast<uint32_t>(getTileK()) > kOzakiFmaTileK) {
    return emitOpError("Minami-Ozaki FMA tile_k must satisfy 1 <= tile_k <= 256");
  }
  if (getMaxAbsDigit() <= 0 || static_cast<uint32_t>(getMaxAbsDigit()) > kOzakiMaxDigit) {
    return emitOpError("Minami-Ozaki max_abs_digit must satisfy 1 <= digit <= 127");
  }
  const uint64_t maxSum = static_cast<uint64_t>(getTileK()) *
                          static_cast<uint64_t>(getMaxAbsDigit()) *
                          static_cast<uint64_t>(getMaxAbsDigit());
  if (maxSum >= (1ULL << 22)) {
    return emitOpError("Minami-Ozaki tile sum exceeds 2^22 safety bound");
  }
  return success();
}

LogicalResult SharedLoadSwizzleOp::verify() {
  auto cfg = getSwizzle();
  if (!cfg) {
    return emitOpError("swizzle attribute is required");
  }
  return success();
}

LogicalResult SharedStoreSwizzleOp::verify() {
  auto cfg = getSwizzle();
  if (!cfg) {
    return emitOpError("swizzle attribute is required");
  }
  return success();
}

LogicalResult PadTo64Op::verify() {
  if (getLogicalInnerDim() <= 0 || getPaddedInnerDim() <= 0) {
    return emitOpError("pad_to_64 dimensions must be positive");
  }
  if ((getPaddedInnerDim() % kVirtualPadAlignment) != 0) {
    return emitOpError("padded_inner_dim must be a multiple of 64");
  }
  if (getPaddedInnerDim() < getLogicalInnerDim()) {
    return emitOpError("padded_inner_dim must be >= logical_inner_dim");
  }
  return success();
}