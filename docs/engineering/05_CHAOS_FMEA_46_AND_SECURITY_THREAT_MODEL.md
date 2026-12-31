# Chaos FMEA 54 Scenarios and Security Threat Model

Author: Anonymous Author (Independent Systems Contributor).

Verification Categories: All `54/54` adversarial fault-injection scenarios (`F01..F54`) live under `sim-chaos-fmea/scenarios/` and execute deterministically under `cargo test --release -p sim-chaos-fmea` (`Structural Audit` / `Machine-Checked` software tests). Cryptographic soundness margins and packet-loss failure probabilities are `Analytic Bound`. Headless Playwright CI passes `5/5` (`--retries=0`); physical bare-metal Dudect 1M runs on an isolated CPU core, physical four-browser WebGPU silicon profiling (`CANONICAL_WEBGPU_MATRIX`), live opam EasyCrypt execution, and multi-ASN VPS deployment tests remain `Hardware-Pending`.

## Adversary and Trust Threat Model

PlanetaryMesh assumes zero institutional trust across participating consumer browsers and relay operators:

1. Dishonest-majority MPC collusion: up to `t = n - 1` of `n in [3, 16]` browsers may collude, tamper with shares, or replay proofs; active Commit-then-Open SPDZ MACs over `Fp61Ext2` detect any single-bit forgery with probability `>= 1 - 2 / P61^2` and zeroize `Delta`.
2. Sybil, Eclipse, equivocation, and free-rider attacks: mitigated by `256`-bit ML-DSA-bound Kademlia IDs, Argon2id 64 MiB PoW gating, ZK-RLN epoch double-signaling secret extraction via branchless Fermat `fp61_inv_ct` producing a `128`-byte `SlashingReceipt` (`PMSL` magic, `0x504D_534C`) verified by `pm-consensus-dag` quarantine, sleeper-cohort `25%` caps, credit-bounded disaggregated queue drain (`CreditBoundedDisaggQueue`), and Tit-for-Tat compute debt caps (`TitForTatError::DebtCapExceeded`).
3. Network surveillance, state compromise, and downgrade attacks: mitigated by hybrid ML-KEM-768 plus X25519 key exchange, the constant-time Dual-PRF ML-KEM-768 epoch ratchet (`crypto-zig/src/kem/pq_epoch_ratchet.zig`, `1,120`-byte payload within `1,152`-byte wire cap, implicit rejection, volatile `defer` zeroization, monotonic epoch and 1-epoch reorder checks), 3-hop Sphinx onion headers, fixed `1,088`-byte Loopix Poisson frames with cover traffic and trickle alarms, GF(256) `0x11D` Cauchy multipath FEC (`K = 64, N = 128`), and adaptive integer `GilbertElliottFecController` parity (`K = 64`, `R in [4, 64]`).
4. Numerical poisoning, kernel overflow, and proof forgery: mitigated by deterministic integer/RNS/Q8.24 execution, `QuantizationErrorEnvelope`, overflow-checked `q24_div`, `s72_shr1` pre-division checks, MLIR `AffineDependenceValidator` (`[2048, 16384]` B shared memory, bank-conflict strides, uniform barriers), integer Q16.16 `RooflineTileSelector` (`<= 300 us` micro-batch governor), bilinear Freivalds (`-101.9972` bits), LogUp (`-100.4262` bits), separable ZK-Sumcheck blinding (`DST = "PM-ZKSC-FP61E2-v1.2"`, soundness `< 2^-116.069` at `v = 20`), 4-ary HyperNova + WHIR 20-bit PoW (`<= 26,000` bytes), 16-ary LatticeFold+ Ajtai centered infinity-norm enforcement (`<= 1,664`) with balanced base-16 norm resets (`[-8, +7]`, slack `<= 2,048 < 16,383`), and two-level bisection dispute resolution.
5. Browser isolation and side-channel attacks: enforced by strict COOP (`same-origin`), COEP (`require-corp`), CORP (`same-origin`), CSP (`script-src 'self' 'wasm-unsafe-eval'`), non-extractable WebCrypto handles, `128`-byte SAB cache-line alignment, FNV-1a torn-write guards, `asm volatile` value barriers in `crypto-zig/src/constant_time.zig`, `42/42` Zig `0.15.2` tests with `3x` Dudect `< 4.500`, and `verify_llvm_ct_secret_taint.py` scanning all `27` `.zig` files under `crypto-zig/src/` plus `4` Fiat-Crypto `.ll` files (`10` functions) with `0` violations (`39` audited public-allowlist hits). Public-CRT helpers `dyadic_phi_rotate61.zig:29` and `garner_mrc_signed.zig:65` invoke `@mod` strictly on publicly known compile-time CRT moduli or shift indices.
6. Supply-chain and archive tampering: mitigated by the offline deterministic release attestation bundle (`scripts/generate_release_attestation.py`, `scripts/verify_release_attestation.py`, `PM_LEAF_V1` Merkle root, sorted POSIX zip entries with fixed mtime, and SHA-256 locks on `5` frozen toolchain/CI files).
7. Residual risks (`Hardware-Pending`): physical microarchitectural cache/power timing on isolated bare-metal CPUs beyond Clang `-O2`/GCC UBSan and Zig Dudect runs, physical GPU silicon drivers across Chromium/Firefox/Safari/Mobile TBDR, live opam EasyCrypt execution, and live BGP/ISP eclipse dynamics on multi-ASN VPS nodes.

