# Chaos FMEA 46 Scenarios and Security Threat Model

Author: Anonymous Author (Independent Systems Contributor).

Verification Categories: All `46` adversarial fault-injection scenarios (`F01..F46`) live under `sim-chaos-fmea/scenarios/` and execute deterministically under `cargo test --release -p sim-chaos-fmea` (`Structural Audit`). Cryptographic soundness margins and packet-loss failure probabilities are `Analytic Bound`. Physical bare-metal Dudect 1M runs, physical four-browser GPU tests (`CANONICAL_WEBGPU_MATRIX`), and multi-ASN VPS deployment tests remain `Hardware-Pending`.

## Adversary and Trust Threat Model

PlanetaryMesh assumes zero institutional trust across participating consumer browsers and relay operators:

1. Dishonest-majority MPC collusion: up to `t = n - 1` of `n in [3, 16]` browsers may collude, tamper with shares, or replay proofs; active Commit-then-Open SPDZ MACs over `Fp61Ext2` detect any single-bit forgery with probability `>= 1 - 2 / P61^2` and zeroize `Delta`.
2. Sybil, Eclipse, and free-rider attacks: mitigated by `256`-bit ML-DSA-bound Kademlia IDs, Argon2id 64 MiB PoW gating, ZK-RLN epoch double-signaling secret recovery plus DHT banlist quarantine, sleeper-cohort `25%` caps, and Tit-for-Tat compute debt caps (`TitForTatError::DebtCapExceeded`).
3. Network surveillance and downgrade attacks: mitigated by hybrid ML-KEM-768 plus X25519 key exchange, 3-hop Sphinx onion headers, fixed `1,088`-byte Loopix Poisson frames with cover traffic and trickle alarms, and GF(256) `0x11D` Cauchy multipath FEC (`K = 64, N = 128`).
4. Numerical poisoning and proof forgery: mitigated by deterministic integer/RNS/Q8.24 execution, bilinear Freivalds (`-101.9972` bits), LogUp (`-100.4262` bits), 4-ary HyperNova + WHIR 20-bit PoW (`<= 26,000` bytes), 16-ary LatticeFold+ Ajtai centered infinity-norm enforcement (`<= 1,664`), and two-level bisection dispute resolution.
5. Browser isolation and side-channel attacks: enforced by strict COOP (`same-origin`), COEP (`require-corp`), CORP (`same-origin`), CSP (`script-src 'self' 'wasm-unsafe-eval'`), non-extractable WebCrypto handles, `128`-byte SAB cache-line alignment, FNV-1a torn-write guards, and `verify_llvm_ct_secret_taint.py` constant-time SSA checking (`4` `.ll` files + `23` CT `.zig` files, `0` violations). Auxiliary public-CRT modules `dyadic_phi_rotate61.zig:29` and `garner_mrc_signed.zig:65` are outside the CT key-handling scan list and contain `@mod`.
6. Residual risks (`Hardware-Pending`): physical microarchitectural cache/power timing beyond software SSA checks, real GPU driver bugs across Chromium/Firefox/Safari/Mobile TBDR, and live BGP/ISP eclipse dynamics on multi-ASN VPS nodes.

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

## Deployment Hardening and Browser Matrix

1. Multi-ASN Edge Relay (`deploy/2vps-multi-asn/`, `Hardware-Pending`): `Caddyfile` serves HTTP/1/2/3 with `COOP`, `COEP`, `CORP`, HSTS, strict CSP, and stripped `Server` header; `edge-rendezvous.service` locks down runtime with `DynamicUser=yes`, `NoNewPrivileges=yes`, `ProtectSystem=strict`, `MemoryDenyWriteExecute=yes`, `SystemCallFilter=@system-service`, and `UMask=0077`.
2. Four-browser Playwright matrix (`sim-chaos-fmea/browser-matrix/` and `tests/playwright_webgpu_matrix.ts` exporting `CANONICAL_WEBGPU_MATRIX`, `Hardware-Pending`): `chromium_dawn_dcsctp.spec.ts`, `firefox_wgpu_sab_fallback.spec.ts`, `webkit_metal_safari_itp.spec.ts`, and `mobile_tbdr_thermal_throttle.spec.ts`.
