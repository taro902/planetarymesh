# Formal Verification Matrix for 140 Prover Artifacts and EasyCrypt

Author: Anonymous Author (Independent Systems Contributor).

Verification Categories: The repository houses `140/140` `Machine-Checked` core formal prover files across seven proof assistants and model checkers plus `1` structurally audited EasyCrypt game-hopping specification (`141` formal artifacts total). All `141` files pass `Structural Audit` hygiene checks (`scripts/verify_source_hygiene.py`, `scripts/verify_workspace_dag.py`). The `140` core files cover `16` Coq proofs (`0` `Admitted.`), `33` Lean 4 core-only theorems (`0` `sorry`), `16` ProVerif specs (`0` false queries), `16` TLA+ TLC2 models, `13` Quint `0.35.0` specs (`--invariant=invAll`), `23` Verus+Z3 files (`496` verified items, `0` errors), and `23` Kani+CBMC files (`104/104` harnesses across `17/17` crates, `0` `kani::assume`). EasyCrypt (`specs/easycrypt/DualLpnPcgAndDpfInd.ec`, SHA-256 `936e82731f8b4bc896cb34ecb2512bbf9a84890cbdd35c60cbce056e69932b98`) remains `Structural Audit` only pending an opam EasyCrypt solver host.

## Summary Inventory Across Eight Formal Systems

1. Seven core formal systems (`140/140` `Machine-Checked` files):
   - Coq `8.16.1`: `16/16` `.v` files under `specs/coq/` (`+DpfDcfAndDualLpnAlgebra.v`, `ExtractionToLlvmIr.v` last, `0` `Admitted.`).
   - Lean 4 `v4.20.0` (core-only, excluding `lakefile.lean`): `33/33` `.lean` files under `specs/lean4/PlanetaryMesh/` (`+ZkSumcheckAndLatticeNorm.lean`, `+QuantizationAndRooflineBounds.lean`, `0` `sorry`).
   - ProVerif `2.05`: `16/16` `.pv` files under `specs/proverif/` (`+pq_epoch_ratchet_pcs.pv`, `0` false queries).
   - TLA+ `1.8.0` (TLC2): `16/16` `.tla` files with `.cfg` configs under `specs/tla/` (`+RlnSlashingAndQueueLiveness.tla`).
   - Quint `0.35.0`: `13/13` `.qnt` files under `specs/quint/` (`--invariant=invAll`, `+rln_slashing_and_fec_bounds.qnt`).
   - Verus with Z3: `23/23` `verus_*.rs` files under `crates/*/proofs/` (`496` verified items, `0` errors, `+verus_zk_lattice_norm_bounds.rs`, `+verus_roofline_tile_selector.rs`).
   - Kani CBMC: `23/23` `kani_*.rs` files (`104/104` harnesses across `17/17` crates, `0` `kani::assume`).
   - Subtotal across the seven core provers: `16 + 33 + 16 + 16 + 13 + 23 + 23 = 140`.
2. Cryptographic game-hopping extension (`1` file, `Structural Audit` only):
   - EasyCrypt: `specs/easycrypt/DualLpnPcgAndDpfInd.ec` (SHA-256 `936e82731f8b4bc896cb34ecb2512bbf9a84890cbdd35c60cbce056e69932b98`, pure ASCII, zero comments, zero `admit`, zero `axiom`/`Axiom`), pending an opam EasyCrypt solver host.
3. Proof-hygiene locks enforced across all `141` formal specification files:
   - Zero comments in any `.v`, `.lean`, `.pv`, `.tla`, `.qnt`, `.ec`, or `verus_*.rs` / `kani_*.rs` file.
   - Zero `sorry`, `Admitted.`, `admit(`, `assume(`, `Axiom`, `native_decide`, or `kani::assume(` escapes.
   - Pure ASCII enforced on `.ec` and refinement/closure modules; `lakefile.lean` and `ExtractionToLlvmIr.v` preserve strict build ordering.

## Coq 16 Files

Directory: `specs/coq/` (`-Q specs/coq PlanetaryMeshCrypto`; `ExtractionToLlvmIr.v` always compiles last; `0` `Admitted.`).

