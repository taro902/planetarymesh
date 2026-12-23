# Deterministic Numerics, Ternary LUT, PagedKV, and Compiler Pipeline

## Deterministic Arithmetic and Differential Zero-Bit Oracle

PlanetaryMesh eliminates cross-GPU floating-point drift across browser engines by executing consensus-critical, cryptographic, and quantization paths in exact integer, Residue Number System (RNS-4/5/8), Q8.24 fixed-point, and prime-field arithmetic. Cross-implementation parity is checked by `scripts/verify_differential_oracle.py` (`Structural Audit`) over six domains: RNS-4/5/8 CRT reconstruction, 5-trit bijection and 81-entry LUT-4 GEMV, Q8.24 Sinkhorn and Multi-Draft Tree SpecDec (`454` = `4.54x`), `Fp61Ext2` NTT, NIST FIPS 203 ML-KEM-768 Barrett/Montgomery/CT-compress, and 3-round WHIR 4-to-1 rate-shrinking.

Author: Anonymous Author (Independent Systems Contributor).

## 1.58-Bit Ternary 5-Trit Codec and Multiplication-Free LUT-4 GEMV

Implemented in `crates/pm-ternary-kv` and formalized in `specs/lean4/PlanetaryMesh/Numerics/TernaryLutExactness.lean` and `crates/pm-ternary-kv/proofs/verus_paged_kv_tlsf_isolation.rs` (`Machine-Checked` under strict prover execution):

1. Exact 5-trit bijection: five ternary weights in `{-1, 0, +1}^5` pack losslessly into one canonical byte in `[0..242]` (`3^5 = 243 < 256`, exactly `1.60` bits per weight). Any non-canonical byte `>= 243` is rejected with `TernaryKvError::NonCanonicalTritByte`.
2. 70B model VRAM compression (`Analytic Bound`): FP16 weight storage of `70,000,000,000 * 2 = 140,000,000,000` bytes (`130.39` GiB) compresses by exactly `10.00x` to `14,000,000,000` bytes (`13.04` GiB), fitting across `27` consumer browser tabs at `512` MiB VRAM budget per tab.
3. Multiplication-free T-MAC LUT-4 GEMV (`tmac_lut4_gemv.rs` and `uber_16_ternary_lut_gemv.wgsl`): four quantized `i32` activations build an `81`-entry (`3^4`) lookup table using strictly additions and subtractions (zero multiplications, zero floating-point operations). Every table lookup matches the reference `i32` ternary dot product with zero-bit discrepancy.

## PagedKV 128K TLSF Arena, MLA Q2 Latent KV, and E8P 1-Bit Codec

1. Page granularity and zero-aliasing TLSF allocation: `paged_kv_tlsf.rs` partitions 128K contexts (`131,072` tokens) into `8,192` fixed `16`-token physical blocks backed by the deterministic TLSF arena. `verus_paged_kv_tlsf_isolation.rs` formalizes mutual exclusion and strict physical block bounds (`phys < total_blocks`, zero inter-sequence aliasing across allocations and frees).
2. Q2/E8 2-bit KV quantization: 8-element groups pack into `2` bits per element with shared exponent shift (`{-3, -1, +1, +3} << shift`), compressing 70B 128K KV caches (`80` layers, `2` K/V, `8` KV heads, `128` head dim, `131,072` tokens) from `40.00` GiB in FP16 to `5.00` GiB (`8.00x` exact reduction).
3. MLA Q2 latent KV and E8P 1-bit codec (`crates/pm-mla-latent`): compresses `2,048` FP16 GQA values (`4,096` B) to `512` latent + `64` RoPE values = `576` values at `2` bits (`144` B, `256 / 9 = 28.44x` reduction across `72` WHT-8 groups); E8P packs `8` weights per `8`-bit code (`256` entries, `16x` vs FP16), fitting a `671B` MoE model (`83,875,000,000` B) across `157` tabs at `512` MiB VRAM each.

## WebGPU Shaders, Subgroups Dual-Path, Megakernel, and MLIR 19 Pipeline

1. Naga-targeted shader suite (`46` WGSL shaders total): `7` calibration probes (`compiler/uber-kernels/calibration/`), `24` compute kernels (`compiler/uber-kernels/compute/uber_01_rns_crt_gemm_k1024.wgsl` through `uber_24_coop_matrix_lut.wgsl`), `3` verification kernels (`compiler/uber-kernels/verify/`), `5` core visualization shaders (`compiler/uber-kernels/viz/`), and `7` Telemetry Cockpit shaders (`packages/ui-cockpit/shaders/pass_01_cull_indirect.wgsl` through `pass_07_hyperbolic_mesh_10k.wgsl`). Every shader separates `@group(0)` uniform or read-only bindings from `@group(1)` `read_write` outputs, avoids reserved identifier `meta`, and executes all `workgroupBarrier()` calls strictly in uniform control flow.
2. Runtime WebGPU Subgroups dual-path specialization (`subgroup_specializer.rs`): when an adapter advertises `subgroups` (`subgroup_size in {32, 64}`), emitted shaders use `enable subgroups;` with `subgroupAdd` and `subgroupShuffleXor`, reducing per-reduction barriers from `7` to `1` (`85.71%` reduction) and shared-memory footprint from `254` to `8` elements (`96.85%` reduction). Adapters without hardware subgroups transparently fall back to the bank-conflict-free XOR-swizzle reduction path.
3. Fused megakernel and MLIR `19.1.7` backend (`compiler/pm-gir-mlir/`): `megakernel_specializer.rs` fuses `5` pipeline layers into `1` persistent dispatch (`80%` launch reduction, `16,384`-byte shared memory cap, `16 x 16 x 32` cooperative tile, `8`-bank XOR swizzle). All `6` TableGen `.td` definitions (`PmGirDialect.td`, `PmGirTypes.td`, `PmGirOps.td`, `PmGirAttributes.td`, `Passes.td`, `FuseMegakernelPass.td`) enforce double-newline EOF automatically via `scripts/verify_workspace_dag.py`.