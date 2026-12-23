# PlanetaryMesh

Decentralized, zero-trust post-quantum LLM inference runtime targeting consumer web browsers (`v1.0.0`).

PlanetaryMesh coordinates untrusted browser nodes over WebGPU, WebAssembly SIMD/atomics, WebRTC DataChannels, WebTransport over HTTP/3, and the Origin Private File System (OPFS). Every matrix multiply, nonlinear layer, consensus transition, proof chunk, and storage challenge is bound to deterministic integer/RNS/Q8.24 arithmetic, verifiable algebraic proofs, and strict local memory and wire ceilings.

## Architecture and Design Goals

- Zero institutional trust: execution correctness, prompt/weight confidentiality, and storage retention rely on algebraic verification, multi-party computation (MPC), and formal specifications rather than operator reputation.
- Deterministic numerics: RNS-4, RNS-5, and RNS-8 CRT arithmetic, Garner mixed-radix sign testing, Minami-Ozaki iterative splitting, Q8.24 Remez nonlinear approximations, and three-bin superaccumulation eliminate cross-GPU floating-point drift.
- Post-quantum transport and privacy: hybrid ML-KEM-768 + X25519 key exchange, 3-hop Sphinx onion headers, ML-DSA-65 and SLH-DSA-128s signatures, fixed 1,088-byte Loopix Poisson mixnet frames, and GF(256) `0x11D` Cauchy multipath FEC (`K = 64`, `N = 128`).
- Minimal client footprint: the core runtime stays within a 370,688-byte (362 KiB) Brotli-11 ceiling, and the optional WebGPU telemetry cockpit is lazy-loaded under a separate 49,152-byte (48 KiB) ceiling with 0 bytes loaded in headless/worker mode.
- Strict device safety and anonymity: local VRAM, thermal, bandwidth, and OPFS quota caps enforce bounded execution with zero analytics, zero tracking identifiers, and zero third-party CDNs.

## Workspace Topology

The Cargo workspace uses `edition = "2024"`, `rust-version = "1.90"`, and `resolver = "3"`, containing exactly `32` acyclic crates with zero external crate dependencies. All `29` library/entry crates under `crates/` compile with `#![no_std]` and `extern crate alloc`. Fifteen core protocol crates enforce `#![forbid(unsafe_code)]`; across `crates/`, `unsafe` blocks appear only at the C-ABI boundary in `pm-wasm-entry` and the single pointer-to-reference helper `control_page_from_ptr` in `crates/pm-abi/src/sab_memory_map.rs` (excluding formal `proofs/` specs).

### Rust Crates (32 Total)