## Core Scenarios F01 Through F30

Scenarios `F01..F30` reside directly in `sim-chaos-fmea/scenarios/`:

1. P1 Numerics and GPU stability (`2`): `fmea_p1_rns_crt_vs_minami_ozaki_outliers`, `fmea_p1_tdr_jetsam_bank_conflict`.
2. P2 Partition, clock skew, and RLNC pollution (`3`): `fmea_p2_partition_50pct_flash_crowd_100k`, `fmea_p2_quartz_skew_ntp_dcsctp_bloat`, `fmea_p2_rlnc_relay_pollution_replay`.
3. P3 CoW VRAM, FedNova, and thermal cascades (`3`): `fmea_p3_cow_12_5_oom_multitab_collision`, `fmea_p3_streaming_fednova_heterogeneous_steps`, `fmea_p3_thermal_cascade_hedge_storm`.
4. P4 Verification games and Sybils (`3`): `fmea_p4_bilinear_freivalds_collusion_trap`, `fmea_p4_bisection_6round_griefing_stress`, `fmea_p4_sleeper_cell_500_sybil_eclipse`.
5. P5 Frame budget (`1`): `fmea_p5_frame_budget_300us_4k_dpi_overflow`.
6. P6 BFT, handoff, LogUp, and OPFS erasures (`5`): `fmea_p6_bgp_eclipse_fiber_rtt_spoof`, `fmea_p6_dag_bft_33pct_equivocation`, `fmea_p6_mobile_wifi_5g_0rtt_handoff`, `fmea_p6_nonlinear_1bit_backdoor_logup`, `fmea_p6_opfs_triple_erasure_safari_itp`.
7. P7 Indirect queue, MoE, RSS, LRC, and IVC (`5`): `fmea_p7_gpu_indirect_queue_saturation`, `fmea_p7_moe_hotspot_churn_byzantine`, `fmea_p7_mpc_rss_1bit_spdz_forgery`, `fmea_p7_opfs_post_erasure_timeout_lrc`, `fmea_p7_recursive_ivc_forged_splice`.
8. P8 MPC, PCD, Ternary KV, PQ Onion, and Cockpit (`8`): `fmea_p8_pcg_n_minus_1_collusion_spdz`, `fmea_p8_whir_pcd_rate_shrink_forgery`, `fmea_p8_ternary_bitflip_and_pagedkv_isolation`, `fmea_p8_ring_attention_mid_prefix_churn`, `fmea_p8_mlkem768_downgrade_and_onion_corr`, `fmea_p8_multipath_30pct_burst_loss_fec`, `fmea_p8_gpu_timestamp_governor_overrun`, `fmea_p8_flight_recorder_wraparound_integrity`.

