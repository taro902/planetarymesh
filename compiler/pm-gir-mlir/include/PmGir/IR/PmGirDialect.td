#ifndef PMGIR_DIALECT_TD
#define PMGIR_DIALECT_TD

include "mlir/IR/DialectBase.td"

def PmGir_Dialect : Dialect {
  let name = "pmgir";
  let summary = "PlanetaryMesh Deterministic Heterogeneous GPU Intermediate Representation";
  let description = "Typed polyhedral and exact-arithmetic GPU compiler dialect targeting WebGPU WGSL and WASM Trace VM.";
  let cppNamespace = "::mlir::pmgir";
  let useDefaultAttributePrinterParser = 1;
  let useDefaultTypePrinterParser = 1;
}

#endif