| Layer | Crates | Responsibility |
| :--- | :--- | :--- |
| ABI, Memory, Telemetry | `pm-abi`, `pm-tlsf-vram`, `pm-telemetry-lockfree`, `pm-profiler` | Frozen `5,115,904`-byte SAB layout (`CL0..CL31`), IPv6-safe `1,152`-byte wire framing, O(1) TLSF VRAM allocator (`12.5%` CoW ceiling), lock-free SPSC shadow ring and wait-free CAS swap, deterministic profiling |
| Numerics & Compiler Runtime | `pm-numerics`, `pm-wgsl-jit`, `pm-ternary-kv`, `pm-mla-latent`, `pm-eagle-disagg`, `pm-moe-router` | RNS-4/5/8 CRT, Garner MRC, Minami-Ozaki splitting, Q8.24 Remez, WGSL specialization, 5-trit BitNet (`3^5 = 243`) and LUT-4 GEMV, MLA Q2 latent KV (`144` B/token-layer) and E8P 1-bit codec, EAGLE-3 tree speculative verifier, sparse MoE routing |
| Verifiability & Folding | `pm-zk-sumcheck`, `pm-recursive-ivc`, `pm-pcd-hypernova`, `pm-lattice-pcd`, `pm-webgpu-prover`, `pm-verify-adversarial` | Multilinear SumCheck, LogUp, two-sided bilinear Freivalds, epoch IVC folding, 4-ary HyperNova CCS + WHIR PCD, 16-ary LatticeFold+ Ajtai PCD (`q = 3329`, `n = 256`), two-limb `Fp61`/`Fp61Ext2` GPU prover, two-level bisection dispute game |
| MPC & Post-Quantum Crypto | `pm-mpc-rss`, `pm-mpc-pcg`, `pm-mpc-fss`, `pm-pq-onion`, `pm-pq-sig-mixnet`, `pm-lora-pir-rag` | 3-party RSS-MPC, dishonest-majority `n`-party Dual-LPN PCG-MPC (`n in [3, 16]`, `t = n - 1`), DCF/DPF Function Secret Sharing and silent OT, hybrid ML-KEM-768 + X25519 Sphinx onion routing, ML-DSA-65/SLH-DSA-128s + Loopix mixnet, rank-16 federated LoRA MPC and OPFS DPF-PIR RAG |
| Consensus, Transport, Storage | `pm-consensus-dag`, `pm-fec-transport`, `pm-overlay-p2p`, `pm-opfs-dag`, `pm-rln-dht`, `pm-scheduler` | DAG-BFT committee control plane, GF(256) banded RLNC + coupled OLIA, NAT traversal FSM, `280` KiB OPFS chunk DAG with LRC `(8, 4, 2)` and PoSt, ZK-RLN nullifier slashing and 256-bit Kademlia DHT, Ring Attention overlap, pre-migration, Streaming FedNova DiLoCo, and integer-only `tit_for_tat_accounting` (`TFT_MAX_PEERS = 64`) |
| WASM Boundary | `pm-wasm-entry` | ThinLTO `wasm32-unknown-unknown` C-ABI facade exporting `67` `#[unsafe(no_mangle)]` functions (`68` WASM exports including `memory`) |
| Edge, Simulation, Benchmarks | `packages/edge-rendezvous`, `sim-chaos-fmea`, `bench` | Dual-STUN PQ rendezvous relay, `46` Chaos FMEA fault-injection scenarios and 100K-node topology harness, microbenchmarks including `bench/dudect_baremetal_1m.c` |

### Polyglot Components

- Cryptography (`crypto-zig/`): freestanding Zig `0.15.2` implementation comprising `27` `.zig` files and `4` Fiat-Crypto LLVM IR `.ll` files (`31` source files under `crypto-zig/`, alongside `build.zig.zon`).
- Shaders (`46` `.wgsl` files): `39` compute/verify/calibration/visualization shaders under `compiler/uber-kernels/` and `7` cockpit rendering shaders under `packages/ui-cockpit/shaders/` (including `pass_07_hyperbolic_mesh_10k.wgsl`).
- Compiler pipeline (`compiler/pm-gir-mlir/`): MLIR `19.1.7` `pm-gir` dialect with TableGen IR definitions, deadlock and dependent-shape validators, polyhedral 3-level tiling, XOR swizzle, Minami-Ozaki and RNS-8 CRT lowering, blocked ELLPACK sparse pass, `FuseMegakernelPass`, `EGraphPolyhedralSynthesis`, `WgslEmitter`, `WasmTraceVmEmitter`, and `TranslationEquivalenceChecker`. (Note: `flake.nix` provides `llvmPackages_20` in the Nix devShell.)
- Interface definitions (`wit/`): 7 WIT interface files (`compute-orchestrator.wit`, `crypto-verifier.wit`, `network-transport.wit`, `opfs-storage.wit`, `sab-layout.wit`, `telemetry-bridge.wit`, `world.wit`).
- Browser packages (`packages/`): TypeScript zero-copy shim (`packages/browser-shim`, `@planetarymesh/browser-shim`) and lazy WebGPU telemetry cockpit (`packages/ui-cockpit`, `@planetarymesh/ui-cockpit`). Only `packages/browser-shim` is listed in `pnpm-workspace.yaml`; `packages/ui-cockpit` is typechecked directly with `tsc --noEmit`.
- Deployment kits (`deploy/2vps-multi-asn/`): hardened `Caddyfile` (`COOP`/`COEP`/`CORP`, HSTS, strict CSP) and `edge-rendezvous.service` systemd unit.
- Documentation (`docs/`): exactly `19` canonical markdown files covering `docs/about/` (`1`), `docs/engineering/` (`12`), and `docs/guides/` (`6` languages: `de`, `en`, `es`, `id`, `ja`, `zh`).

