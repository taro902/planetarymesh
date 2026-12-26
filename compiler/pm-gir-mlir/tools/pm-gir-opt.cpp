#include "PmGir/Backends/WasmTraceVmEmitter.h"
#include "PmGir/Backends/WgslEmitter.h"
#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/Transforms/Passes.h"
#include "PmGir/Validation/TranslationEquivalenceChecker.h"

#include "mlir/IR/DialectRegistry.h"
#include "mlir/IR/MLIRContext.h"
#include "mlir/Parser/Parser.h"
#include "mlir/Pass/PassManager.h"
#include "mlir/Tools/mlir-opt/MlirOptMain.h"
#include "llvm/Support/CommandLine.h"
#include "llvm/Support/InitLLVM.h"
#include "llvm/Support/SourceMgr.h"
#include "llvm/Support/raw_ostream.h"

namespace {

llvm::cl::opt<bool> emitWgslFlag(
    "pmgir-emit-wgsl",
    llvm::cl::desc("Run PM-GIR verification and emit WebGPU WGSL output"),
    llvm::cl::init(false));

llvm::cl::opt<bool> emitTraceFlag(
    "pmgir-emit-wasm-trace",
    llvm::cl::desc("Emit binary WASM Trace VM micro-op bytecode"),
    llvm::cl::init(false));

llvm::cl::opt<bool> emitLeanCertFlag(
    "pmgir-emit-lean4-cert",
    llvm::cl::desc("Run standard PM-GIR optimization pipeline and emit Lean 4 equivalence JSON"),
    llvm::cl::init(false));

llvm::cl::opt<std::string> standaloneInputFilename(
    "pmgir-input",
    llvm::cl::desc("Input MLIR module path for standalone emission modes"),
    llvm::cl::init(""));

int runStandaloneBackendMode(mlir::DialectRegistry &registry) {
  mlir::MLIRContext ctx(registry);
  ctx.loadAllAvailableDialects();

  auto moduleRef = mlir::parseSourceFile<mlir::ModuleOp>(standaloneInputFilename, &ctx);
  if (!moduleRef) {
    llvm::errs() << "failed to parse PM-GIR module: " << standaloneInputFilename << "\n";
    return 1;
  }

  mlir::OwningOpRef<mlir::ModuleOp> beforeClone(moduleRef->clone());

  mlir::PassManager pm(&ctx);
  pm.addPass(mlir::pmgir::createVirtualPadTo64AlignmentPass());
  pm.addPass(mlir::pmgir::createEpilogueFusionPass());
  pm.addPass(mlir::pmgir::createPolyhedralThreeLevelTilingPass());
  pm.addPass(mlir::pmgir::createRegisterPressureOccupancyPass());
  pm.addPass(mlir::pmgir::createXorSwizzleBankConflictPass());
  pm.addPass(mlir::pmgir::createSplitKMultiPassLowererPass());
  pm.addPass(mlir::pmgir::createRnsCrtEightPrimeLoweringPass());
  pm.addPass(mlir::pmgir::createMinamiOzakiIterativeLoweringPass());
  pm.addPass(mlir::pmgir::createBlockedEllpackSparsePass());
  pm.addPass(mlir::pmgir::createWavefrontBvhCompactionPass());
  pm.addPass(mlir::pmgir::createAffineDependenceValidatorPass());

  if (mlir::failed(pm.run(*moduleRef))) {
    llvm::errs() << "PM-GIR pass pipeline failed\n";
    return 1;
  }

  if (emitLeanCertFlag) {
    auto report = mlir::pmgir::checkTranslationEquivalence(*beforeClone, *moduleRef);
    mlir::pmgir::emitLean4CertificateJson(report, llvm::outs());
    return report.equivalent ? 0 : 2;
  }

  if (emitWgslFlag) {
    if (mlir::failed(mlir::pmgir::emitModuleToWgsl(*moduleRef, llvm::outs()))) {
      return 1;
    }
    return 0;
  }

  if (emitTraceFlag) {
    if (mlir::failed(mlir::pmgir::emitModuleToTraceBytes(*moduleRef, llvm::outs()))) {
      return 1;
    }
    return 0;
  }

  return 0;
}

}

int main(int argc, char **argv) {
  llvm::InitLLVM y(argc, argv);

  mlir::DialectRegistry registry;
  registry.insert<mlir::pmgir::PmGirDialect>();
  mlir::pmgir::registerPmGirPasses();
  mlir::pmgir::registerAffineDependenceValidatorPasses();

  bool wantsStandalone = false;
  for (int i = 1; i < argc; ++i) {
    llvm::StringRef arg(argv[i]);
    if (arg == "--pmgir-emit-wgsl" || arg == "--pmgir-emit-wasm-trace" ||
        arg == "--pmgir-emit-lean4-cert") {
      wantsStandalone = true;
      break;
    }
  }

  if (wantsStandalone) {
    llvm::cl::ParseCommandLineOptions(argc, argv, "PlanetaryMesh PM-GIR MLIR Compiler\n");
    return runStandaloneBackendMode(registry);
  }

  return mlir::asMainReturnCode(
      mlir::MlirOptMain(argc, argv, "PlanetaryMesh PM-GIR MLIR Optimizer\n", registry));
}