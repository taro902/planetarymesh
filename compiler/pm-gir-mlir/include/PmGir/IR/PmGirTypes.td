#ifndef PMGIR_TYPES_TD
#define PMGIR_TYPES_TD

include "PmGir/IR/PmGirDialect.td"
include "PmGir/IR/PmGirAttributes.td"
include "mlir/IR/AttrTypeBase.td"

class PmGir_Type<string name, string typeMnemonic> : TypeDef<PmGir_Dialect, name> {
  let mnemonic = typeMnemonic;
}

def PmGir_TensorType : PmGir_Type<"PmGirTensor", "tensor"> {
  let parameters = (ins
    ArrayRefParameter<"int64_t">:$shape,
    "mlir::Type":$elementType,
    "int64_t":$paddedStride64,
    "DeterminismTier":$tier
  );
  let assemblyFormat = "`<` `[` $shape `]` `,` $elementType `,` $paddedStride64 `,` $tier `>`";
  let genVerifyDecl = 1;
}

def PmGir_RnsTileType : PmGir_Type<"RnsTile", "rns_tile"> {
  let parameters = (ins
    "int64_t":$rows,
    "int64_t":$cols,
    "uint32_t":$primeCount
  );
  let assemblyFormat = "`<` $rows `x` $cols `,` $primeCount `>`";
}

def PmGir_OzakiSliceType : PmGir_Type<"OzakiSlice", "ozaki_slice"> {
  let parameters = (ins
    "int64_t":$rows,
    "int64_t":$cols,
    "uint32_t":$sliceCount
  );
  let assemblyFormat = "`<` $rows `x` $cols `,` $sliceCount `>`";
}

def PmGir_EllpackMatrixType : PmGir_Type<"EllpackMatrix", "ellpack"> {
  let parameters = (ins
    "int64_t":$rows,
    "int64_t":$cols,
    "uint32_t":$blockSize,
    "uint32_t":$maxBlocksPerRow
  );
  let assemblyFormat = "`<` $rows `x` $cols `,` $blockSize `,` $maxBlocksPerRow `>`";
}

def PmGir_RayQueueType : PmGir_Type<"RayQueue", "ray_queue"> {
  let parameters = (ins
    "uint32_t":$capacity
  );
  let assemblyFormat = "`<` $capacity `>`";
}

#endif