## Frozen Binary ABI

### SharedArrayBuffer Layout (`5,115,904` Bytes)

Total allocation is locked to `5,115,904` bytes (`1,249` pages of `4,096` bytes, `1,278,976` `i32` words). Control-page telemetry lines are `128`-byte aligned (`32` `i32` words) to eliminate cache-line false sharing.

| Region | Byte Range | Size (B) | Magic / Structure |
| :--- | :--- | :--- | :--- |
| `CL0..CL4` | `0..639` | `640` | `0x504D5342` (`PMSB`), plane state word, SPSC head/tail, Flight Recorder pointers, histogram control |
| `CL5..CL8` | `640..1,151` | `512` | `0x504D4532` (`PME2`), extended runtime telemetry |
| `CL9..CL12` | `1,152..1,663` | `512` | `0x504D4533` (`PME3`), MPC/IVC/MoE/indirect queue control |
| `CL13` | `1,664..1,791` | `128` | `0x504D4534` (`PME4`), Dual-LPN PCG-MPC and SPDZ |
| `CL14` | `1,792..1,919` | `128` | `0x504D484E` (`PMHN`), 4-ary HyperNova CCS and WHIR PCD |
| `CL15` | `1,920..2,047` | `128` | `0x504D544B` (`PMTK`), ternary LUT-4, PagedKV, Subgroups |
| `CL16` | `2,048..2,175` | `128` | `0x504D5051` (`PMPQ`), ML-KEM-768, Sphinx onion, multipath FEC |
| `CL17` | `2,176..2,303` | `128` | `0x504D4D4C` (`PMML`), MLA Q2 latent KV, E8P, 2D Ring-Torus |
| `CL18` | `2,304..2,431` | `128` | `0x504D4750` (`PMGP`), WebGPU NTT, SumCheck deg-4, BLAKE3 Merkle |
| `CL19` | `2,432..2,559` | `128` | `0x504D4547` (`PMEG`), EAGLE-3 tree speculative decode and disaggregated KV |
| `CL20` | `2,560..2,687` | `128` | `0x504D4653` (`PMFS`), MPC-FSS DCF, 1-RTT splines, silent OT |
| `CL21` | `2,688..2,815` | `128` | `0x504D4453` (`PMDS`), ML-DSA-65, SLH-DSA-128s, Loopix mixnet |
| `CL22` | `2,816..2,943` | `128` | `0x504D524C` (`PMRL`), PQ-Kademlia DHT and ZK-RLN slashing |
| `CL23` | `2,944..3,071` | `128` | `0x504D4C46` (`PMLF`), fused megakernel and 16-ary LatticeFold+ Ajtai PCD |
| `CL24` | `3,072..3,199` | `128` | `0x504D4C50` (`PMLP`), federated LoRA MPC and OPFS DPF-PIR RAG |
| `CL25..CL31` | `3,200..4,095` | `896` | `7` cache lines reserved free for future ABI extensions |
| SPSC Control Ring | `4,096..135,167` | `131,072` | `4,096` slots x `32` bytes |
| Flight Recorder | `135,168..1,183,743` | `1,048,576` | `16,384` frames x `64` bytes (`273.07` s at 60 Hz) |
| Render Plane 0 | `1,183,744..2,494,463` | `1,310,720` | `65,536` nodes x `16` B + `16,384` arcs x `16` B |
| Render Plane 1 | `2,494,464..3,805,183` | `1,310,720` | Triple-buffered render plane |
| Render Plane 2 | `3,805,184..5,115,903` | `1,310,720` | Triple-buffered render plane |

