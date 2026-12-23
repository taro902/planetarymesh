# System Architecture and Frozen Binary ABI

Author: Anonymous Author (Independent Systems Contributor).

Verification Categories: The PlanetaryMesh v1.0.0 architecture comprises `32` acyclic Rust crates (`0` external crate dependencies), `46` WGSL shaders, `27` `.zig` plus `4` `.ll` Fiat-Crypto LLVM IR files totaling `31` files under `crypto-zig/` (`28` `.zig` repo-wide including root `build.zig`), `132` core formal prover files plus `1` EasyCrypt game-hopping specification, `67` WASM `no_mangle` C-ABI exports (`68` total including linear `memory`), `46` Chaos FMEA scenarios (`F01..F46`), and `19` canonical docs. Workspace acyclicity, source hygiene, docs style, and ABI partitioning are checked via `Structural Audit` scripts and `Machine-Checked` Lean 4 and Verus invariants (`PM_STRICT_PROVERS=1`). Physical multi-ASN VPS deployments, bare-metal Dudect 1M runs, and multi-browser GPU matrix runs are `Hardware-Pending`.

## Workspace Topology and Zero Dependency Discipline

PlanetaryMesh compiles as a single Cargo workspace (`edition = "2024"`, `rust-version = "1.90"`, `resolver = "3"`) containing exactly `32` crates with zero external crate dependencies. Core crates enforce `#![no_std]` with `extern crate alloc` and `#![forbid(unsafe_code)]`; narrowly scoped `unsafe` blocks exist exclusively at the C-ABI boundary in `crates/pm-wasm-entry`. Acyclicity and absence of external dependencies are checked via Kahn topological sorting in `scripts/verify_workspace_dag.py`.