## Inference, Privacy, Folding, and Accounting Scenarios F31 Through F46

Sixteen thin test targets in `sim-chaos-fmea/scenarios/` dispatch into `sim-chaos-fmea/src/fmea_inference_and_privacy.rs` (`F31..F38`) and `sim-chaos-fmea/src/fmea_folding_and_accounting.rs` (`F39..F46`):

1. `F31` `fmea_p9_mla_latent_q2_dequant_fault`: injects MLA latent cache corruption and validates Q2 dequantization bounds.
2. `F32` `fmea_p9_e8p_codebook_bitflip_recovery`: injects E8P 1.0-bit codebook bit-flips and validates parity/recovery handling.
3. `F33` `fmea_p9_webgpu_prover_sumcheck_forgery`: forges `Fp61Ext2` SumCheck degree-4 round evaluations and verifies deterministic rejection.
4. `F34` `fmea_p9_eagle3_draft_rollback_integrity`: forces EAGLE-3 speculative draft mismatches and verifies exact Q24 rollback integrity.
5. `F35` `fmea_p9_disagg_prefill_decode_kv_reroute`: kills a decode worker during KV handoff and verifies rerouting with zero orphaned sessions.
6. `F36` `fmea_p9_mpc_fss_dpf_dcf_share_corruption`: corrupts DPF and DCF shares and verifies MAC/reconstruction fault detection.
7. `F37` `fmea_p9_pq_sig_and_loopix_replay_drop`: injects invalid PQ signatures and Loopix replay/trickle anomalies and confirms drop/alarm response.
8. `F38` `fmea_p9_zk_rln_double_signal_slashing`: submits two distinct signals in one epoch, recovers the Sybil secret, and verifies DHT quarantine.
9. `F39` `fmea_p10_megakernel_shmem_tiling_overflow`: requests shared memory exceeding `16,384` bytes and confirms hard rejection.
10. `F40` `fmea_p10_latticefold16_ajtai_norm_reject`: injects Ajtai centered infinity-norm violation `> 1,664` and confirms deterministic rejection.
11. `F41` `fmea_p10_federated_lora_byzantine_clip`: injects Byzantine outlier LoRA gradients and confirms Q8.24 L2 norm clipping.
12. `F42` `fmea_p10_opfs_pir_dpf_oob_privacy_pad`: tests out-of-bounds PIR query rejection and full-shard privacy-preserving scans.
13. `F43` `fmea_p10_ct_taint_refinement_lockdown`: injects CT/refinement digest mismatches and confirms lockdown detection.
14. `F44` `fmea_p10_tit_for_tat_freerider_isolation`: exhausts a free-rider debt cap and verifies `DebtCapExceeded`, throttling, and exact conservation.
15. `F45` `fmea_p10_sab_cl17_cl24_torn_write_guard`: corrupts magic, version, and FNV-1a checksum across all `8` cache lines `CL17..CL24` and confirms rejection.
16. `F46` `fmea_p10_cascade_forensic_replay`: chains multi-fault cascade recovery with Flight Recorder wraparound forensic replay checks.

## Release v1.2.0 Scenarios F47 Through F54

Eight dedicated scenario files under `sim-chaos-fmea/scenarios/` validate the five v1.2.0 protocol and compiler hardening pillars under `--release`:

