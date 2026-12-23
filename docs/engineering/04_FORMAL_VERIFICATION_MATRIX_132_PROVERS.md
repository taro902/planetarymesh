# Formal Verification Matrix for 132 Prover Artifacts and EasyCrypt

Author: Anonymous Author (Independent Systems Contributor).

Verification Categories: The repository houses `132` core formal prover files across seven proof assistants and model checkers plus `1` EasyCrypt game-hopping specification (`133` formal artifacts total). All `133` files pass `Structural Audit` hygiene checks (`scripts/verify_source_hygiene.py`, `scripts/verify_workspace_dag.py`). Full solver discharge (`Machine-Checked`) requires `PM_STRICT_PROVERS=1 bash scripts/run_full_audit.sh` in a runner provisioned with `coqc`, `lake`, `proverif`, `tlc`, `quint`, `verus`, `cargo-kani`, and `easycrypt`; minimal developer sandboxes without those binaries must not claim solver execution beyond what actually ran.

## Summary Inventory Across Eight Formal Systems

1. Seven core formal systems (`132` files total):
   - Coq `8.16.1`: `15` `.v` files under `specs/coq/`.
   - Lean 4 `v4.20.0` (core-only, excluding `lakefile.lean`): `31` `.lean` files under `specs/lean4/PlanetaryMesh/`.
   - ProVerif `2.05`: `15` `.pv` files under `specs/proverif/`.
   - TLA+ `1.8.0` (TLC2): `15` `.tla` files with `.cfg` configs under `specs/tla/`.
   - Quint `0.35.0`: `12` `.qnt` files under `specs/quint/`.
   - Verus with Z3: `21` `verus_*.rs` files under `crates/*/proofs/`.
   - Kani CBMC: `23` `kani_*.rs` files under `crates/*/proofs/`.
   - Subtotal across the seven core provers: `15 + 31 + 15 + 15 + 12 + 21 + 23 = 132`.
2. Cryptographic game-hopping extension (`1` file):
   - EasyCrypt: `specs/easycrypt/DualLpnPcgAndDpfInd.ec` (pure ASCII, zero comments, zero `admit`, zero `axiom`/`Axiom`).
3. Proof-hygiene locks enforced across all `133` formal specification files:
   - Zero comments in any `.v`, `.lean`, `.pv`, `.tla`, `.qnt`, `.ec`, or `verus_*.rs` / `kani_*.rs` file.
   - Zero `sorry`, `Admitted.`, `admit(`, `assume(`, `Axiom`, `native_decide`, or `kani::assume(` escapes.
   - Pure ASCII enforced on `.ec` and refinement/closure modules; `lakefile.lean` and `ExtractionToLlvmIr.v` preserve strict build ordering.

## Coq 15 Files

Directory: `specs/coq/` (`-Q specs/coq PlanetaryMeshCrypto`; `ExtractionToLlvmIr.v` always compiles last).

1. `AjtaiModuleHomomorphism.v`: Ajtai lattice commitment homomorphism over `q = 3329, n = 256`.
2. `Curve25519ConstantTime.v`: constant-time Curve25519 arithmetic.
3. `DualLpnPcgTriples.v`: Dual-LPN PCG collusion secrecy, Beaver multiplication, and SPDZ MAC homomorphism.
4. `ExtractionToLlvmIr.v`: Fiat-Crypto extraction driver (compiled last).
5. `FieldGF256Simd.v`: GF(256) polynomial `0x11D` SIMD arithmetic.
6. `FieldMersenne61.v`: `Fp61` base field arithmetic.
7. `FieldMersenne61Ext2.v`: `Fp61Ext2` quadratic extension field arithmetic.
8. `Fp61Limb32GpuNtt.v`: 31-bit and 30-bit limb arithmetic for GPU NTT.
9. `FrostRistretto255.v`: two-round FROST threshold signatures.
10. `FssDcfSplineCorrectness.v`: DCF interval reconstruction and spline correctness.
11. `MlDsa65NttBounds.v`: ML-DSA-65 (`q = 8,380,417`) NTT bounds.
12. `MlKem768NttCorrectness.v`: ML-KEM-768 (`q = 3,329`) Barrett and Montgomery correctness.
13. `ReplicatedSecretSharingMpc.v`: three-party RSS-MPC correctness and privacy.
14. `Ristretto255Ecvrf.v`: Ristretto255 ECVRF verification.
15. `ZeroSpecGapRefinement.v`: proves `p61` positivity, `2^61 = p61 + 1`, arithmetic `ct_select` equivalence, branchless `fp61_add_branchless` refinement to `(a + b) mod p61`, two-limb packing injectivity and roundtrip, carry-fold congruence, and transitive `Refines` composition.

## Lean 4 Core Only 31 Files

Directory: `specs/lean4/PlanetaryMesh/` (zero Mathlib, zero `lemma` or `set` keywords in closure/refinement modules, pure ASCII).

