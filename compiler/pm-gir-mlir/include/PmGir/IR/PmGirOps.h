#ifndef PMGIR_IR_PMGIROPS_H
#define PMGIR_IR_PMGIROPS_H

#include "PmGir/IR/PmGirDialect.h"
#include "PmGir/IR/PmGirTypes.h"
#include "mlir/IR/BuiltinTypes.h"
#include "mlir/Bytecode/BytecodeOpInterface.h"
#include "mlir/IR/OpDefinition.h"
#include "mlir/IR/SymbolTable.h"
#include "mlir/Interfaces/SideEffectInterfaces.h"

#define GET_OP_CLASSES
#include "PmGir/IR/PmGirOps.h.inc"

#endif