1. Core Crates (`29` crates under `crates/`):
   - `pm-abi`: frozen `5,115,904`-byte SharedArrayBuffer memory map (`CL0..CL24`), SPSC ring, Flight Recorder, Triple Render Planes, and 256-bit IPv6-safe wire framing.
   - `pm-numerics`: RNS-4, RNS-5, and RNS-8 CRT arithmetic, Garner mixed-radix sign test, Minami-Ozaki iterative splitting, Q8.24 Remez nonlinear approximations, and three-bin superaccumulator.
   - `pm-tlsf-vram`: deterministic O(1) two-level segregated fit VRAM allocator with `12.5%` copy-on-write ceiling.
   - `pm-telemetry-lockfree`: wait-free CAS swap and lock-free SPSC shadow ring.
   - `pm-profiler`: deterministic cycle and phase telemetry profiling.
   - `pm-zk-sumcheck`: multilinear SumCheck, LogUp activation lookups, and two-sided bilinear Freivalds verification.
   - `pm-recursive-ivc`: epoch IVC folding and NTT utilities.
   - `pm-pcd-hypernova`: 4-ary HyperNova CCS folding (`NU_PCD = 10`, `N = 1024`, `DEG_CCS = 3`) coupled with 3-round WHIR rate-shrinking proofs.
   - `pm-lattice-pcd`: 16-ary LatticeFold+ over `q = 3329`, `n = 256`, Ajtai module commitment (`4 x 8` matrix, base-16 decomposition).
   - `pm-mpc-rss`: three-party replicated secret sharing over `Fp61` and `Fp61Ext2`.
   - `pm-mpc-pcg`: dishonest-majority N-party MPC (`n in [3, 16]`, `t = n - 1`) via Dual-LPN Pseudorandom Correlation Generator.
   - `pm-mpc-fss`: Function Secret Sharing with Distributed Comparison Functions (`DCF_DEPTH = 14`, domain `16,384`), dealerless silent OT, and 1-RTT nonlinear splines.
   - `pm-ternary-kv`: 1.58-bit BitNet 5-trit bijection (`3^5 = 243 < 256`), 81-entry LUT-4 GEMV, Q2/E8 PagedKV over TLSF blocks, Subgroups dual-path specializer, and fused megakernel specializer.
   - `pm-mla-latent`: MLA Q2 latent KV compressor (`512` latent + `64` RoPE values = `576`, `144` bytes per token-layer), 1-bit E8P codebook (`256` entries, `8` weights per code), and 2D Ring-Torus overlap planner.
   - `pm-eagle-disagg`: EAGLE-3 tree speculative verifier (`M = 4`, `gamma = 6`, target `5.63x`) and disaggregated prefill/decode KV handoff router.
   - `pm-webgpu-prover`: 32-bit two-limb `Fp61` and `Fp61Ext2` arithmetic for GPU NTT, SumCheck degree-4 folding, and batched BLAKE3 Merkle trees.
   - `pm-pq-onion`: hybrid ML-KEM-768 plus X25519 ratchet, 3-hop Sphinx onion routing, and GF(256) `0x11D` Cauchy multipath FEC (`K = 64, N = 128`).
   - `pm-pq-sig-mixnet`: ML-DSA-65 (`q = 8,380,417`), SLH-DSA-128s (`n = 16, h = 63, d = 7`), and Loopix Poisson mixnet delay scheduling.
   - `pm-rln-dht`: ZK-RLN epoch nullifier double-signaling slashing and 256-bit Kademlia table (`k = 20, alpha = 3`).
   - `pm-lora-pir-rag`: rank-16 federated LoRA MPC adapter with Q8.24 L2 Byzantine clipping and two-party OPFS DPF-PIR retrieval.
   - `pm-moe-router`: sparse MoE expert routing with capacity conservation.
   - `pm-opfs-dag`: `280` KiB dual-aligned OPFS chunk DAG with LRC `(8, 4, 2)` erasure coding and PoSt challenges.
   - `pm-consensus-dag`: DAG-BFT committee control plane.
   - `pm-fec-transport`: banded RLNC over GF(256) with coupled OLIA congestion control.
   - `pm-overlay-p2p`: NAT traversal FSM and overlay routing.
   - `pm-scheduler`: Ring Attention 100% overlap scheduler, Tree SpecDec, EWMA predictive pre-migration, Streaming FedNova DiLoCo, and integer `tit_for_tat_accounting` ledger (`TFT_MAX_PEERS = 64`, no floats, no heap alloc).
   - `pm-verify-adversarial`: two-level bisection dispute game and sleeper-cohort defense.
   - `pm-wgsl-jit`: runtime WGSL validation and specialization support.
   - `pm-wasm-entry`: ThinLTO `wasm32-unknown-unknown` C-ABI facade exporting `67` `no_mangle` functions (`68` total WASM exports including linear `memory`).
2. Edge, Simulation, and Benchmark Crates (`3` crates outside `crates/`):
   - `packages/edge-rendezvous`: Dual-STUN PQ rendezvous relay (`Hardware-Pending` systemd deployment kit).
   - `sim-chaos-fmea`: adversarial network emulator, deterministic clock injector, 100K-node topology harness, and `46` FMEA integration scenarios (`F01..F46`).
   - `bench`: microbenchmarks for Freivalds auditing, GF(256) SIMD, SAB false sharing, and bare-metal Dudect 1M (`bench/dudect_baremetal_1m.c`).

## Frozen SharedArrayBuffer Memory Map

The total SAB allocation is locked at exactly `5,115,904` bytes (`1,249` pages of `4,096` bytes, `1,278,976` `i32` words). Every telemetry line is `128`-byte aligned (`32` `i32` words) to prevent false sharing across CPU cache lines.

