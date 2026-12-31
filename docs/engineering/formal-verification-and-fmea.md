# Formal Verification Matrix, 140 Provers, and 54 Chaos FMEA Scenarios

## Complete Formal Verification Inventory

PlanetaryMesh enforces zero-trust verification across seven core proof assistants and model checkers (`140/140` `Machine-Checked` files) plus `1` structurally audited EasyCrypt game-hopping specification (`141` formal artifacts total), backed by zero comments, zero unproved obligations, zero axiomatic escapes, zero kernel-bypass reflection tactics, and zero unsafe code in core Rust crates.

Author: Anonymous Author (Independent Systems Contributor).

Counts enforced automatically by `scripts/verify_source_hygiene.py` and `scripts/verify_workspace_dag.py`:

1. Coq `8.16.1` (`16/16` `.v` files under `specs/coq/`, `ExtractionToLlvmIr.v` compiled last, `0` `Admitted.`): adds `DpfDcfAndDualLpnAlgebra.v` alongside `Fp61`, `Fp61Ext2`, `GF(256)`, Curve25519, Ristretto255 ECVRF, FROST, 3-party RSS-MPC, Dual-LPN PCG triples, FSS/DCF splines, GPU 2-limb NTT, ML-KEM-768, ML-DSA-65, Ajtai module homomorphism, and `ZeroSpecGapRefinement.v`.
2. Lean 4 `v4.20.0` (`33/33` core-only `.lean` files under `specs/lean4/PlanetaryMesh/`, excluding `lakefile.lean`, `0` `sorry`): `8` compiler proofs (including `QuantizationAndRooflineBounds.lean`), `11` numerics proofs, `3` scheduler proofs, and `11` verification proofs (including `ZkSumcheckAndLatticeNorm.lean`, `ZeroSpecGapRefinement.lean`, and frozen baseline `GlobalAbiAndBudgetInvariants.lean` proving SAB layout and v1.0.0/v1.1.0 `global_inventory_closures` while v1.2.0 expands inventory to `140`, `73`, `54`, `19`, `47`, `32`).
3. ProVerif `2.05` (`16/16` `.pv` files under `specs/proverif/`, `0` false queries): adds `pq_epoch_ratchet_pcs.pv` alongside `dishonest_majority_n_minus_1_secrecy.pv`, `hybrid_mlkem768_onion_unlinkability.pv`, `dealerless_silent_ot_uc_secrecy.pv`, `loopix_gpa_timing_unlinkability.pv`, `zk_rln_double_signal_slashing.pv`, and `confidential_pir_rag_query_privacy.pv`.
4. TLA+ `1.8.0` (`16/16` `.tla` models with `.cfg` configs under `specs/tla/`, TLC2): adds `RlnSlashingAndQueueLiveness.tla` alongside DAG-BFT, WebLock leader election, NAT FSM, OPFS PoSt, DiLoCo, Loopix cover traffic, disaggregated pools, predictive pre-migration, `TitForTatComputeAccounting.tla`, and `EndToEndMeshLiveness.tla`.
5. Quint `0.35.0` (`13/13` `.qnt` specs under `specs/quint/`, `--invariant=invAll`): adds `rln_slashing_and_fec_bounds.qnt` alongside bisection liveness, CoW VRAM `12.5%` ceiling, MoE churn failover, Ring Attention handoff, PQ-Kademlia Sybil resilience, disaggregated handoff, federated LoRA MPC sync, and `tit_for_tat_accounting.qnt`.
6. Verus with Z3 (`23/23` `verus_*.rs` files under `crates/*/proofs/`, `496` verified items, `0` errors): adds `verus_zk_lattice_norm_bounds.rs` and `verus_roofline_tile_selector.rs` alongside SAB cache-line isolation across `CL0..CL24`, TLSF and PagedKV non-aliasing, lock-free SPSC/CAS, NAT FSM, DAG-BFT, RLNC, RSS-MPC `Fp61` multiplication, DCF interval sums, megakernel tiling, MLA/LoRA/PIR bounds, `verus_fp61_u32_limb_mul.rs`, `verus_wgsl_jit_bounds_safety.rs`, and `verus_zero_spec_gap_refinement.rs`.
7. Kani with CBMC (`23/23` `kani_*.rs` files, `104/104` harnesses across `17/17` crates, `0` `kani::assume`): wire framing, IPv6 MTU bound, coupled OLIA, RNS/Garner/Minami-Ozaki, Dual-LPN PCG GGM bounds, HyperNova WHIR, 16-ary LatticeFold+, MLA/E8P, FSS/DCF, ZK-RLN/Kademlia, OPFS LRC, FedNova, GPU prover dispatch, WGSL JIT, SumCheck, and `kani_tit_for_tat_accounting.rs`.
8. EasyCrypt (`1` `.ec` file, `Structural Audit` only): `specs/easycrypt/DualLpnPcgAndDpfInd.ec` (SHA-256 `936e82731f8b4bc896cb34ecb2512bbf9a84890cbdd35c60cbce056e69932b98`) formalizing two-party DPF share hiding and Dual-LPN PCG game-hopping (`GReal`, `GHybridLpn`, `GIdeal`), pending an opam EasyCrypt solver host.

