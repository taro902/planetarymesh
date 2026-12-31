# WebGPU Compute, MLIR Compiler, Megakernel, and GPU Prover

Author: Anonymous Author (Independent Systems Contributor).

Verification Categories: All `47/47` WGSL shaders pass `naga 31.0.1` validation. Modules across `compiler/pm-gir-mlir` (`7` TableGen `.td` files), `crates/pm-mla-latent`, `crates/pm-eagle-disagg`, `crates/pm-webgpu-prover`, `crates/pm-wgsl-jit`, `crates/pm-zk-sumcheck`, `crates/pm-ternary-kv` (including `megakernel_specializer.rs`), `crates/pm-lattice-pcd`, and Telemetry Cockpit (`forensic_replay_engine.ts`, `sab_cl17_cl24_reader.ts`) pass `Structural Audit` and `Machine-Checked` compiler/numeric proofs (Lean 4 `33/33`, Verus `23/23` / `496` verified items, Kani `23/23` / `104` harnesses). Physical four-browser GPU silicon profiling (`sim-chaos-fmea/browser-matrix/` and `tests/playwright_webgpu_matrix.ts` exporting `CANONICAL_WEBGPU_MATRIX`) remains `Hardware-Pending`; headless Playwright matrix runs pass `5/5` (`--retries=0`).

## Complete 47 WGSL Shader Inventory

All `47` WGSL shaders validate under `naga 31.0.1`, strictly separate `@group(0)` uniform or read-only bindings from `@group(1)` storage bindings (where required), avoid reserved identifier `meta`, avoid experimental `chromium_experimental_` pragmas, and execute every `workgroupBarrier()` strictly in uniform control flow.

1. Calibration probes (`7` shaders in `compiler/uber-kernels/calibration/`): `epoch1_bandwidth_stride_probe.wgsl`, `epoch1_pointer_chase_cache_probe.wgsl`, `epoch2_register_fma_roofline_probe.wgsl`, `epoch2_subgroup_divergence_probe.wgsl`, `epoch3_shared_bank_conflict_probe.wgsl`, `epoch3_tbdr_scatter_tile_probe.wgsl`, and `epoch4_golden_64vec_determinism_test.wgsl`.
2. Compute kernels (`24` shaders in `compiler/uber-kernels/compute/`): `uber_01_rns_crt_gemm_k1024.wgsl` through `uber_15_indirect_megakernel.wgsl`, plus:
   - `uber_16_ternary_lut_gemv.wgsl`: 5-trit unpacking and multiplication-free 81-entry LUT-4 GEMV.
   - `uber_17_paged_kv_ring_attn.wgsl`: Q2/E8 PagedKV 128K Ring Attention.
   - `uber_18_mla_q2_latent_attn.wgsl`: MLA Q2 compressed latent attention (`512` latent + `64` RoPE dims).
   - `uber_19_sub1bit_e8p_gemv.wgsl`: 1.0-bit E8P lattice codebook matrix-vector kernel.
   - `uber_20_ntt_fp61_ext2.wgsl`: 32-bit two-limb `Fp61Ext2` radix-2 NTT.
   - `uber_21_sumcheck_deg4_fold.wgsl`: degree-4 multilinear SumCheck round folding.
   - `uber_22_blake3_merkle_tree.wgsl`: batched GPU BLAKE3 Merkle hashing.
   - `uber_23_persistent_fused_layer.wgsl`: 5-layer persistent fused inference megakernel.
   - `uber_24_coop_matrix_lut.wgsl`: cooperative-matrix `16 x 16 x 32` LUT-tiled kernel with XOR swizzle.
3. Verification and ZK-Sumcheck root kernels (`4` shaders):
   - `compiler/uber-kernels/verify/`: `bilinear_freivalds_project_va_vb.wgsl`, `dyadic_phi_mersenne61_lift.wgsl`, and `rademacher_higham_residual_check.wgsl`.
   - `compiler/uber-kernels/zk_sumcheck_fp61e2_fold.wgsl` (shader `47/47`): `u32`-limb `Fp61Ext2` separable zero-knowledge SumCheck round-folding kernel (`wg_ev0..wg_ev3` workgroup buffers, `@group(0)` read-only config/polynomials/mask evaluations, `@group(1)` `out_round_evals`), mirrored in `pm-webgpu-prover` and `pm-zk-sumcheck`.
