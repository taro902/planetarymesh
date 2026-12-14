#ifndef PMGIR_IR_PMGIRDIALECT_H
#define PMGIR_IR_PMGIRDIALECT_H

#include "mlir/IR/Dialect.h"
#include "mlir/IR/Operation.h"
#include "mlir/Support/LogicalResult.h"

#include "PmGir/IR/PmGirDialect.h.inc"

namespace mlir::pmgir {

inline constexpr uint32_t kRnsPrimeCount = 8;
inline constexpr uint32_t kRnsPrimes[kRnsPrimeCount] = {
    251u, 241u, 239u, 233u, 229u, 227u, 223u, 211u};
inline constexpr uint32_t kRnsFmaTileK = 1024u;
inline constexpr uint32_t kRnsCenteredMaxAbs = 125u;
inline constexpr int64_t kRnsSplitKCeiling = 8192;
inline constexpr uint32_t kOzakiFmaTileK = 256u;
inline constexpr uint32_t kOzakiMaxDigit = 127u;
inline constexpr uint32_t kOzakiDeltaShift = 6u;
inline constexpr uint32_t kPortableWorkgroupSmemLimitBytes = 16384u;
inline constexpr uint32_t kPortableMaxWorkgroupInvocations = 256u;
inline constexpr int64_t kVirtualPadAlignment = 64;

mlir::LogicalResult validateDeadlockFreedom(mlir::Operation *root);
mlir::LogicalResult verifyDependentShapes(mlir::Operation *root);
mlir::LogicalResult checkDeterminismTiers(mlir::Operation *root);

}

#endif