# PlanetaryMesh System Architecture Overview

## Executive Architectural Summary

PlanetaryMesh v1.0.0 is a zero-trust, post-quantum, browser-native distributed inference and cryptographic verification runtime engineered across a strictly acyclic `32`-crate Rust workspace with zero external crate dependencies, paired with freestanding Zig `0.15.2` cryptographic kernels, `46` WebGPU compute and render shaders, an MLIR `19.1.7` compiler pipeline, `132` core formal prover specifications plus `1` EasyCrypt game-hopping specification, and a lazy WebGPU Telemetry Cockpit.

Author: Anonymous Author (Independent Systems Contributor).

Verification categories: `Machine-Checked` (formal proofs across Coq, Lean 4, ProVerif, TLA+, Quint, Verus with Z3, Kani with CBMC, and EasyCrypt executed under `PM_STRICT_PROVERS=1` in CI), `Structural Audit` (deterministic repository checks, Rust unit and `46/46` Chaos FMEA suites, LLVM constant-time SSA taint analysis, Aeneas SHA-256 refinement ledger, and Python differential oracle), `Analytic Bound` (exact finite-field soundness, bandwidth/latency overlap inequalities, memory budgets, and Brotli-11 ceilings), and `Hardware-Pending` (bare-metal Dudect 1M timing runs, four-browser WebGPU GPU matrix runs, and multi-ASN VPS edge deployments).

## Acyclic 32 Crate Workspace Dependency Graph

Every Rust crate targets Edition 2024 (`rust-version = "1.90"`, `resolver = "3"`) with zero external dependencies verified by Kahn topological sorting in `scripts/verify_workspace_dag.py`. Core crates enforce `#![no_std]` with `extern crate alloc` and `#![forbid(unsafe_code)]`; narrowly scoped `unsafe` blocks are confined to the C-ABI boundary in `crates/pm-wasm-entry`.

1. Foundation, ABI, Numerics, and Telemetry (`pm-abi`, `pm-numerics`, `pm-tlsf-vram`, `pm-telemetry-lockfree`, `pm-profiler`, `pm-wgsl-jit`):
   - `pm-abi`: frozen `5,115,904`-byte SharedArrayBuffer layout (`CL0..CL24`, leaving `CL25..CL31` free at `896` bytes), SPSC control ring, Flight Recorder, Triple Render Planes, and `32`-byte IPv6-safe wire framing.
   - `pm-numerics`: RNS-4, RNS-5, and RNS-8 CRT arithmetic, Garner mixed-radix sign test, Minami-Ozaki iterative splitting, Q8.24 Remez approximations, and three-bin superaccumulator.
   - `pm-tlsf-vram`: deterministic O(1) two-level segregated fit VRAM allocator with `12.5%` copy-on-write ceiling.
   - `pm-telemetry-lockfree`, `pm-profiler`, and `pm-wgsl-jit`: wait-free CAS swap, SPSC shadow ring, deterministic cycle profiling, and runtime WGSL specialization validation.
2. Zero-Knowledge, Folding, and GPU Proving (`pm-zk-sumcheck`, `pm-recursive-ivc`, `pm-pcd-hypernova`, `pm-lattice-pcd`, `pm-webgpu-prover`, `pm-verify-adversarial`):
   - `pm-zk-sumcheck`: multilinear SumCheck, LogUp activation lookups (`-100.4262` bits), and two-sided bilinear Freivalds verification (`-101.9972` bits).
   - `pm-pcd-hypernova`: 4-ary HyperNova CCS folding (`NU_PCD = 10`, `N = 1024`, `DEG_CCS = 3`) coupled with 3-round geometric rate-shrinking WHIR and deduplicated BLAKE3 Merkle multi-proofs (`<= 26,000` B for `N = 1024`, `<= 19,500` B for `N = 256`).
   - `pm-lattice-pcd` and `pm-webgpu-prover`: 16-ary LatticeFold+ over `q = 3,329, n = 256` with `4 x 8` Ajtai module commitments, and two-limb `Fp61Ext2` GPU NTT, degree-4 SumCheck, and batched BLAKE3 Merkle kernels.
   - `pm-recursive-ivc` and `pm-verify-adversarial`: epoch IVC folding, two-level bisection dispute resolution, and sleeper-cohort defense.