1. `AjtaiModuleHomomorphism.v`: Ajtai lattice commitment homomorphism over `q = 3329, n = 256`.
2. `Curve25519ConstantTime.v`: constant-time Curve25519 arithmetic.
3. `DpfDcfAndDualLpnAlgebra.v` (`v1.2.0`): DPF/DCF XOR-share reconstruction and Dual-LPN linearity algebra.
4. `DualLpnPcgTriples.v`: Dual-LPN PCG collusion secrecy, Beaver multiplication, and SPDZ MAC homomorphism.
5. `ExtractionToLlvmIr.v`: Fiat-Crypto extraction driver (compiled last).
6. `FieldGF256Simd.v`: GF(256) polynomial `0x11D` SIMD arithmetic.
7. `FieldMersenne61.v`: `Fp61` base field arithmetic.
8. `FieldMersenne61Ext2.v`: `Fp61Ext2` quadratic extension field arithmetic.
9. `Fp61Limb32GpuNtt.v`: 31-bit and 30-bit limb arithmetic for GPU NTT.
10. `FrostRistretto255.v`: two-round FROST threshold signatures.
11. `FssDcfSplineCorrectness.v`: DCF interval reconstruction and spline correctness.
12. `MlDsa65NttBounds.v`: ML-DSA-65 (`q = 8,380,417`) NTT bounds.
13. `MlKem768NttCorrectness.v`: ML-KEM-768 (`q = 3,329`) Barrett and Montgomery correctness.
14. `ReplicatedSecretSharingMpc.v`: three-party RSS-MPC correctness and privacy.
15. `Ristretto255Ecvrf.v`: Ristretto255 ECVRF verification.
16. `ZeroSpecGapRefinement.v`: proves `p61` positivity, `2^61 = p61 + 1`, arithmetic `ct_select` equivalence, branchless `fp61_add_branchless` refinement to `(a + b) mod p61`, two-limb packing injectivity and roundtrip, carry-fold congruence, and transitive `Refines` composition.

## Lean 4 Core Only 33 Files

Directory: `specs/lean4/PlanetaryMesh/` (zero Mathlib, zero `sorry`, zero `lemma` or `set` keywords in closure/refinement modules, pure ASCII).

1. Compiler (`8` files): `MegakernelFusionEquivalence.lean`, `PmGirDependentShapes.lean`, `PmGirEGraphRewriteSoundness.lean`, `QuantizationAndRooflineBounds.lean` (`v1.2.0`: Q2 error envelope, `s72_shr1` pre-division checks, and `<= 300 us` Roofline bounds), `WgslUniformityTypeSoundness.lean`, `WgslWasmEquivalence.lean`, `WorkgroupDeadlockFreedom.lean`, `XorSwizzleBijection.lean`.
2. Numerics (`11` files): `DyadicRingHomomorphismPhi.lean`, `E8LatticeEf21Convergence.lean`, `FixedPointQ824Remez.lean`, `GarnerMixedRadixSignTest.lean`, `MinamiOzakiIterativeSplit.lean`, `Mla28xCompressionBounds.lean`, `OnlineFlashAttentionDeterminism.lean`, `RnsCrtEightPrimes.lean`, `SubnormalFtzCanonicalNan.lean`, `TernaryLutExactness.lean`, `ThreeBinSuperaccumulator.lean`.
3. Scheduler (`3` files): `Eagle3SpeedupBounds.lean`, `RingAttentionOverlapBounds.lean`, `SparseMoeCapacityConservation.lean`.
4. Verify (`11` files): `FriJohnsonProximityBound.lean`, `HypergeometricCanaryBounds.lean`, `LatticeFold16ArySoundness.lean`, `LogUpLookupSoundness.lean`, `MultilinearSumcheckSoundness.lean`, `RecursiveEpochIvcSoundness.lean`, `TwoSidedBilinearFreivalds.lean`, `WhirRateShrinkingSoundness.lean`, plus:
   - `ZkSumcheckAndLatticeNorm.lean` (`v1.2.0`): separable ZK-Sumcheck blinding soundness (`< 2^-116.069` at `v = 20`) and balanced base-16 norm-reset bounds (`[-8, +7]`, slack `<= 2,048 < 16,383`).
   - `ZeroSpecGapRefinement.lean`: core-only proof of `ctSelectArith_eq_ctSelect`, `fp61AddBranchless_eq_mod`, two-limb `packFp61Limbs` roundtrip and injectivity, carry-fold modulo `p61`, and `Refines` transitivity/composition.
   - `GlobalAbiAndBudgetInvariants.lean` (frozen baseline module): proves the `5,115,904`-byte SAB partition sum, `CL17..CL24` offsets (`2,176..3,199`) and `128`-byte alignment, pairwise disjointness across all SAB regions, `cl_offset_injective`, magic injectivity across `Fin 8`, IPv6 MTU bound (`32 + 1120 = 1152 < 1280`), and baseline v1.0.0/v1.1.0 `global_inventory_closures` (`132`, `67`, `46`, `19`, `46`, `32`). The v1.2.0 release expands live repository inventory to `140`, `73`, `54`, `19`, `47`, `32`, enforced by `scripts/verify_workspace_dag.py` and `scripts/verify_source_hygiene.py`.

