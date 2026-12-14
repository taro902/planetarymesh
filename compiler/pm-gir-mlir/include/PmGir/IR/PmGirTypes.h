#ifndef PMGIR_IR_PMGIRTYPES_H
#define PMGIR_IR_PMGIRTYPES_H

#include "mlir/IR/Attributes.h"
#include "mlir/IR/BuiltinAttributes.h"
#include "mlir/IR/Types.h"

#include "PmGir/IR/PmGirEnums.h.inc"

#define GET_ATTRDEF_CLASSES
#include "PmGir/IR/PmGirAttrDefs.h.inc"

#define GET_TYPEDEF_CLASSES
#include "PmGir/IR/PmGirTypeDefs.h.inc"

#endif