1. Compiler (`7` files): `MegakernelFusionEquivalence.lean`, `PmGirDependentShapes.lean`, `PmGirEGraphRewriteSoundness.lean`, `WgslUniformityTypeSoundness.lean`, `WgslWasmEquivalence.lean`, `WorkgroupDeadlockFreedom.lean`, `XorSwizzleBijection.lean`.
2. Numerics (`11` files): `DyadicRingHomomorphismPhi.lean`, `E8LatticeEf21Convergence.lean`, `FixedPointQ824Remez.lean`, `GarnerMixedRadixSignTest.lean`, `MinamiOzakiIterativeSplit.lean`, `Mla28xCompressionBounds.lean`, `OnlineFlashAttentionDeterminism.lean`, `RnsCrtEightPrimes.lean`, `SubnormalFtzCanonicalNan.lean`, `TernaryLutExactness.lean`, `ThreeBinSuperaccumulator.lean`.
3. Scheduler (`3` files): `Eagle3SpeedupBounds.lean`, `RingAttentionOverlapBounds.lean`, `SparseMoeCapacityConservation.lean`.
4. Verify (`10` files): `FriJohnsonProximityBound.lean`, `HypergeometricCanaryBounds.lean`, `LatticeFold16ArySoundness.lean`, `LogUpLookupSoundness.lean`, `MultilinearSumcheckSoundness.lean`, `RecursiveEpochIvcSoundness.lean`, `TwoSidedBilinearFreivalds.lean`, `WhirRateShrinkingSoundness.lean`, plus:
   - `ZeroSpecGapRefinement.lean`: core-only proof of `ctSelectArith_eq_ctSelect`, `fp61AddBranchless_eq_mod`, two-limb `packFp61Limbs` roundtrip and injectivity, carry-fold modulo `p61`, and `Refines` transitivity/composition.
   - `GlobalAbiAndBudgetInvariants.lean`: proves `5,115,904`-byte SAB partition sum, `CL17..CL24` offsets (`2,176..3,199`) and `128`-byte alignment, pairwise disjointness across all SAB regions, `cl_offset_injective`, magic injectivity across `Fin 8`, IPv6 MTU bound (`32 + 1120 = 1152 < 1280`), and `global_inventory_closures` (`132`, `67`, `46`, `19`, `46`, `32`).

## ProVerif 15, TLA+ 15, Quint 12, and EasyCrypt 1

1. ProVerif (`specs/proverif/`, `15` files): `bilateral_job_bound_relay_credits.pv`, `bilinear_freivalds_fiat_shamir_binding.pv`, `confidential_pir_rag_query_privacy.pv`, `dealerless_silent_ot_uc_secrecy.pv`, `dishonest_majority_n_minus_1_secrecy.pv`, `frost_two_round_unforgeability.pv`, `hybrid_mldsa65_kernel_manifest.pv`, `hybrid_mlkem768_onion_unlinkability.pv`, `hybrid_x25519_mlkem768_handshake.pv`, `loopix_gpa_timing_unlinkability.pv`, `migration_0rtt_anti_replay.pv`, `rlnc_homomorphic_mac_f256_anti_pollution.pv`, `rss_3party_prompt_weight_secrecy.pv`, `threshold_ecvrf_canary_indistinguishability.pv`, `zk_rln_double_signal_slashing.pv`.
2. TLA+ (`specs/tla/`, `15` files with `.cfg`): `BftCommitteeControlPlane`, `DagBftControlPlane`, `DefconCorrelatedFaultBreaker`, `DisaggregatedPoolSafety`, `LazyTwoLevelBisectionGame`, `LoopixCoverTrafficLiveness`, `MultiTabWebLockLeaderElection`, `NatTraversalEscalationMachine`, `OpfsPostStorageChallenge`, `PredictivePreMigrationLiveness`, `SpeculativeSwarmVerify`, `StaggeredEightGroupCowCheckpoint`, `StreamingFedNovaDiLoCo`, plus:
   - `TitForTatComputeAccounting.tla`: `Peers = {1, 2, 3}`, `MaxCredit = 4`, `MaxDebt = 2`, `MaxEpoch = 2`, `MaxTotalIssued = 6`; verifies `TypeOK`, `CreditConservation`, `DebtBounded`, `ThrottleSoundness` (Python BFS `Structural Audit` cross-check explored `7,129` states with `0` violations prior to TLC2 run).
   - `EndToEndMeshLiveness.tla`: `Jobs = {1, 2}`, `MaxFrames = 3`; verifies `TypeOK`, `MonotonicPipelineOrder`, `NoUnprovedSabCommit`, `ForensicCountBounded`, `SlashedNeverExecutes` (Python BFS `Structural Audit` cross-check explored `306` states with `0` violations prior to TLC2 run).