Each line in `CL17..CL24` (`SabCl17To24Line` in `crates/pm-abi/src/sab_ext_cl17_cl24.rs`) stores `magic` (`word[0]`), schema version `1` (`word[1]`), `20` payload words (`words[2..22]`), a little-endian FNV-1a 32-bit checksum over `words[0..22]` (`word[22]`, basis `0x811C9DC5`, prime `0x01000193`), and zero-padded `words[23..32]`. `packages/ui-cockpit/src/sab_cl17_cl24_reader.ts` reads via `Atomics.load` and rejects torn snapshots whenever magic, version, or checksum fails.

### Wire Framing, WASM Surface, and Bundle Ceilings

- Wire framing (`crates/pm-abi/src/wire_header_256bit.rs`): `32`-byte big-endian authenticated header + `<= 1,120`-byte payload = `<= 1,152` bytes per packet (`128` bytes strictly below the `1,280`-byte IPv6 minimum MTU to avoid fragmentation).
- WASM exports (`crates/pm-wasm-entry/src/`): `67` `#[unsafe(no_mangle)]` C-ABI functions (`68` total exports including linear `memory`), across `lib.rs` (`5`), `worker_compute_entry.rs` (`5`), `worker_codec_crypto_entry.rs` (`5`), `worker_network_entry.rs` (`4`), `worker_render_entry.rs` (`5`), `zk_and_transport_exports.rs` (`10`), `mpc_and_routing_exports.rs` (`8`), `inference_and_pcd_exports.rs` (`9`), and `protocol_and_accounting_exports.rs` (`16`).
- Brotli-11 size ceilings (`scripts/verify_brotli_budget_362kib.sh`):

| Artifact | Ceiling (B) | Notes |
| :--- | :--- | :--- |
| Core WASM (`planetarymesh_runtime.wasm`) | `<= 352,256` | `344` KiB ThinLTO `wasm32-unknown-unknown` |
| TypeScript Core Shim | `<= 18,432` | `18` KiB `@planetarymesh/browser-shim` JS |
| Core Combined | `<= 370,688` | `362` KiB hard gate |
| Lazy WebGPU UI Cockpit | `<= 49,152` | `48` KiB optional telemetry bundle (`0` B headless) |

## Formal Verification Matrix

The repository tracks `132` core formal verification files across `7` tools, plus `1` standalone EasyCrypt game-hopping specification (`specs/easycrypt/DualLpnPcgAndDpfInd.ec`):

| Tool | Files | Location | Primary Scope |
| :--- | :--- | :--- | :--- |
| Coq | `15` | `specs/coq/*.v` | Finite fields (`Fp61`, `Fp61Ext2`, `GF(256)`), Curve25519 CT, ML-KEM-768/ML-DSA-65 NTT, Ristretto255 ECVRF/FROST, RSS-MPC, Dual-LPN PCG, FSS DCF, Ajtai homomorphism, extraction |
| Lean 4 | `31` | `specs/lean4/PlanetaryMesh/**/*.lean` (excl. `lakefile.lean`) | RNS-8 CRT, Garner MRC, Minami-Ozaki, Q8.24 Remez, 3-bin superaccumulator, SumCheck, LogUp, Freivalds, FRI, WHIR, LatticeFold+, EAGLE-3, global ABI and budget invariants |
| ProVerif | `15` | `specs/proverif/*.pv` | Hybrid X25519+ML-KEM-768 handshake, Sphinx onion unlinkability, Loopix timing unlinkability, 0-RTT anti-replay, RSS/dishonest-majority secrecy, PIR-RAG privacy, ZK-RLN slashing, FROST, RLNC MAC |
| TLA+ | `15` | `specs/tla/*.tla` | DAG-BFT and committee control plane, DEFCON breaker, bisection game, multi-tab WebLock election, NAT FSM, OPFS PoSt, disaggregated pool safety, tit-for-tat accounting, end-to-end mesh liveness |
| Quint | `12` | `specs/quint/*.qnt` | 6-round bisection liveness, `12.5%` CoW VRAM cap, 4-tier watermarks, LRC `(8,4,2)` repair, MoE churn failover, PQ-Kademlia Sybil cap, sleeper `25%` cap, tit-for-tat conservation, ZBH pipeline |
| Verus + Z3 | `21` | `crates/*/proofs/verus_*.rs` | SAB race freedom (`CL0..CL24`), TLSF non-overlap, SPSC shadow ring, wait-free CAS swap, NAT FSM deadlock freedom, DCF interval sum, LoRA/PIR bounds, zero-spec-gap refinement |
| Kani + CBMC | `23` | `crates/*/proofs/kani_*.rs` | Bounded model checking across `pm-abi`, `pm-fec-transport`, `pm-lattice-pcd`, `pm-mla-latent`, `pm-mpc-*`, `pm-numerics`, `pm-opfs-dag`, `pm-pcd-hypernova`, `pm-rln-dht`, `pm-scheduler`, `pm-tlsf-vram`, `pm-verify-adversarial`, `pm-webgpu-prover`, `pm-wgsl-jit`, `pm-zk-sumcheck` |
| EasyCrypt | `1` | `specs/easycrypt/DualLpnPcgAndDpfInd.ec` | Game-hopping indistinguishability specification for Dual-LPN PCG and DPF (tracked separately from the `132` core total) |