1. Control Page (bytes `0..=4,095`, `4,096` bytes, `32` cache lines):
   - `CL0..CL4` (bytes `0..=639`, words `0..=159`, magic `0x504D5342`): core control, plane state word, SPSC pointers, Flight Recorder head and wrap count, histogram summary control.
   - `CL5..CL8` (bytes `640..=1,151`, words `160..=287`, magic `0x504D4532`, feature mask `FEAT_ALL_EXT_CL5_CL8`): extended transport, verification, and scheduling telemetry (`crates/pm-abi/src/sab_ext_cl5_cl8.rs`).
   - `CL9..CL12` (bytes `1,152..=1,663`, words `288..=415`, magic `0x504D4533`): indirect queue, MoE, RSS-MPC, and LRC control words (`crates/pm-abi/src/sab_ext_cl9_cl12.rs`).
   - `CL13` (bytes `1,664..=1,791`, words `416..=447`, magic `0x504D4534`): Dual-LPN PCG-MPC and SPDZ telemetry.
   - `CL14` (bytes `1,792..=1,919`, words `448..=479`, magic `0x504D484E`): 4-ary HyperNova CCS and WHIR PCD telemetry.
   - `CL15` (bytes `1,920..=2,047`, words `480..=511`, magic `0x504D544B`): ternary LUT-4, PagedKV 128K, and Subgroups telemetry.
   - `CL16` (bytes `2,048..=2,175`, words `512..=543`, magic `0x504D5051`): ML-KEM-768, Sphinx onion, and joint FEC telemetry.
   - `CL17` (bytes `2,176..=2,303`, words `544..=575`, magic `0x504D4D4C`, `PMML`): MLA Q2 latent KV, E8P 1-bit codec, and 2D Ring-Torus telemetry.
   - `CL18` (bytes `2,304..=2,431`, words `576..=607`, magic `0x504D4750`, `PMGP`): WebGPU NTT, SumCheck degree-4, and batched BLAKE3 Merkle prover telemetry.
   - `CL19` (bytes `2,432..=2,559`, words `608..=639`, magic `0x504D4547`, `PMEG`): EAGLE-3 tree speculative decoding and disaggregated prefill/decode router telemetry.
   - `CL20` (bytes `2,560..=2,687`, words `640..=671`, magic `0x504D4653`, `PMFS`): MPC-FSS DCF, 1-RTT splines, and dealerless silent OT telemetry.
   - `CL21` (bytes `2,688..=2,815`, words `672..=703`, magic `0x504D4453`, `PMDS`): ML-DSA-65, SLH-DSA-128s, and Loopix Poisson mixnet telemetry.
   - `CL22` (bytes `2,816..=2,943`, words `704..=735`, magic `0x504D524C`, `PMRL`): PQ-Kademlia DHT and ZK-RLN slashing telemetry.
   - `CL23` (bytes `2,944..=3,071`, words `736..=767`, magic `0x504D4C46`, `PMLF`): fused megakernel and 16-ary LatticeFold+ Ajtai PCD telemetry.
   - `CL24` (bytes `3,072..=3,199`, words `768..=799`, magic `0x504D4C50`, `PMLP`): federated LoRA MPC adapter and OPFS DPF-PIR RAG telemetry.
   - `CL25..CL31` (bytes `3,200..=4,095`, words `800..=1,023`): `896` bytes (`7` full cache lines) preserved free for future extensions.
2. `CL17..CL24` Integrity Record Format (`SabCl17To24Line` in `crates/pm-abi/src/sab_ext_cl17_cl24.rs`):
   - `word[0]`: unique magic identifier.
   - `word[1]`: schema version locked to `1`.
   - `words[2..22]`: `20` payload telemetry words.
   - `word[22]`: little-endian FNV-1a 32-bit checksum over `words[0..22]` (offset basis `0x811C9DC5`, prime `0x01000193`).
   - `words[23..32]`: zero-initialized padding.
   - `packages/ui-cockpit/src/sab_cl17_cl24_reader.ts` performs zero-allocation `Atomics.load` reads and marks a snapshot `valid` only when magic, version, and FNV-1a checksum all match.
3. Ring Buffers and Triple Render Planes:
   - SPSC control ring: bytes `4,096..=135,167` (`131,072` bytes).
   - Time-Travel Flight Recorder: bytes `135,168..=1,183,743` (`1,048,576` bytes = `16,384` frames x `64` bytes = `273.07` s at 60 Hz), consumed by `flight_recorder_scrubber.ts` and `forensic_replay_engine.ts`.
   - Triple Render Planes 0, 1, and 2: byte offsets `1,183,744`, `2,494,464`, and `3,805,184` (`1,310,720` bytes each).
   - Partition closure (`Machine-Checked` in `GlobalAbiAndBudgetInvariants.lean`): `4,096 + 131,072 + 1,048,576 + 3 * 1,310,720 = 5,115,904` bytes.