4. Visualization passes (`5` shaders in `compiler/uber-kernels/viz/` plus `7` Telemetry Cockpit shaders in `packages/ui-cockpit/shaders/`):
   - `pass1_indirect_cull_lod_subgroup_histogram.wgsl` through `pass5_instanced_sdf_glyph_hud.wgsl` under `compiler/uber-kernels/viz/`.
   - `pass_01_cull_indirect.wgsl` through `pass_06_msdf_text_and_pick.wgsl` (locked 6-pass `<= 300` us frame budget enforced by N-2 non-stalling `timestamp-query` PI governor: `18 + 34 + 68 + 74 + 58 + 48 = 300` us).
   - `pass_07_hyperbolic_mesh_10k.wgsl` (shader `46/47`): `@workgroup_size(64, 1, 1)` Poincare-disk projection using Mobius addition (safe denominator `>= 1e-6`, clamped radius `<= 0.9999`), shared-memory `tile_pos` force relaxation with uniform `workgroupBarrier()`, capped at `16` tiles x `64` nodes and `64` edges per step.

## Deterministic Numerics, MLA Latent Compression, and EAGLE-3

1. 1.58-bit Ternary LUT and PagedKV (`crates/pm-ternary-kv`): `5` trits pack into `[0..242]` (`3^5 = 243 < 256`), giving `10.00x` exact compression on 70B FP16 weights (`130.39` GiB to `13.04` GiB, `27` tabs at `512` MiB). Q2/E8 PagedKV compresses 70B 128K KV caches `8.00x` (`40.00` GiB to `5.00` GiB) over `8,192` fixed `16`-token TLSF blocks.
2. MLA Q2 Latent KV, `QuantizationErrorEnvelope`, and E8P 1-Bit Codec (`crates/pm-mla-latent`):
   - Compresses `2,048` FP16 GQA values per token-layer (`4,096` bytes) into `512` latent + `64` RoPE values = `576` values packed at `2` bits per value (`144` bytes per token-layer, `256 / 9 = 28.44x` exact compression ratio with `72` WHT-8 groups).
   - `QuantizationErrorEnvelope` checks per-scalar Q2 dequantization error bounds (`check_q2_scalar`, `q2_step_s_from_mla_step`), K-dimension Q8.24 cumulative error bounds (`compute_kdim_q824_bound`), and `s72_shr1` pre-division normalization (`s72_normalize_pre_div`), backed by Lean 4 module `QuantizationAndRooflineBounds.lean`.
   - E8P codebook packs `8` weights per `8`-bit code (`256` entries, `32` weights per `u32`, `16x` vs FP16). At `512` MiB (`536,870,912` bytes) VRAM per tab, a `671B` MoE model (`37B` active) compresses to `83,875,000,000` bytes requiring `157` browser tabs (`Analytic Bound`).
   - 2D Ring-Torus overlap planner (`ring_torus_2d_overlap.rs`) verifies `T_comm < T_comp` at `1.0` TFLOPS (`1,099,511` us per block of `1,099,511,627,776` FLOPs) against `50` Mbps mobile 5G and `10` Mbps throttled links.
3. EAGLE-3 Speculative Tree and Disaggregated Router (`crates/pm-eagle-disagg`):
   - Improves over tree speculative decoding baseline (`M = 3, gamma = 5`, `TREE_SPECDEC_BASELINE_SPEEDUP_X100 = 454`, i.e., `4.54x`, vs single chain `2.46x`) to EAGLE-3 (`EAGLE3_BRANCHES_M = 4`, `EAGLE3_GAMMA = 6`, `EAGLE3_ALPHA_Q24 = 14,092,861`, `EAGLE3_COST_C_Q24 = 671,089`, target `5.63x` speedup) in exact Q24 integer arithmetic using overflow-checked `q24_div` (`eagle3_tree_verifier.rs`, rejecting divide-by-zero and `u64` truncation).
   - `DisaggregatedMeshRouter` isolates prefill, KV handoff, and decode worker pools to prevent long prefills from stalling interactive token latency and reroutes deterministically upon decode-node failure.

## Fused Megakernel Specializer, Roofline Selector, and MLIR 19 Pipeline