## ProVerif 16, TLA+ 16, Quint 13, and EasyCrypt 1

1. ProVerif (`specs/proverif/`, `16/16` files, `0` false queries): `bilateral_job_bound_relay_credits.pv`, `bilinear_freivalds_fiat_shamir_binding.pv`, `confidential_pir_rag_query_privacy.pv`, `dealerless_silent_ot_uc_secrecy.pv`, `dishonest_majority_n_minus_1_secrecy.pv`, `frost_two_round_unforgeability.pv`, `hybrid_mldsa65_kernel_manifest.pv`, `hybrid_mlkem768_onion_unlinkability.pv`, `hybrid_x25519_mlkem768_handshake.pv`, `loopix_gpa_timing_unlinkability.pv`, `migration_0rtt_anti_replay.pv`, `pq_epoch_ratchet_pcs.pv` (`v1.2.0`: Dual-PRF ML-KEM-768 epoch ratchet FS, PCS, and KCI queries), `rlnc_homomorphic_mac_f256_anti_pollution.pv`, `rss_3party_prompt_weight_secrecy.pv`, `threshold_ecvrf_canary_indistinguishability.pv`, `zk_rln_double_signal_slashing.pv`.
2. TLA+ (`specs/tla/`, `16/16` files with `.cfg`, TLC2): `BftCommitteeControlPlane`, `DagBftControlPlane`, `DefconCorrelatedFaultBreaker`, `DisaggregatedPoolSafety`, `EndToEndMeshLiveness` (`306` Python BFS baseline states), `LazyTwoLevelBisectionGame`, `LoopixCoverTrafficLiveness`, `MultiTabWebLockLeaderElection`, `NatTraversalEscalationMachine`, `OpfsPostStorageChallenge`, `PredictivePreMigrationLiveness`, `RlnSlashingAndQueueLiveness` (`v1.2.0`: RLN slashing quarantine safety and credit-bounded disaggregated queue liveness), `SpeculativeSwarmVerify`, `StaggeredEightGroupCowCheckpoint`, `StreamingFedNovaDiLoCo`, and `TitForTatComputeAccounting` (`7,129` Python BFS baseline states).
3. Quint (`specs/quint/`, `13/13` files, `--invariant=invAll`): `bisection_liveness_6rounds.qnt`, `cow_vram_12_5_bound.qnt`, `disaggregated_prefill_decode_handoff.qnt`, `federated_lora_mpc_epoch_sync.qnt`, `lrc_8_4_2_opfs_repair.qnt`, `moe_churn_hedged_failover.qnt`, `pq_kademlia_sybil_resilience.qnt`, `ring_attention_kv_churn_handoff.qnt`, `rln_slashing_and_fec_bounds.qnt` (`v1.2.0`: RLN quarantine monotonicity and Gilbert-Elliott FEC parity bounds), `sleeper_cohort_25pct_cap.qnt`, `tit_for_tat_accounting.qnt` (`200,001` Python BFS baseline states), `vram_four_tier_watermarks.qnt`, `zero_bubble_pipeline_zbh1_zbh2.qnt`.
4. EasyCrypt (`specs/easycrypt/DualLpnPcgAndDpfInd.ec`, SHA-256 `936e82731f8b4bc896cb34ecb2512bbf9a84890cbdd35c60cbce056e69932b98`, `Structural Audit` only): formalizes two-party DPF share hiding (`dpf_share_indistinguishable`, `dpf_share_adv_zero`) and Dual-LPN PCG game-hopping (`GReal`, `GHybridLpn`, `GIdeal`, `real_vs_ideal_bound`, `dual_lpn_pcg_with_perfect_dpf`, `game_hop_three_bound`). Live discharge of EasyCrypt library lemmas (`dbool1E`/`dbool_fu`) remains pending an opam EasyCrypt solver host.