3. Quint (`specs/quint/`, `12` files): `bisection_liveness_6rounds.qnt`, `cow_vram_12_5_bound.qnt`, `disaggregated_prefill_decode_handoff.qnt`, `federated_lora_mpc_epoch_sync.qnt`, `lrc_8_4_2_opfs_repair.qnt`, `moe_churn_hedged_failover.qnt`, `pq_kademlia_sybil_resilience.qnt`, `ring_attention_kv_churn_handoff.qnt`, `sleeper_cohort_25pct_cap.qnt`, `vram_four_tier_watermarks.qnt`, `zero_bubble_pipeline_zbh1_zbh2.qnt`, plus `tit_for_tat_accounting.qnt` (`invAll` cross-checked across `200,001` Python BFS states with `0` violations prior to Quint `0.35.0` run).
4. EasyCrypt (`specs/easycrypt/DualLpnPcgAndDpfInd.ec`): formalizes two-party DPF share hiding (`dpf_share_indistinguishable`, `dpf_share_adv_zero`) and Dual-LPN PCG game-hopping (`GReal`, `GHybridLpn`, `GIdeal`, `real_vs_ideal_bound`, `dual_lpn_pcg_with_perfect_dpf`, `game_hop_three_bound`). Live discharge of EasyCrypt library lemmas (`dbool1E`/`dbool_fu`) requires `easycrypt` on a provisioned CI runner.

## Verus 21 Files and Kani 23 Files

1. Verus (`21` files):
   - `pm-abi` (`5`): `verus_sab_race_freedom.rs`, `verus_sab_cl5_cl8_extension.rs`, `verus_sab_cl9_cl12_and_indirect_queue.rs`, `verus_sab_cl13_cl16_extension.rs`, and `verus_sab_cl17_cl24_invariants.rs` (`36` region-pair + `28` `CL17..CL24`-pair disjointness checks and magic injectivity).
   - `pm-verify-adversarial` (`2`): `verus_bisection_termination.rs` and `verus_zero_spec_gap_refinement.rs` (constant-time `exec_ct_select_u64` via `bit_vector`, branchless `exec_fp61_add_canonical`, `exec_saturating_credit_add`, carry-fold, and quantified refinement transitivity).
   - Remaining `14` files: `verus_dag_bft_quorum_invariants.rs`, `verus_banded_rlnc_decode_safety.rs`, `verus_lora_rank_and_pir_bounds.rs`, `verus_mla_latent_bounds.rs`, `verus_dcf_interval_sum.rs`, `verus_mpc_rss_fp61_mul.rs`, `verus_nat_fsm_no_deadlock.rs`, `verus_spsc_shadow_ring.rs`, `verus_waitfree_cas_swap.rs`, `verus_megakernel_tiling_bounds.rs`, `verus_paged_kv_tlsf_isolation.rs`, `verus_tlsf_no_overlap.rs`, `verus_fp61_u32_limb_mul.rs`, `verus_wgsl_jit_bounds_safety.rs`.
2. Kani (`23` files under `crates/*/proofs/`): `kani_wire_header_roundtrip.rs`, `kani_coupled_olia_bounds.rs`, `kani_mtu_1280_invariant.rs`, `kani_rlnc_1072b_simd_alignment.rs`, `kani_lattice_pcd_bounds.rs`, `kani_mla_and_e8p_bounds.rs`, `kani_fss_dcf_bounds.rs`, `kani_pcg_ggm_bounds.rs`, `kani_mpc_rss_invariants.rs`, `kani_garner_sign_exactness.rs`, `kani_minami_ozaki_residual_exact.rs`, `kani_rns4_rns5_e8_bounds.rs`, `kani_chunk_280kib_dual_alignment.rs`, `kani_lrc_8_4_2_and_wire_15.rs`, `kani_pcd_wire_and_ccs.rs`, `kani_rln_and_kademlia.rs`, `kani_fednova_normalization_weights.rs`, `kani_cow_12_5_ceiling.rs`, `kani_cohort_25pct_bound.rs`, `kani_gpu_prover_dispatch.rs`, `kani_wgsl_jit_invariants.rs`, `kani_zk_sumcheck_bounds.rs`, and `crates/pm-scheduler/proofs/kani_tit_for_tat_accounting.rs` (`4` `#[kani::unwind(66)]` harnesses covering conservation, `u64::MAX` overflow safety, free-rider throttling/debt cap, and monotonic redemption).

## Aeneas Refinement Manifest Ledger

`scripts/verify_aeneas_refinement_manifest.py` (`Structural Audit`) validates a deterministic SHA-256 ledger (`manifest_sha256` = `4cb699fb57b960e5c0c84179d35727e64e8f27763c0af38adcb75ef3ef6c1148`) mapping `7` core crates (`pm-abi`, `pm-numerics`, `pm-zk-sumcheck`, `pm-mpc-fss`, `pm-lattice-pcd`, `pm-lora-pir-rag`, `pm-scheduler`) across `28` unique Rust source and formal specification files, rejecting missing files and path traversal (`..`). Stray prover artifacts (such as `.vo`, `.glob`, or solver caches) are cleared via `scripts/cleanup_stray_proof_artifacts.py`.