Full per-file catalog: `docs/engineering/04_FORMAL_VERIFICATION_MATRIX_132_PROVERS.md`.

## 54 Scenario Chaos FMEA Matrix

The `sim-chaos-fmea` crate executes `54/54` deterministic fault-injection integration scenarios (`F01..F54`, `--release`) with locked F08 soundness precision (Freivalds `-101.9972` bits, LogUp `-100.4262` bits):

1. `F01..F22` (P1 through P7): RNS vs Minami-Ozaki outliers, TDR bank conflicts, 100K flash-crowd partition, NTP skew, RLNC pollution, CoW `12.5%` OOM, FedNova heterogeneous steps, thermal hedge storm, Freivalds collusion, 6-round bisection griefing, 500-node Sybil eclipse, `300` us 4K frame overflow, BGP eclipse, DAG-BFT equivocation, Wi-Fi/5G 0-RTT handoff, LogUp 1-bit backdoor, OPFS Safari ITP erasure, GPU indirect queue saturation, MoE Byzantine churn, RSS-MPC 1-bit forgery, OPFS LRC repair, and recursive IVC splice forgery.
2. `F23..F30` (P8): `fmea_p8_pcg_n_minus_1_collusion_spdz`, `fmea_p8_whir_pcd_rate_shrink_forgery`, `fmea_p8_ternary_bitflip_and_pagedkv_isolation`, `fmea_p8_ring_attention_mid_prefix_churn`, `fmea_p8_mlkem768_downgrade_and_onion_corr`, `fmea_p8_multipath_30pct_burst_loss_fec`, `fmea_p8_gpu_timestamp_governor_overrun`, and `fmea_p8_flight_recorder_wraparound_integrity`.
3. `F31..F38` (P9, `sim-chaos-fmea/src/fmea_inference_and_privacy.rs`): MLA Q2 dequant fault, E8P codebook bit-flip recovery, WebGPU prover SumCheck forgery, EAGLE-3 rollback integrity, disaggregated KV reroute, MPC-FSS DPF/DCF share corruption, PQ signature/Loopix replay drop, and ZK-RLN double-signal slashing.
4. `F39..F46` (P10, `sim-chaos-fmea/src/fmea_folding_and_accounting.rs`): megakernel shmem overflow, LatticeFold+ Ajtai norm rejection, federated LoRA Byzantine clipping, OPFS DPF-PIR OOB privacy pad, CT taint/refinement lockdown, Tit-for-Tat free-rider isolation, `CL17..CL24` torn-write guard, and `fmea_p10_cascade_forensic_replay`.
5. `F47..F54` (`v1.2.0` scenarios in `sim-chaos-fmea/scenarios/`):
   - `F47` `fmea_47_zk_sumcheck_round_tamper_rejected.rs`: separable ZK-Sumcheck `v = 20` soundness budget and exhaustive round-coefficient tamper rejection.
   - `F48` `fmea_48_latticefold_norm_slack_overflow_rejected.rs`: balanced base-16 `[-8, +7]` roundtrip and rejection of norm slack `> 2,048` and hard cap `16,383`.
   - `F49` `fmea_49_pq_ratchet_state_compromise_pcs_recovery.rs`: `1,120`-byte PQ-KEM epoch ratchet PCS recovery after full chain/transcript/epoch compromise.
   - `F50` `fmea_50_pq_ratchet_malformed_ct_implicit_reject.rs`: malformed ciphertext implicit rejection, epoch non-mutation, header tag tamper, and truncation rejection.
   - `F51` `fmea_51_rln_equivocation_extract_and_dag_quarantine.rs`: Fermat `fp61_inv_ct` secret extraction into `128`-byte `PMSL` `SlashingReceipt`, checksum/forgery checks, and DAG quarantine.
   - `F52` `fmea_52_gilbert_elliott_burst_loss_fec_recovery.rs`: `isqrt_u128`, clean `R = 4`, burst `R in [36, 64]`, EWMA adaptation, and Cauchy GF(256) decode recovery (`K = 64`).
   - `F53` `fmea_53_roofline_governor_300us_microbatch_enforced.rs`: Q16.16 `RooflineTileSelector` `[2,048, 16,384]` B SMEM bounds and `<= 300 us` micro-batch splitting.
   - `F54` `fmea_54_disagg_queue_drain_under_peer_quarantine.rs`: `CreditBoundedDisaggQueue` credit conservation, idempotent peer quarantine rerouting, and dead-letter drain.