## Verus 23 Files and Kani 23 Files

1. Verus with Z3 (`23/23` files, `496` verified items, `0` errors):
   - `pm-abi` (`5`): `verus_sab_race_freedom.rs`, `verus_sab_cl5_cl8_extension.rs`, `verus_sab_cl9_cl12_and_indirect_queue.rs`, `verus_sab_cl13_cl16_extension.rs`, and `verus_sab_cl17_cl24_invariants.rs` (`36` region-pair + `28` `CL17..CL24`-pair disjointness checks and magic injectivity).
   - `pm-verify-adversarial` (`2`): `verus_bisection_termination.rs` and `verus_zero_spec_gap_refinement.rs`.
   - `pm-lattice-pcd` (`1`, `v1.2.0`): `verus_zk_lattice_norm_bounds.rs` (`Fp61` range and 16-ary balanced base-16 norm-reset bounds).
   - `pm-wgsl-jit` (`2`): `verus_wgsl_jit_bounds_safety.rs` and `verus_roofline_tile_selector.rs` (`v1.2.0`: SMEM `[2048, 16384]` B and `<= 300 us` micro-batch bounds).
   - Remaining `13` files: `verus_dag_bft_quorum_invariants.rs`, `verus_banded_rlnc_decode_safety.rs`, `verus_lora_rank_and_pir_bounds.rs`, `verus_mla_latent_bounds.rs`, `verus_dcf_interval_sum.rs`, `verus_mpc_rss_fp61_mul.rs`, `verus_nat_fsm_no_deadlock.rs`, `verus_spsc_shadow_ring.rs`, `verus_waitfree_cas_swap.rs`, `verus_megakernel_tiling_bounds.rs`, `verus_paged_kv_tlsf_isolation.rs`, `verus_tlsf_no_overlap.rs`, `verus_fp61_u32_limb_mul.rs`.
2. Kani with CBMC (`23/23` files, `104/104` harnesses across `17/17` crates, `0` `kani::assume`): `kani_wire_header_roundtrip.rs` (`7`), `kani_coupled_olia_bounds.rs` (`2`), `kani_mtu_1280_invariant.rs` (`2`), `kani_rlnc_1072b_simd_alignment.rs` (`2`), `kani_lattice_pcd_bounds.rs` (`7`), `kani_mla_and_e8p_bounds.rs` (`6`), `kani_fss_dcf_bounds.rs` (`6`), `kani_pcg_ggm_bounds.rs` (`3`), `kani_mpc_rss_invariants.rs` (`5`), `kani_garner_sign_exactness.rs` (`5`), `kani_minami_ozaki_residual_exact.rs` (`4`), `kani_rns4_rns5_e8_bounds.rs` (`6`), `kani_chunk_280kib_dual_alignment.rs` (`4`), `kani_lrc_8_4_2_and_wire_15.rs` (`4`), `kani_pcd_wire_and_ccs.rs` (`3`), `kani_rln_and_kademlia.rs` (`6`), `kani_fednova_normalization_weights.rs` (`4`), `kani_tit_for_tat_accounting.rs` (`4`), `kani_cow_12_5_ceiling.rs` (`3`), `kani_cohort_25pct_bound.rs` (`3`), `kani_gpu_prover_dispatch.rs` (`6`), `kani_wgsl_jit_invariants.rs` (`5`), and `kani_zk_sumcheck_bounds.rs` (`7`).

## Aeneas Refinement Manifest Ledger

`scripts/verify_aeneas_refinement_manifest.py` (`Structural Audit`) validates a deterministic SHA-256 ledger (`v1.2.0` `manifest_sha256` = `1f6afab95f26055640680872adb0a9c1621c090a51f84aec27a6c84498a27dea`; historical `v1.0.0` baseline digest was `4cb699fb57b960e5c0c84179d35727e64e8f27763c0af38adcb75ef3ef6c1148`) mapping `7` core crates (`pm-abi`, `pm-numerics`, `pm-zk-sumcheck`, `pm-mpc-fss`, `pm-lattice-pcd`, `pm-lora-pir-rag`, `pm-scheduler`) across `28` unique Rust source and formal specification files, rejecting missing files and path traversal (`..`). Stray prover artifacts (such as `.vo`, `.glob`, or solver caches) are cleared via `scripts/cleanup_stray_proof_artifacts.py`.
