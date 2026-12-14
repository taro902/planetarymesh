#ifndef PMGIR_OPS_TD
#define PMGIR_OPS_TD

include "PmGir/IR/PmGirDialect.td"
include "PmGir/IR/PmGirAttributes.td"
include "PmGir/IR/PmGirTypes.td"
include "mlir/IR/SymbolInterfaces.td"
include "mlir/Interfaces/SideEffectInterfaces.td"

class PmGir_Op<string mnemonic, list<Trait> traits = []> :
    Op<PmGir_Dialect, mnemonic, traits>;

def PmGir_KernelOp : PmGir_Op<"kernel", [
    Symbol,
    IsolatedFromAbove,
    SingleBlockImplicitTerminator<"ReturnOp">
  ]> {
  let arguments = (ins
    SymbolNameAttr:$sym_name,
    PmGir_DeterminismTierAttr:$tier,
    OptionalAttr<PmGir_HardwareProfileAttr>:$hw_profile,
    OptionalAttr<I32Attr>:$estimated_regs_per_thread,
    OptionalAttr<F32Attr>:$estimated_occupancy
  );
  let regions = (region SizedRegion<1>:$body);
  let assemblyFormat = "$sym_name attr-dict-with-keyword $body";
}

def PmGir_GemmOp : PmGir_Op<"gemm", [Pure]> {
  let arguments = (ins
    AnyType:$lhs,
    AnyType:$rhs,
    Optional<AnyType>:$bias,
    I64Attr:$m,
    I64Attr:$n,
    I64Attr:$k,
    PmGir_DeterminismTierAttr:$tier,
    PmGir_NumericBackendAttr:$backend,
    DefaultValuedAttr<PmGir_EpilogueKindAttr, "EpilogueKind::None">:$epilogue,
    DefaultValuedAttr<I32Attr, "1">:$split_k_passes,
    OptionalAttr<PmGir_TileScheduleAttr>:$tile_schedule,
    OptionalAttr<PmGir_SwizzleConfigAttr>:$swizzle
  );
  let results = (outs AnyType:$result);
  let hasVerifier = 1;
}

def PmGir_RnsEncodeOp : PmGir_Op<"rns_encode", [Pure]> {
  let arguments = (ins
    AnyType:$input,
    DefaultValuedAttr<I32Attr, "8">:$prime_count
  );
  let results = (outs PmGir_RnsTileType:$residues);
}

def PmGir_RnsFmaTileOp : PmGir_Op<"rns_fma_tile", [Pure]> {
  let arguments = (ins
    PmGir_RnsTileType:$lhs,
    PmGir_RnsTileType:$rhs,
    I32Attr:$tile_k,
    DefaultValuedAttr<I32Attr, "125">:$centered_bound
  );
  let results = (outs PmGir_RnsTileType:$accum);
  let hasVerifier = 1;
}

def PmGir_GarnerReconstructOp : PmGir_Op<"garner_reconstruct", [Pure]> {
  let arguments = (ins
    PmGir_RnsTileType:$residues,
    DefaultValuedAttr<BoolAttr, "true">:$project_mersenne61
  );
  let results = (outs AnyType:$output);
}

def PmGir_SplitKReduceOp : PmGir_Op<"split_k_reduce", [Pure]> {
  let arguments = (ins
    Variadic<AnyType>:$partials,
    I64Attr:$k_per_pass,
    I64Attr:$total_k
  );
  let results = (outs AnyType:$reduced);
  let hasVerifier = 1;
}

def PmGir_OzakiSliceOp : PmGir_Op<"ozaki_slice", [Pure]> {
  let arguments = (ins
    AnyType:$input,
    I32Attr:$slice_count,
    DefaultValuedAttr<I32Attr, "6">:$delta_exp_offset
  );
  let results = (outs PmGir_OzakiSliceType:$slices);
  let hasVerifier = 1;
}

