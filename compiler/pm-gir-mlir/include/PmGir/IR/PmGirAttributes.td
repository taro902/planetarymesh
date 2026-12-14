#ifndef PMGIR_ATTRIBUTES_TD
#define PMGIR_ATTRIBUTES_TD

include "PmGir/IR/PmGirDialect.td"
include "mlir/IR/AttrTypeBase.td"
include "mlir/IR/EnumAttr.td"

def PmGir_DeterminismTier_StrictBitExact : I32EnumAttrCase<"StrictBitExact", 0, "strict_bit_exact">;
def PmGir_DeterminismTier_BoundedHigham : I32EnumAttrCase<"BoundedHigham", 1, "bounded_higham">;
def PmGir_DeterminismTier_VisualizationOnly : I32EnumAttrCase<"VisualizationOnly", 2, "visualization_only">;

def PmGir_DeterminismTierAttr : I32EnumAttr<
    "DeterminismTier",
    "Determinism verification tier",
    [
      PmGir_DeterminismTier_StrictBitExact,
      PmGir_DeterminismTier_BoundedHigham,
      PmGir_DeterminismTier_VisualizationOnly
    ]> {
  let cppNamespace = "::mlir::pmgir";
}

def PmGir_NumericBackend_RnsCrt8Prime : I32EnumAttrCase<"RnsCrt8Prime", 0, "rns_crt_8prime">;
def PmGir_NumericBackend_MinamiOzaki : I32EnumAttrCase<"MinamiOzaki", 1, "minami_ozaki">;
def PmGir_NumericBackend_Fp16Higham : I32EnumAttrCase<"Fp16Higham", 2, "fp16_higham">;
def PmGir_NumericBackend_Int4Group : I32EnumAttrCase<"Int4Group", 3, "int4_group">;
def PmGir_NumericBackend_Int8Group : I32EnumAttrCase<"Int8Group", 4, "int8_group">;
def PmGir_NumericBackend_Q824Remez : I32EnumAttrCase<"Q824Remez", 5, "q824_remez">;

def PmGir_NumericBackendAttr : I32EnumAttr<
    "NumericBackend",
    "Deterministic arithmetic lowering backend",
    [
      PmGir_NumericBackend_RnsCrt8Prime,
      PmGir_NumericBackend_MinamiOzaki,
      PmGir_NumericBackend_Fp16Higham,
      PmGir_NumericBackend_Int4Group,
      PmGir_NumericBackend_Int8Group,
      PmGir_NumericBackend_Q824Remez
    ]> {
  let cppNamespace = "::mlir::pmgir";
}

def PmGir_EpilogueKind_None : I32EnumAttrCase<"None", 0, "none">;
def PmGir_EpilogueKind_Relu : I32EnumAttrCase<"Relu", 1, "relu">;
def PmGir_EpilogueKind_GeluQ824 : I32EnumAttrCase<"GeluQ824", 2, "gelu_q824">;
def PmGir_EpilogueKind_SiluQ824 : I32EnumAttrCase<"SiluQ824", 3, "silu_q824">;
def PmGir_EpilogueKind_TanhQ824 : I32EnumAttrCase<"TanhQ824", 4, "tanh_q824">;
def PmGir_EpilogueKind_BiasAdd : I32EnumAttrCase<"BiasAdd", 5, "bias_add">;

def PmGir_EpilogueKindAttr : I32EnumAttr<
    "EpilogueKind",
    "Fused epilogue operation kind",
    [
      PmGir_EpilogueKind_None,
      PmGir_EpilogueKind_Relu,
      PmGir_EpilogueKind_GeluQ824,
      PmGir_EpilogueKind_SiluQ824,
      PmGir_EpilogueKind_TanhQ824,
      PmGir_EpilogueKind_BiasAdd
    ]> {
  let cppNamespace = "::mlir::pmgir";
}

class PmGir_Attr<string name, string attrMnemonic> : AttrDef<PmGir_Dialect, name> {
  let mnemonic = attrMnemonic;
}

def PmGir_SwizzleConfigAttr : PmGir_Attr<"SwizzleConfig", "swizzle"> {
  let parameters = (ins
    "uint32_t":$tileK,
    "uint32_t":$cRowV4,
    "uint32_t":$rowShift,
    "uint32_t":$xorMask
  );
  let assemblyFormat = "`<` struct(params) `>`";
  let genVerifyDecl = 1;
}

def PmGir_TileScheduleAttr : PmGir_Attr<"TileSchedule", "tile_schedule"> {
  let parameters = (ins
    "uint32_t":$wgTileM,
    "uint32_t":$wgTileN,
    "uint32_t":$wgTileK,
    "uint32_t":$threadTileM,
    "uint32_t":$threadTileN,
    "uint32_t":$workgroupSizeX,
    "uint32_t":$workgroupSizeY,
    "uint32_t":$smemBytes,
    "bool":$doubleBuffered
  );
  let assemblyFormat = "`<` struct(params) `>`";
  let genVerifyDecl = 1;
}

def PmGir_HardwareProfileAttr : PmGir_Attr<"HardwareProfile", "hw_profile"> {
  let parameters = (ins
    "uint32_t":$tierCode,
    "uint32_t":$maxRegsPerThread,
    "uint32_t":$maxSmemBytes,
    "uint32_t":$subgroupSize,
    "bool":$isTbdr
  );
  let assemblyFormat = "`<` struct(params) `>`";
}

#endif