## Verification Categories

1. `Machine-Checked`: `140/140` formal provers (`496` Verus items, `104/104` Kani harnesses across `17/17` crates, `0` `assume`), `559/559` Rust tests (debug plus `--release`, `0` clippy/wasm32 code warnings), `54/54` Chaos FMEA (`F01..F54`, `--release`), `47/47` WGSL shaders (`naga 31.0.1`), `42/42` Zig `0.15.2` tests (`3x` Dudect `< 4.500`, `zig_live_pass`, `4/4` Fiat `.ll`), `5/5` dual-mode Playwright checks (`--retries=0`), and `10/10` GitHub Actions CI checks.
2. `Structural Audit`: `verify_workspace_dag.py`, `verify_source_hygiene.py`, `verify_docs_style.py`, `verify_llvm_ct_secret_taint.py` (`27` `.zig` + `4` `.ll`, `0` violations, `39` allowlist hits), `verify_aeneas_refinement_manifest.py` (`1f6afab95f26055640680872adb0a9c1621c090a51f84aec27a6c84498a27dea`), `verify_differential_oracle.py`, EasyCrypt `DualLpnPcgAndDpfInd.ec` (`936e8273...2b98`, pending opam EasyCrypt solver host), C11 Dudect Clang `-O2`/GCC UBSan (`0` UB traps), and offline deterministic attestation (`generate_release_attestation.py`, `verify_release_attestation.py`).
3. `Analytic Bound`: closed-form cryptographic error probabilities (incl. ZK-Sumcheck `< 2^-116.069`), Prange ISD security, VRAM/bandwidth/overlap inequalities, and Brotli-11 runtime sizes vs ceilings.
4. `Hardware-Pending`: bare-metal Dudect 1M on an isolated physical CPU core (`bench/dudect_baremetal_1m.c`), physical four-browser WebGPU silicon profiling (`tests/playwright_webgpu_matrix.ts` exporting `CANONICAL_WEBGPU_MATRIX`), live opam EasyCrypt solver host, and multi-ASN VPS deployment (`deploy/2vps-multi-asn/`).