1. `crates/pm-ternary-kv/src/megakernel_specializer.rs`: fuses `FUSED_PIPELINE_STAGES = 5` layers into `FUSED_DISPATCH_COUNT = 1` persistent dispatch (`LAUNCH_REDUCTION_BPS = 8,000`, i.e., `80%` dispatch-launch reduction), enforcing `MEGAKERNEL_MAX_SHMEM_BYTES = 16,384`, `MEGAKERNEL_WG_SIZE = 128`, cooperative tile `16 x 16 x 32`, and `XOR_SWIZZLE_BANKS = 8` bank-conflict-free shared-memory indexing.
2. Integer Q16.16 `RooflineTileSelector` (`crates/pm-wgsl-jit/src/lib.rs`, proved in `verus_roofline_tile_selector.rs` and `QuantizationAndRooflineBounds.lean`): selects shared-memory tile candidates within `[2,048, 16,384]` bytes (`ROOFLINE_MIN_SMEM_BYTES = 2_048`, `ROOFLINE_MAX_SMEM_BYTES = 16_384`), rejects under-provisioned adapters, and splits oversized dispatches into micro-batches strictly bounded by `ROOFLINE_MAX_DISPATCH_US = 300` us.
3. MLIR `19.1.7` `pm-gir` dialect (`compiler/pm-gir-mlir/`): contains `7` TableGen `.td` definitions (`PmGirDialect.td`, `PmGirTypes.td`, `PmGirOps.td`, `PmGirAttributes.td`, `Passes.td`, `FuseMegakernelPass.td`, and `AffineDependenceValidator.td`, all enforcing double-newline EOF via `scripts/verify_workspace_dag.py`). `AffineDependenceValidatorPass.cpp` validates lexicographic dependence positivity, `[2048, 16384]` B shared-memory bounds, bank-conflict strides, and uniform barriers alongside hardened `PolyhedralThreeLevelTilingPass.cpp`, XOR swizzle, Minami-Ozaki iterative lowering, RNS-8 CRT lowering, blocked ELLPACK sparse pass, `FuseMegakernelPass`, `EGraphPolyhedralSynthesis`, `WgslEmitter`, `WasmTraceVmEmitter`, and `TranslationEquivalenceChecker`.

## WebGPU Prover, Separable ZK-Sumcheck, and 16-Ary LatticeFold+

1. `crates/pm-webgpu-prover` executes proof generation inside standard WebGPU compute shaders (`GPU_WORKGROUP_SIZE = 64`, `GPU_MAX_DISPATCH_X = 65,535`, `GPU_MAX_STAGING_BYTES = 134,217,728` = `128` MiB):
   - `fp61_u32_limbs.rs`: exact `31`-bit low (`0x7FFFFFFF`) + `30`-bit high (`0x3FFFFFFF`) limb decomposition of `P61`, avoiding unsupported 64-bit integer shaders while preserving exact `OMEGA_14` roots (`c0 = 0x1B2834699CEDE929`, `c1 = 0x06C6D1B6AC5D41A6`).
   - `gpu_ntt_sumcheck_plan.rs`, `gpu_merkle_batch.rs`, and `compiler/uber-kernels/zk_sumcheck_fp61e2_fold.wgsl`: dispatch planning and zero-bit equivalence with CPU `Fp61Ext2` NTT, degree-4 SumCheck round evaluation, and BLAKE3 Merkle commitments.
2. Separable ZK-Sumcheck blinding (`crates/pm-zk-sumcheck`, proved in `ZkSumcheckAndLatticeNorm.lean` and tested in `F47`): blinds multilinear SumCheck rounds with `SeparableMaskPoly` under domain separation tag `ZK_SUMCHECK_DST = "PM-ZKSC-FP61E2-v1.2"` (`PM-ZKSC-MASK-v1.2` mask schedule), achieving soundness error `< 2^-116.069` at `v = 20` (`MIN_SOUNDNESS_BITS_AT_V20 = 116`, `MAX_ZK_ROUND_DEGREE = 3`, `MAX_RHO_RESAMPLE_ATTEMPTS = 64`).
3. 16-ary LatticeFold+ PCD (`crates/pm-lattice-pcd`, proved in `ZkSumcheckAndLatticeNorm.lean` and `verus_zk_lattice_norm_bounds.rs`, tested in `F48`): folds `16` instances per recursive step over polynomial ring `q = 3,329`, `n = 256` with Ajtai module commitment matrix `4 x 8` and balanced base-`16` norm resets (`balanced_base16_decomp`, digits in `[-8, +7]`, `FOLD_RAW_NORM_SLACK_MAX = 2,048 < BALANCED_BASE16_HARD_CAP = 16,383`). At depth `4`, a 16-ary tree covers `65,536` leaves (`256x` gain over 4-ary); at depth `5`, it covers `1,048,576` leaves (`1,024x` gain over 4-ary). Ajtai centered infinity-norm violations (`> 1,664`) and slack overflows (`> 2,048`) are rejected deterministically.