## Chaos FMEA and Security Verification

- Chaos FMEA suite (`sim-chaos-fmea`): `46` integration test targets in `sim-chaos-fmea/scenarios/` covering numerical outliers, TDR/bank conflicts, 50% partitions and 100K flash crowds, clock skew, RLNC pollution, CoW OOM, thermal hedge storms, Freivalds collusion, 6-round bisection griefing, Sybil eclipse, 33% DAG-BFT equivocation, 0-RTT handoff, LogUp backdoors, OPFS triple erasure and PoSt timeout, MPC RSS/PCG/FSS forgery, WHIR/IVC/SumCheck/LatticeFold+ forgery, ML-KEM downgrade, Loopix replay, ZK-RLN double-signal slashing, megakernel shmem overflow, LoRA Byzantine clipping, PIR OOB privacy padding, CT/refinement lockdown, tit-for-tat debt exhaustion, `CL17..CL24` torn-write guards, and cascade forensic replay.
- Constant-time SSA taint audit (`scripts/verify_llvm_ct_secret_taint.py`): scans `4` Fiat-Crypto `.ll` files (`10` LLVM functions) for secret-tainted branches, switches, GEP indices, and variable-time division/remainder instructions, and scans `23` CT `.zig` files for variable-time division/remainder builtins outside `test` blocks (`0` violations). Auxiliary public-CRT modules `crypto-zig/src/fields/dyadic_phi_rotate61.zig` and `crypto-zig/src/fields/garner_mrc_signed.zig` intentionally operate on public moduli and use `@mod` outside the CT key-handling scan list.
- Refinement SHA-256 manifest (`scripts/verify_aeneas_refinement_manifest.py`): verifies `7` core crates (`pm-abi`, `pm-numerics`, `pm-zk-sumcheck`, `pm-mpc-fss`, `pm-lattice-pcd`, `pm-lora-pir-rag`, `pm-scheduler`) across `28` unique Rust source and formal specification files with deterministic SHA-256 hashing and path-traversal checks.
- Differential 0-bit oracle (`scripts/verify_differential_oracle.py`): checks exact parity across RNS-4/5/8 CRT reconstruction, 5-trit bijection and 81-entry LUT-4 dot products, Q8.24 Sinkhorn normalization and Tree SpecDec (`454` = `4.54x`), `Fp61Ext2` WHIR coset folding, and ML-KEM-768 Barrett/Montgomery/CT-compress arithmetic.

See [SECURITY.md](SECURITY.md) for the threat model, non-goals, and anonymous reporting policy.

## Reproducible Local Build and Audit Commands

Source hygiene enforces a strict zero-comment policy across code, shaders, scripts (except line-1 shebangs in `.sh`), and formal specs, plus pure ASCII and LF line endings.

Core checks (standard Rust/Python/C/Node toolchain):

