# Formal Verification Matrix, 132 Provers, and 46 Chaos FMEA Scenarios

## Complete Formal Verification Inventory

PlanetaryMesh enforces zero-trust verification across seven core proof assistants and model checkers (`132` files) plus `1` EasyCrypt game-hopping specification (`133` formal artifacts total), backed by zero comments, zero unproved obligations, zero axiomatic escapes, zero kernel-bypass reflection tactics, and zero unsafe code in core Rust crates.

Author: Anonymous Author (Independent Systems Contributor).

Counts enforced automatically by `scripts/verify_source_hygiene.py` and `scripts/verify_workspace_dag.py`:

1. Coq `8.16.1` (`15` `.v` files under `specs/coq/`, `ExtractionToLlvmIr.v` compiled last): covers `Fp61`, `Fp61Ext2`, `GF(256)`, Curve25519, Ristretto255 ECVRF, FROST, 3-party RSS-MPC, Dual-LPN PCG triples, FSS/DCF splines, GPU 2-limb NTT, ML-KEM-768, ML-DSA-65, Ajtai module homomorphism, and `ZeroSpecGapRefinement.v`.
2. Lean 4 `v4.20.0` (`31` core-only `.lean` files under `specs/lean4/PlanetaryMesh/`, excluding `lakefile.lean`): `7` compiler proofs, `11` numerics proofs, `3` scheduler proofs, and `10` verification proofs including `ZeroSpecGapRefinement.lean` and `GlobalAbiAndBudgetInvariants.lean` (`global_inventory_closures`).
3. ProVerif `2.05` (`15` `.pv` files under `specs/proverif/`): symbolic secrecy, unlinkability, anti-replay, anti-pollution, slashing, and PQ handshake queries including `dishonest_majority_n_minus_1_secrecy.pv`, `hybrid_mlkem768_onion_unlinkability.pv`, `dealerless_silent_ot_uc_secrecy.pv`, `loopix_gpa_timing_unlinkability.pv`, `zk_rln_double_signal_slashing.pv`, and `confidential_pir_rag_query_privacy.pv`.
4. TLA+ `1.8.0` (`15` `.tla` models with `.cfg` configs under `specs/tla/`): DAG-BFT, WebLock leader election, NAT FSM, OPFS PoSt, DiLoCo, Loopix cover traffic, disaggregated pools, predictive pre-migration, `TitForTatComputeAccounting.tla`, and `EndToEndMeshLiveness.tla`.
5. Quint `0.35.0` (`12` `.qnt` specs under `specs/quint/`): bisection liveness, CoW VRAM `12.5%` ceiling, MoE churn failover, Ring Attention handoff, PQ-Kademlia Sybil resilience, disaggregated handoff, federated LoRA MPC sync, and `tit_for_tat_accounting.qnt`.
6. Verus with Z3 (`21` `verus_*.rs` files under `crates/*/proofs/`): SAB cache-line isolation across `CL0..CL24`, TLSF and PagedKV non-aliasing, lock-free SPSC/CAS, NAT FSM, DAG-BFT, RLNC, RSS-MPC `Fp61` multiplication, DCF interval sums, megakernel tiling, MLA/LoRA/PIR bounds, `verus_fp61_u32_limb_mul.rs`, `verus_wgsl_jit_bounds_safety.rs`, and `verus_zero_spec_gap_refinement.rs`.
7. Kani with CBMC (`23` `kani_*.rs` files under `crates/*/proofs/`): wire framing, IPv6 MTU bound, coupled OLIA, RNS/Garner/Minami-Ozaki, Dual-LPN PCG GGM bounds, HyperNova WHIR, 16-ary LatticeFold+, MLA/E8P, FSS/DCF, ZK-RLN/Kademlia, OPFS LRC, FedNova, GPU prover dispatch, WGSL JIT, SumCheck, and `kani_tit_for_tat_accounting.rs`.
8. EasyCrypt (`1` `.ec` file): `specs/easycrypt/DualLpnPcgAndDpfInd.ec` formalizing two-party DPF share hiding and Dual-LPN PCG game-hopping (`GReal`, `GHybridLpn`, `GIdeal`).