## IPv6-Safe Wire Framing and Multiplexing

Every transport frame consists of a `32`-byte big-endian authenticated header followed by at most `1,120` payload bytes (`32 + 1,120 = 1,152` bytes), staying strictly below the `1,280`-byte IPv6 minimum MTU without fragmentation.

1. Consensus and Proof Channel (`kind = 10`):
   - `0x01`: SumCheck proofs.
   - `0x02`: Recursive epoch IVC proofs.
   - `0x03`: OPFS Proof-of-Spacetime audits.
   - `0x04`: 4-ary HyperNova CCS and WHIR PCD chunks (`<= 26,000` bytes for `N = 1024`, `<= 19,500` bytes for `N = 256`).
   - `0x05`: 16-ary LatticeFold+ Ajtai PCD chunks (`pm-lattice-pcd`).
   - `0x06`: ZK-RLN nullifier and PQ-Kademlia DHT frames (`pm-rln-dht`).
2. Extension, MPC, and PQ Transport Channel (`kind = 14`):
   - `0x01`: Speculative decoding frames.
   - `0x02`: Sparse MoE routing frames.
   - `0x03`: Three-party RSS-MPC frames.
   - `0x04`: Dual-LPN PCG-MPC frames (`41` chunks carrying `44,928`-byte seed).
   - `0x05`: Ring Attention KV handoff and predictive pre-migration frames.
   - `0x06`: ML-KEM-768 handshake and 3-hop Sphinx onion frames (`1,112` bytes each).
   - `0x07`: MLA Q2 latent Ring-Torus overlap frames (`pm-mla-latent`).
   - `0x08`: MPC-FSS DCF and dealerless silent OT frames (`pm-mpc-fss`).
   - `0x09`: ML-DSA-65, SLH-DSA-128s, and fixed `1,088`-byte Loopix mixnet frames (`pm-pq-sig-mixnet`: `32` header + `32` cell header + `1,024` body).
   - `0x0A`: Federated LoRA MPC and OPFS DPF-PIR frames (`pm-lora-pir-rag`).

## WASM Export Surface and Tit-for-Tat Accounting

1. ThinLTO `pm-wasm-entry` exposes `67` `no_mangle` C-ABI functions (`68` WASM exports including linear `memory`): `24` core runtime/worker exports (`lib.rs`, `worker_codec_crypto_entry.rs`, `worker_compute_entry.rs`, `worker_network_entry.rs`, `worker_render_entry.rs`), `10` in `zk_and_transport_exports.rs`, `8` in `mpc_and_routing_exports.rs`, `9` in `inference_and_pcd_exports.rs`, and `16` in `protocol_and_accounting_exports.rs`. All pointer-taking exports verify non-null pointers and explicit byte or word bounds before entering scoped `unsafe` blocks.
2. Tit-for-Tat Compute Accounting (`crates/pm-scheduler/src/tit_for_tat_accounting.rs`): tracks up to `TFT_MAX_PEERS = 64` peers in fixed `no_std` storage with integer-only arithmetic. Every verified work unit is partitioned deterministically into debt repayment, credit balance up to `max_credit_window`, and overflow `total_credits_capped`, preserving exact conservation: `sum(credit_balance) + total_credits_redeemed + total_credits_decayed + total_debt_repaid_from_work + total_credits_capped == total_credits_issued == total_verified_work_units`. Requests exceeding `max_debt_cap` increment `throttled_requests` and fail closed with `TitForTatError::DebtCapExceeded`.
3. Runtime Bundle Ceilings (`Analytic Bound`, enforced by CI Brotli-11 gates): Core WASM `<= 352,256` bytes, TS Core Shim `<= 18,432` bytes, Core Combined `<= 370,688` bytes, and Lazy WebGPU Telemetry Cockpit `<= 49,152` bytes (`0` bytes loaded in headless or worker mode).