```bash
python3 scripts/verify_workspace_dag.py
python3 scripts/verify_source_hygiene.py
python3 scripts/verify_docs_style.py
python3 scripts/verify_llvm_ct_secret_taint.py
python3 scripts/verify_aeneas_refinement_manifest.py
python3 scripts/verify_differential_oracle.py
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --release -p sim-chaos-fmea --no-fail-fast
pnpm run typecheck
pnpm run build:shim
(cd packages/ui-cockpit && npx tsc --noEmit && npx tsc)
cc -O2 -std=c11 -Wall -Wextra -Werror bench/dudect_baremetal_1m.c -lm
```

Unified audit runner (skips uninstalled optional provers by default; set `PM_STRICT_PROVERS=1` to fail on any missing binary):

```bash
bash scripts/run_full_audit.sh
PM_STRICT_PROVERS=1 bash scripts/run_full_audit.sh
```

CI workflows under `.github/workflows/`:

- `polyglot-thinlto-size-gate.yml`: `rust-zig-ts-thinlto-gate` (Zig `0.15.2`, ThinLTO WASM, Brotli-11 362 KiB gate).
- `formal-proofs-tla-lean-coq-verus.yml`: `coq-fiat-extraction`, `lean4-translation-validation`, `tla-quint-proverif`, `kani-and-verus-rust`.
- `chaos-fmea-browser-matrix.yml`: `rust-fmea-12-scenarios`, `playwright-4browser-matrix`.

## Verification Scope and Hardware Caveats

Claims in this repository are separated into four epistemic categories:

| Category | Meaning | Covered Artifacts |
| :--- | :--- | :--- |
| Machine-Checked | Verified by compiler, solver, or proof checker when toolchain binaries are present | Rust `cargo clippy` / `cargo test` / `sim-chaos-fmea` (`46` scenarios), C11 `dudect_baremetal_1m.c` compilation, TypeScript `tsc --noEmit`; external provers/tools when installed or run in CI: Coq (`15`), Lean 4 (`31`), ProVerif (`15`), TLA+ (`15`), Quint (`12`), Verus (`21`), Kani (`23`), EasyCrypt (`1`), Zig (`0.15.2`), Naga (`46` `.wgsl`) |
| Structural Audit | Verified statically by deterministic repository scripts without invoking external theorem provers | `verify_workspace_dag.py` (`32`-crate acyclic zero-dep DAG and inventory counts), `verify_source_hygiene.py`, `verify_docs_style.py` (`19` canonical docs), `verify_llvm_ct_secret_taint.py` (`4` `.ll` + `23` CT `.zig`, `0` violations), `verify_aeneas_refinement_manifest.py` (`7` crates / `28` unique files), `verify_differential_oracle.py` |
| Analytic Bound | Closed-form mathematical/protocol bounds documented in specs and checked algebraically | Freivalds/LogUp soundness exponents, IPv6 `1,152`-byte MTU headroom, HyperNova/WHIR proof-size envelopes, Tit-for-Tat integer conservation, Tree SpecDec `4.54x` baseline ratio |
| Hardware-Pending | Requires physical hardware, real browser GPUs, or multi-ASN internet infrastructure not exercised in headless runs | Bare-metal CPU Dudect `N = 1,000,000` timing execution (`bench/dudect_baremetal_1m.c`, `|t| < 4.5`), physical 4-browser WebGPU matrix (`sim-chaos-fmea/browser-matrix/`, `tests/playwright_webgpu_matrix.ts` across Chromium/Dawn, Firefox/WGPU, WebKit/Metal, Mobile TBDR), and live 2+ multi-ASN VPS deployment benchmarks (`deploy/2vps-multi-asn/`) |

Optional external tools not always present on minimal local machines (`easycrypt`, `coqc`, `lake`, `proverif`, `tlc`, `quint`, `verus`, `cargo-kani`, `zig`, `naga`, `tsc`) are reported as `SKIP_<TOOL>_NOT_INSTALLED` by `scripts/run_full_audit.sh` unless `PM_STRICT_PROVERS=1` is set.

## Authorship and License

Authored by `Anonymous Author (Independent Systems Contributor)`.

Dual-licensed under `Apache-2.0 OR MIT` (matching `Cargo.toml`). See [LICENSE](LICENSE) for full terms.