3. Multiparty Computation, Post-Quantum Transport, and Privacy (`pm-mpc-rss`, `pm-mpc-pcg`, `pm-mpc-fss`, `pm-pq-onion`, `pm-pq-sig-mixnet`, `pm-rln-dht`, `pm-lora-pir-rag`):
   - `pm-mpc-rss` and `pm-mpc-pcg`: 3-party replicated secret sharing and dishonest-majority N-party MPC (`n in [3, 16]`, `t = n - 1`) via Dual-LPN PCG (`44,928` B seed expanding `840.21x` to `37,748,736` B) with Commit-then-Open SPDZ MACs over `Fp61Ext2`.
   - `pm-mpc-fss`: Function Secret Sharing with Distributed Comparison Functions (`DCF_DEPTH = 14`, domain `16,384`), dealerless silent OT, and 1-RTT nonlinear splines.
   - `pm-pq-onion` and `pm-pq-sig-mixnet`: hybrid ML-KEM-768 plus X25519 ratchet, 3-hop Sphinx onion routing (`40` MPC shares in `1,112` B), GF(256) `0x11D` Cauchy multipath FEC (`K = 64, N = 128`), ML-DSA-65, SLH-DSA-128s, and fixed `1,088`-byte Loopix Poisson mixnet frames.
   - `pm-rln-dht` and `pm-lora-pir-rag`: ZK-RLN epoch double-signaling slashing, `256`-bit PQ-Kademlia DHT (`k = 20, alpha = 3`), rank-16 federated LoRA MPC with Q8.24 L2 Byzantine clipping, and two-party OPFS DPF-PIR retrieval.
4. Inference, Compression, Storage, Consensus, and Scheduling (`pm-ternary-kv`, `pm-mla-latent`, `pm-eagle-disagg`, `pm-moe-router`, `pm-opfs-dag`, `pm-consensus-dag`, `pm-fec-transport`, `pm-overlay-p2p`, `pm-scheduler`):
   - `pm-ternary-kv`, `pm-mla-latent`, and `pm-eagle-disagg`: 1.58-bit 5-trit bijection (`3^5 = 243 < 256`), multiplication-free 81-entry LUT-4 GEMV, Q2/E8 PagedKV over TLSF blocks, fused 5-into-1 megakernel specializer, MLA Q2 latent KV (`28.44x`), 1-bit E8P codebook (`16x`), 2D Ring-Torus overlap, EAGLE-3 speculative tree (`M = 4, gamma = 6, 5.63x`), and disaggregated prefill/decode routing.
   - `pm-scheduler`: Ring Attention 100% overlap scheduling (`32` browsers x `4,096` tokens = `131,072` tokens), Multi-Draft Tree SpecDec (`M = 3, gamma = 5, 4.54x`), EWMA predictive pre-migration (`T_migrate < T_warn`), Streaming FedNova DiLoCo, and integer Tit-for-Tat compute accounting (`TFT_MAX_PEERS = 64`).
   - `pm-moe-router`, `pm-opfs-dag`, `pm-consensus-dag`, `pm-fec-transport`, and `pm-overlay-p2p`: sparse MoE routing, `280` KiB OPFS LRC `(8, 4, 2)` chunk DAG and PoSt challenges, DAG-BFT committee control plane, banded RLNC with coupled OLIA congestion control, and NAT traversal FSM.
5. Boundary, Edge, Simulation, and Benchmark Crates (`pm-wasm-entry`, `packages/edge-rendezvous`, `sim-chaos-fmea`, `bench`):
   - `pm-wasm-entry`: ThinLTO `wasm32-unknown-unknown` C-ABI facade exporting `67` `no_mangle` functions (`68` WASM exports including linear `memory`).
   - `packages/edge-rendezvous`, `sim-chaos-fmea`, and `bench`: Dual-STUN PQ rendezvous relay (`Hardware-Pending` VPS kit), `46`-scenario adversarial Chaos FMEA suite (`F01..F46`) with 100K-node topology harness, and microbenchmarks including `bench/dudect_baremetal_1m.c`.

## Runtime Budgets and Isolation Guarantees

1. Core Runtime Brotli-11 ceilings (`Analytic Bound`, enforced by `scripts/verify_brotli_budget_362kib.sh` and CI): `<= 370,688` bytes combined (`Core WASM <= 352,256` bytes + `TS Core Shim <= 18,432` bytes).
2. Lazy WebGPU Telemetry Cockpit Brotli-11 ceiling: `<= 49,152` bytes (and strictly `0` bytes loaded in headless or WebWorker execution modes).
3. GPU frame budget: 6-pass Cockpit telemetry pipeline is capped at `<= 300` us (`18 + 34 + 68 + 74 + 58 + 48 = 300` us = `1.8000%` at 60 Hz, `0` us when hidden) enforced by an N-2 non-stalling hardware `timestamp-query` PI governor (`A_{t+1} = clamp(floor(A_t * 270 / T_gpu), 1024, 16384)` when `T_gpu > 285` us).
4. Cross-origin isolation: all dev and production serving paths enforce COOP (`same-origin`), COEP (`require-corp`), and CORP (`same-origin`), paired with hardened systemd isolation under `deploy/2vps-multi-asn/`.