Full per-file catalog: `docs/engineering/04_FORMAL_VERIFICATION_MATRIX_132_PROVERS.md`.

## 46 Scenario Chaos FMEA Matrix

The `sim-chaos-fmea` crate executes `46` deterministic fault-injection integration scenarios (`F01..F46`) with locked F08 soundness precision (Freivalds `-101.9972` bits, LogUp `-100.4262` bits):

1. `F01..F22` (P1 through P7): RNS vs Minami-Ozaki outliers, TDR bank conflicts, 100K flash-crowd partition, NTP skew, RLNC pollution, CoW `12.5%` OOM, FedNova heterogeneous steps, thermal hedge storm, Freivalds collusion, 6-round bisection griefing, 500-node Sybil eclipse, `300` us 4K frame overflow, BGP eclipse, DAG-BFT equivocation, Wi-Fi/5G 0-RTT handoff, LogUp 1-bit backdoor, OPFS Safari ITP erasure, GPU indirect queue saturation, MoE Byzantine churn, RSS-MPC 1-bit forgery, OPFS LRC repair, and recursive IVC splice forgery.
2. `F23..F30` (P8): `fmea_p8_pcg_n_minus_1_collusion_spdz`, `fmea_p8_whir_pcd_rate_shrink_forgery`, `fmea_p8_ternary_bitflip_and_pagedkv_isolation`, `fmea_p8_ring_attention_mid_prefix_churn`, `fmea_p8_mlkem768_downgrade_and_onion_corr`, `fmea_p8_multipath_30pct_burst_loss_fec`, `fmea_p8_gpu_timestamp_governor_overrun`, and `fmea_p8_flight_recorder_wraparound_integrity`.
3. `F31..F38` (P9, `sim-chaos-fmea/src/fmea_inference_and_privacy.rs`): MLA Q2 dequant fault, E8P codebook bit-flip recovery, WebGPU prover SumCheck forgery, EAGLE-3 rollback integrity, disaggregated KV reroute, MPC-FSS DPF/DCF share corruption, PQ signature/Loopix replay drop, and ZK-RLN double-signal slashing.
4. `F39..F46` (P10, `sim-chaos-fmea/src/fmea_folding_and_accounting.rs`): megakernel shmem overflow, LatticeFold+ Ajtai norm rejection, federated LoRA Byzantine clipping, OPFS DPF-PIR OOB privacy pad, CT taint/refinement lockdown, Tit-for-Tat free-rider isolation, `CL17..CL24` torn-write guard, and `fmea_p10_cascade_forensic_replay`.

## Verification Categories

1. `Machine-Checked`: solver discharge executed via `PM_STRICT_PROVERS=1 bash scripts/run_full_audit.sh` (with `scripts/cleanup_stray_proof_artifacts.py` removing stray cache/output files) and `.github/workflows/formal-proofs-tla-lean-coq-verus.yml`.
2. `Structural Audit`: `verify_workspace_dag.py`, `verify_source_hygiene.py`, `verify_docs_style.py`, `verify_llvm_ct_secret_taint.py`, `verify_aeneas_refinement_manifest.py`, `verify_differential_oracle.py`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `cargo test --release -p sim-chaos-fmea`.
3. `Analytic Bound`: closed-form cryptographic error probabilities, Prange ISD security, VRAM/bandwidth/overlap inequalities, and Brotli-11 ceiling checks.
4. `Hardware-Pending`: `bench/dudect_baremetal_1m.c`, four-browser WebGPU matrix (`tests/playwright_webgpu_matrix.ts` exporting `CANONICAL_WEBGPU_MATRIX` and `sim-chaos-fmea/browser-matrix/`), and multi-ASN VPS deployment (`deploy/2vps-multi-asn/`).