#ifndef PMGIR_TRANSFORMS_AFFINE_DEPENDENCE_VALIDATOR_TD
#define PMGIR_TRANSFORMS_AFFINE_DEPENDENCE_VALIDATOR_TD

include "mlir/Pass/PassBase.td"

def AffineDependenceValidatorPass : Pass<"pmgir-affine-dependence-validator", "mlir::ModuleOp"> {
  let summary = "Verify affine dependence lexicographic positivity, shared memory envelope, and uniform barrier dominance";
  let constructor = "mlir::pmgir::createAffineDependenceValidatorPass()";
  let options = [
    Option<"minSmemBytes", "min-smem-bytes", "uint32_t", "2048",
           "Minimum portable workgroup shared memory footprint in bytes">,
    Option<"maxSmemBytes", "max-smem-bytes", "uint32_t", "16384",
           "Maximum portable workgroup shared memory budget in bytes">,
    Option<"alignBytes", "align-bytes", "uint32_t", "16",
           "Required shared memory alignment in bytes">
  ];
}

#endif