1. `F47` `fmea_47_zk_sumcheck_round_tamper_rejected.rs`: verifies `SoundnessBudget` at `v = 20` (`>= 116` bits), proves and verifies separable masked ZK-Sumcheck under `ZK_SUMCHECK_DST = "PM-ZKSC-FP61E2-v1.2"`, and confirms every tampered round coefficient across all rounds is rejected.
2. `F48` `fmea_48_latticefold_norm_slack_overflow_rejected.rs`: checks `check_raw_norm_envelope` boundary acceptance at `2,048`, rejection at `2,049`, `-2,049`, and `16,383`, balanced base-16 digit range `[-8, +7]` roundtrip fidelity, and depth-5 `FoldBatch16Aggregator` rejection of norm slack overflow.
3. `F49` `fmea_49_pq_ratchet_state_compromise_pcs_recovery.rs`: validates `PQ_RATCHET_PAYLOAD_LEN = 1,120` (`32 + 1,120 = 1,152 < 1,280`), simulates full compromise of chain key, transcript, and epoch state, and verifies post-compromise secrecy recovery once a fresh ML-KEM-768 shared secret is mixed into the next epoch.
4. `F50` `fmea_50_pq_ratchet_malformed_ct_implicit_reject.rs`: flips a bit inside the ML-KEM-768 ciphertext wire body, confirms both implicit-reject and real shared secrets fail MAC verification without advancing `expected_epoch()`, and verifies tampered `header_bind_tag` and truncated frames fail closed.
5. `F51` `fmea_51_rln_equivocation_extract_and_dag_quarantine.rs`: submits two distinct RLN shares in epoch `42`, extracts the exact secret `a0` into a `128`-byte `SlashingReceipt` (`PMSL` magic), verifies `QuarantineRegistry::apply_verified_slashing_receipt` rejects corrupted FNV-1a checksums and forged `a0` values before quarantining the equivocating peer.
6. `F52` `fmea_52_gilbert_elliott_burst_loss_fec_recovery.rs`: checks `isqrt_u128(u128::MAX) == u64::MAX`, clean channel `R = 4` (`n = 68`), `30%` burst-loss parity in `[36, 64]`, adaptive EWMA parity growth, and systematic Cauchy GF(256) encode/decode recovery (`K = 64`).
7. `F53` `fmea_53_roofline_governor_300us_microbatch_enforced.rs`: verifies Q16.16 `RooflineTileSelector` rejects shared memory below `2,048` B, aligns tile selections within `[2,048, 16,384]` B, and splits `4,096 x 4,096 x 4,096` workloads into micro-batches strictly bounded by `per_batch_us <= 300` us.
8. `F54` `fmea_54_disagg_queue_drain_under_peer_quarantine.rs`: verifies `CreditBoundedDisaggQueue` credit conservation (`available + inflight == total`), prefill-to-decode handoff, mid-batch peer quarantine rerouting with credit reclamation, rejection of new tasks targeting quarantined peers, idempotent duplicate quarantine, and safe dead-letter drain when all peers are quarantined.

## Deployment Hardening and Browser Matrix

1. Multi-ASN Edge Relay (`deploy/2vps-multi-asn/`, `Hardware-Pending`): `Caddyfile` serves HTTP/1/2/3 with `COOP`, `COEP`, `CORP`, HSTS, strict CSP, and stripped `Server` header; `edge-rendezvous.service` locks down runtime with `DynamicUser=yes`, `NoNewPrivileges=yes`, `ProtectSystem=strict`, `MemoryDenyWriteExecute=yes`, `SystemCallFilter=@system-service`, and `UMask=0077`.
2. Four-browser Playwright matrix (`sim-chaos-fmea/browser-matrix/` and `tests/playwright_webgpu_matrix.ts` exporting `CANONICAL_WEBGPU_MATRIX`): `chromium_dawn_dcsctp.spec.ts`, `firefox_wgpu_sab_fallback.spec.ts`, `webkit_metal_safari_itp.spec.ts`, and `mobile_tbdr_thermal_throttle.spec.ts`. Dual-mode headless Playwright CI passes `5/5` (`--retries=0`); profiling on physical discrete and mobile GPU silicon remains `Hardware-Pending`.