def PmGir_OzakiFmaTileOp : PmGir_Op<"ozaki_fma_tile", [Pure]> {
  let arguments = (ins
    PmGir_OzakiSliceType:$lhs,
    PmGir_OzakiSliceType:$rhs,
    I32Attr:$tile_k,
    DefaultValuedAttr<I32Attr, "127">:$max_abs_digit
  );
  let results = (outs AnyType:$accum);
  let hasVerifier = 1;
}

def PmGir_ThreeBinReduceOp : PmGir_Op<"three_bin_reduce", [Pure]> {
  let arguments = (ins
    AnyType:$input,
    DefaultValuedAttr<I32Attr, "72">:$precision_bits
  );
  let results = (outs AnyType:$output);
}

def PmGir_Q824ActivationOp : PmGir_Op<"q824_activation", [Pure]> {
  let arguments = (ins
    AnyType:$input,
    PmGir_EpilogueKindAttr:$kind,
    DefaultValuedAttr<I32Attr, "5">:$remez_degree
  );
  let results = (outs AnyType:$output);
}

def PmGir_BlockedEllpackSpmmOp : PmGir_Op<"blocked_ellpack_spmm", [Pure]> {
  let arguments = (ins
    PmGir_EllpackMatrixType:$sparse_lhs,
    AnyType:$dense_rhs,
    I32Attr:$block_size,
    I32Attr:$max_blocks_per_row
  );
  let results = (outs AnyType:$output);
}

def PmGir_WavefrontRayCompactOp : PmGir_Op<"wavefront_ray_compact"> {
  let arguments = (ins
    PmGir_RayQueueType:$active_rays,
    I32Attr:$subgroup_size,
    I32Attr:$philox_seed
  );
  let results = (outs PmGir_RayQueueType:$compacted_rays);
}

def PmGir_SharedLoadSwizzleOp : PmGir_Op<"shared_load_swizzle", [Pure]> {
  let arguments = (ins
    AnyType:$shared_mem,
    Index:$row,
    Index:$col_v4,
    PmGir_SwizzleConfigAttr:$swizzle
  );
  let results = (outs AnyType:$vec4_value);
  let hasVerifier = 1;
}

def PmGir_SharedStoreSwizzleOp : PmGir_Op<"shared_store_swizzle"> {
  let arguments = (ins
    AnyType:$vec4_value,
    AnyType:$shared_mem,
    Index:$row,
    Index:$col_v4,
    PmGir_SwizzleConfigAttr:$swizzle
  );
  let hasVerifier = 1;
}

def PmGir_BarrierOp : PmGir_Op<"barrier"> {
  let arguments = (ins
    DefaultValuedAttr<StrAttr, "\"workgroup\"">:$scope
  );
  let assemblyFormat = "attr-dict";
}

def PmGir_ThreadBranchOp : PmGir_Op<"thread_branch"> {
  let arguments = (ins
    I1:$predicate,
    DefaultValuedAttr<BoolAttr, "false">:$is_uniform
  );
  let regions = (region SizedRegion<1>:$thenRegion, AnyRegion:$elseRegion);
}

def PmGir_PadTo64Op : PmGir_Op<"pad_to_64", [Pure]> {
  let arguments = (ins
    AnyType:$input,
    I64Attr:$logical_inner_dim,
    I64Attr:$padded_inner_dim
  );
  let results = (outs AnyType:$padded);
  let hasVerifier = 1;
}

def PmGir_YieldOp : PmGir_Op<"yield", [Pure, Terminator]> {
  let arguments = (ins Variadic<AnyType>:$operands);
  let assemblyFormat = "attr-dict ($operands^ `:` type($operands))?";
}

def PmGir_ReturnOp : PmGir_Op<"return", [Pure, Terminator]> {
  let arguments = (ins Variadic<AnyType>:$operands);
  let builders = [OpBuilder<(ins), [{ build($_builder, $_state, ::mlir::ValueRange{}); }]>];
  let assemblyFormat = "attr-dict ($operands^ `:` type($operands))?";
}

#endif

