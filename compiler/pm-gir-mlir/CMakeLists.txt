cmake_minimum_required(VERSION 3.24)
project(pm-gir-mlir LANGUAGES CXX C)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

find_package(MLIR REQUIRED CONFIG)

list(APPEND CMAKE_MODULE_PATH "${MLIR_CMAKE_DIR}")
list(APPEND CMAKE_MODULE_PATH "${LLVM_CMAKE_DIR}")

include(TableGen)
include(AddLLVM)
include(AddMLIR)
include(HandleLLVMOptions)

include_directories(${LLVM_INCLUDE_DIRS})
include_directories(${MLIR_INCLUDE_DIRS})
include_directories(${CMAKE_CURRENT_SOURCE_DIR}/include)
include_directories(${CMAKE_CURRENT_BINARY_DIR}/include)

set(LLVM_TARGET_DEFINITIONS include/PmGir/IR/PmGirDialect.td)
mlir_tablegen(include/PmGir/IR/PmGirDialect.h.inc -gen-dialect-decls -dialect=pmgir)
mlir_tablegen(include/PmGir/IR/PmGirDialect.cpp.inc -gen-dialect-defs -dialect=pmgir)
add_public_tablegen_target(PmGirDialectIncGen)

set(LLVM_TARGET_DEFINITIONS include/PmGir/IR/PmGirAttributes.td)
mlir_tablegen(include/PmGir/IR/PmGirEnums.h.inc -gen-enum-decls)
mlir_tablegen(include/PmGir/IR/PmGirEnums.cpp.inc -gen-enum-defs)
mlir_tablegen(include/PmGir/IR/PmGirAttrDefs.h.inc -gen-attrdef-decls -attrdefs-dialect=pmgir)
mlir_tablegen(include/PmGir/IR/PmGirAttrDefs.cpp.inc -gen-attrdef-defs -attrdefs-dialect=pmgir)
add_public_tablegen_target(PmGirAttrIncGen)

set(LLVM_TARGET_DEFINITIONS include/PmGir/IR/PmGirTypes.td)
mlir_tablegen(include/PmGir/IR/PmGirTypeDefs.h.inc -gen-typedef-decls -typedefs-dialect=pmgir)
mlir_tablegen(include/PmGir/IR/PmGirTypeDefs.cpp.inc -gen-typedef-defs -typedefs-dialect=pmgir)
add_public_tablegen_target(PmGirTypeIncGen)

set(LLVM_TARGET_DEFINITIONS include/PmGir/IR/PmGirOps.td)
mlir_tablegen(include/PmGir/IR/PmGirOps.h.inc -gen-op-decls)
mlir_tablegen(include/PmGir/IR/PmGirOps.cpp.inc -gen-op-defs)
add_public_tablegen_target(PmGirOpsIncGen)

set(LLVM_TARGET_DEFINITIONS include/PmGir/Transforms/Passes.td)
mlir_tablegen(include/PmGir/Transforms/Passes.h.inc -gen-pass-decls -name PmGir)
add_public_tablegen_target(PmGirPassesIncGen)

set(LLVM_TARGET_DEFINITIONS include/PmGir/Transforms/FuseMegakernelPass.td)
mlir_tablegen(include/PmGir/Transforms/FuseMegakernelPass.h.inc -gen-pass-decls -name FuseMegakernel)
add_public_tablegen_target(PmGirFuseMegakernelPassIncGen)

set(LLVM_TARGET_DEFINITIONS include/PmGir/Transforms/AffineDependenceValidator.td)
mlir_tablegen(include/PmGir/Transforms/AffineDependenceValidator.h.inc -gen-pass-decls -name AffineDependenceValidator)
add_public_tablegen_target(PmGirAffineDependenceValidatorPassIncGen)

add_mlir_dialect_library(PmGirIR
  lib/IR/PmGirDialect.cpp
  lib/IR/DeadlockStaticValidator.cpp
  lib/IR/DependentShapeVerifier.cpp
  lib/IR/DeterminismTierChecker.cpp

  DEPENDS
  PmGirDialectIncGen
  PmGirAttrIncGen
  PmGirTypeIncGen
  PmGirOpsIncGen

  LINK_LIBS PUBLIC
  MLIRIR
  MLIRSupport
  MLIRSideEffectInterfaces
)

add_mlir_library(PmGirTransforms
  lib/Transforms/PolyhedralThreeLevelTilingPass.cpp
  lib/Transforms/XorSwizzleBankConflictPass.cpp
  lib/Transforms/RnsCrtEightPrimeLoweringPass.cpp
  lib/Transforms/SplitKMultiPassLowerer.cpp
  lib/Transforms/MinamiOzakiIterativeLoweringPass.cpp
  lib/Transforms/EpilogueFusionPass.cpp
  lib/Transforms/FuseMegakernelPass.cpp
  lib/Transforms/BlockedEllpackSparsePass.cpp
  lib/Transforms/WavefrontBvhCompactionPass.cpp
  lib/Transforms/VirtualPadTo64AlignmentPass.cpp
  lib/Transforms/RegisterPressureOccupancyPass.cpp
  lib/Transforms/AffineDependenceValidatorPass.cpp
  include/PmGir/Transforms/EGraphPolyhedralSynthesis.cpp

  DEPENDS
  PmGirPassesIncGen
  PmGirFuseMegakernelPassIncGen
  PmGirAffineDependenceValidatorPassIncGen

  LINK_LIBS PUBLIC
  PmGirIR
  MLIRIR
  MLIRPass
  MLIRTransforms
  MLIRSupport
)

add_mlir_library(PmGirBackends
  lib/Backends/WgslEmitter.cpp
  lib/Backends/WasmTraceVmEmitter.cpp
  lib/Validation/TranslationEquivalenceChecker.cpp

  LINK_LIBS PUBLIC
  PmGirIR
  PmGirTransforms
  MLIRIR
  MLIRSupport
)

add_llvm_executable(pm-gir-opt
  tools/pm-gir-opt.cpp
)

llvm_update_compile_flags(pm-gir-opt)
target_link_libraries(pm-gir-opt PRIVATE
  PmGirIR
  PmGirTransforms
  PmGirBackends
  MLIROptLib
  MLIRParser
  MLIRPass
  MLIRIR
  MLIRSupport
)