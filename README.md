<p align="center">
  <img src="assets/svg/hero_neo.svg" alt="PlanetaryMesh browser-native WebGPU LLM inference mesh" width="100%">
</p>

<p align="center">
  <a href="#hardware-warning">Hardware Warning</a> ·
  <a href="#visual-architecture">Visual Architecture</a> ·
  <a href="#system-blueprint">System Blueprint</a> ·
  <a href="#try-it-locally">Try It Locally</a> ·
  <a href="#132-formal-proofs">132 Formal Proofs</a> ·
  <a href="#hardware-testbed">Hardware Testbed</a> ·
  <a href="#release-ledger">Release Ledger</a>
</p>

<a id="hardware-warning"></a>

> [!WARNING]
> **Experimental Status and Unfunded Hardware Transparency Notice**
>
> PlanetaryMesh `v1.0.0` is an independent, unfunded systems engineering research artifact. We sincerely apologize that this project currently lacks funding for:
>
> - **Bare-metal Dudect timing runs** (`1,000,000` samples on isolated non-virtualized CPUs via [`dudect_baremetal_1m.c`](bench/dudect_baremetal_1m.c))
> - **Physical 4-browser GPU lab profiling** (real Chromium, Firefox, Safari, and mobile WebGPU silicon outside headless CI)
> - **Live OCaml / opam EasyCrypt execution** (cryptographic game file [`DualLpnPcgAndDpfInd.ec`](specs/easycrypt/DualLpnPcgAndDpfInd.ec) is audited structurally only)
> - **Multi-ASN physical WAN deployment** (`2+` independent VPS nodes across distinct ASNs under [`deploy/2vps-multi-asn/`](deploy/2vps-multi-asn/))
>
> | Verification Tier | Current Status | Scope |
> | :--- | :--- | :--- |
> | **Machine-Checked** | Verified locally | `132/132` proof files (Coq, Lean 4, ProVerif, TLA+, Quint, Verus+Z3, Kani+CBMC), `316/316` Rust tests, `46/46` Chaos FMEA, `46/46` WGSL shaders, `31/31` Zig crypto tests |
> | **Structural Audit** | Verified statically | [`DualLpnPcgAndDpfInd.ec`](specs/easycrypt/DualLpnPcgAndDpfInd.ec), LLVM CT taint check, Aeneas `7`-crate / `28`-file manifest, `19/19` docs hygiene |
> | **Hardware-Pending** | Needs contributors | Bare-metal Dudect `1M`, physical 4-browser WebGPU silicon, live EasyCrypt solver, `2+` multi-ASN VPS soak |
>
> If you have spare bare-metal x86_64/ARM64 silicon, discrete WebGPU hardware, or an opam EasyCrypt host, pull requests and telemetry reports are warmly welcomed under [Hardware Testbed](#hardware-testbed).

## Why This Stack Exists

Running large language model inference across untrusted browser tabs breaks most distributed serving stacks at the boundary between memory isolation, cryptography, and GPU dispatch. Floating-point nondeterminism destroys consensus verification; cloud relays leak metadata and prompt graphs; heavy JS frameworks bloat cold-start payloads past mobile budgets.

PlanetaryMesh removes every third-party runtime dependency from the Rust core and compiles the entire protocol plane into a deterministic, `#![no_std]` + `alloc` WebAssembly module backed by a frozen `5,115,904`-byte `SharedArrayBuffer`:

- **Zero external Rust dependencies**: `32` acyclic workspace crates checked via [`verify_workspace_dag.py`](scripts/verify_workspace_dag.py), `15` marked `#![forbid(unsafe_code)]`, and enforced by [`verify_source_hygiene.py`](scripts/verify_source_hygiene.py).
- **Post-quantum transport in Zig**: NIST PQC primitives (FIPS 203 ML-KEM, FIPS 204 ML-DSA, FIPS 205 SLH-DSA) plus 3-hop Sphinx onion framing in [`pm-pq-onion`](crates/pm-pq-onion/Cargo.toml) and Zig primitives in [`crypto-zig/`](crypto-zig/), passing `31/31` crypto unit tests.
- **MLIR fusion and WebGPU proving**: `pm-gir` under [`compiler/pm-gir-mlir/`](compiler/pm-gir-mlir/) targets 5-to-1 operator fusion, paired with `46` Naga-validated WGSL compute shaders and deterministic `FP61` arithmetic.
- **Strict payload isolation**: The headless runtime (`pm_wasm_entry.wasm` + `@planetarymesh/browser-shim`) carries `0` imports from the UI package, keeping the optional cockpit at `46,302` B Brotli-11 (`0` B headless).

<a id="visual-architecture"></a>

## Visual Architecture

Four original cel-shaded studio animations illustrate the orbital topology, latent geometry, recursive proof folding, and zero-copy shared memory bus.

<table>
  <tr>
    <td width="50%" align="center" valign="top">
      <img src="assets/media/mesh_orbital_globe.gif" alt="Orbital peer mesh routing visualization" width="100%"><br />
      <strong>Orbital Peer Mesh</strong><br />
      3-hop Sphinx routing and DAG-BFT quorum overlay across <a href="crates/pm-overlay-p2p/Cargo.toml">pm-overlay-p2p</a>, <a href="crates/pm-rln-dht/Cargo.toml">pm-rln-dht</a>, and <a href="crates/pm-consensus-dag/Cargo.toml">pm-consensus-dag</a>.
    </td>
    <td width="50%" align="center" valign="top">
      <img src="assets/media/hyperbolic_poincare_lattice.gif" alt="Poincare hyperbolic lattice visualization" width="100%"><br />
      <strong>Hyperbolic Poincare Lattice</strong><br />
      Spatial projection for latent attention and shard distance metrics in <a href="crates/pm-mla-latent/Cargo.toml">pm-mla-latent</a> and <a href="packages/ui-cockpit/shaders/pass_07_hyperbolic_mesh_10k.wgsl">pass_07_hyperbolic_mesh_10k.wgsl</a>.
    </td>
  </tr>
  <tr>
    <td width="50%" align="center" valign="top">
      <img src="assets/media/latticefold_crystal_stack.gif" alt="Lattice folding proof stack visualization" width="100%"><br />
      <strong>LatticeFold Proof Stack</strong><br />
      Recursive CCS folding, sumcheck rounds, and lattice PCD commitments in <a href="crates/pm-zk-sumcheck/Cargo.toml">pm-zk-sumcheck</a>, <a href="crates/pm-lattice-pcd/Cargo.toml">pm-lattice-pcd</a>, and <a href="crates/pm-pcd-hypernova/Cargo.toml">pm-pcd-hypernova</a>.
    </td>
    <td width="50%" align="center" valign="top">
      <img src="assets/media/sab_memory_engine.gif" alt="Zero-copy SharedArrayBuffer memory engine visualization" width="100%"><br />
      <strong>Zero-Copy SAB Memory Engine</strong><br />
      Frozen <code>5,115,904</code> B cacheline-aligned rings and triple-buffered planes across <a href="crates/pm-abi/Cargo.toml">pm-abi</a> and <a href="crates/pm-telemetry-lockfree/Cargo.toml">pm-telemetry-lockfree</a>.
    </td>
  </tr>
</table>

<p align="center">
  <img src="assets/svg/divider_neo.svg" alt="" width="100%">
</p>

<a id="system-blueprint"></a>

## System Blueprint

<p align="center">
  <img src="assets/svg/pipeline_neo.svg" alt="Six-layer PlanetaryMesh runtime pipeline" width="100%">
</p>

<p align="center">
  <img src="assets/svg/sab_map_neo.svg" alt="Frozen 5,115,904 byte SharedArrayBuffer layout" width="100%">
</p>

### Cryptographic Soundness, Inference & Wire Bounds

| Subsystem | Exact Bound | Source Module |
| :--- | :--- | :--- |
| Fixed-point field | `FP61` (`2^61 - 1`), RNS4/RNS5 + signed Garner CRT | [`pm-numerics`](crates/pm-numerics/Cargo.toml) |
| Post-quantum suite | FIPS 203 (ML-KEM), 204 (ML-DSA), 205 (SLH-DSA) | [`crypto-zig/`](crypto-zig/) |
| Transport framing | `1,280` B MTU cap, banded RLNC, coupled OLIA | [`pm-fec-transport`](crates/pm-fec-transport/Cargo.toml) |
| Storage durability | OPFS Merkle DAG, `280` KiB dual align, LRC `(8,4,2)` | [`pm-opfs-dag`](crates/pm-opfs-dag/Cargo.toml) |
| VRAM isolation | TLSF 4-tier watermarks, `12.5%` CoW ceiling | [`pm-tlsf-vram`](crates/pm-tlsf-vram/Cargo.toml) |
| Byzantine safety | 2-level bisection (`<= 6` rounds), `25%` cohort cap | [`pm-verify-adversarial`](crates/pm-verify-adversarial/Cargo.toml) |

### Live Measured Brotli-11 and Runtime Budgets

All payload sizes below are live-measured against current `HEAD` artifacts (`brotli -q 11`).

| Artifact | Raw Bytes | Brotli-11 | Ceiling | Share | Notes |
| :--- | ---: | ---: | ---: | ---: | :--- |
| `pm_wasm_entry.wasm` (`wasm-release`) | `94,394` B | `30,247` B | `352,256` B | `8.59%` | Stripped, `67` fn exports + `env.memory` |
| `pm_wasm_entry.wasm` (`release`) | `124,196` B | `35,640` B | `352,256` B | `10.12%` | Pure Rust, `67` fn exports |
| `@planetarymesh/browser-shim` | `71,908` B | `12,786` B | `18,432` B | `69.37%` | `21` `.js` files, `0` `ui-cockpit` imports |
| **Core Combined** (`wasm-release`) | `166,302` B | **`43,033` B** | `370,688` B | **`11.61%`** | Headless runtime floor |
| **Core Combined** (`release`) | `196,104` B | **`48,426` B** | `370,688` B | **`13.06%`** | Pure Rust headless floor |
| `@planetarymesh/ui-cockpit` | `170,129` B | `46,302` B | `49,152` B | `94.20%` | `17` `.js` + `1` `.css` + `7` `.wgsl` (`0` B headless) |
| `SharedArrayBuffer` arena | `5,115,904` B | — | `5,115,904` B | `100.00%` | `1,249` pages x `4,096` B, `CL0..CL31` aligned |

<p align="center">
  <img src="assets/svg/divider_neo.svg" alt="" width="100%">
</p>

<a id="try-it-locally"></a>

## Try It Locally

### Prerequisites

- **Rust**: pinned via [`rust-toolchain.toml`](rust-toolchain.toml) (`nightly-2026-10-01`) with `wasm32-unknown-unknown` target
- **JS / Python**: Node `22+`, `pnpm 10+`, Python `3.12+`
- **Optional tooling**: `zig 0.15.2` (for Zig-linked PQC archives), `naga 31.0.1` (WGSL validation), `brotli`, `cc`, Nix via [`flake.nix`](flake.nix), Playwright (browser matrix), and formal provers (Coq, Lean 4, ProVerif, TLC, Quint, Verus, Kani)

### Build and Launch the Local Cockpit

```bash
pnpm install --no-frozen-lockfile --lockfile=false
pnpm -r build
pnpm run build:wasm
bash scripts/serve_coop_coep_dev.sh
```

Open `http://127.0.0.1:4173` in a Chromium or Firefox tab supporting `SharedArrayBuffer` and WebGPU (or software fallback).

- **Cross-Origin Isolation**: [`serve_coop_coep_dev.sh`](scripts/serve_coop_coep_dev.sh) emits `Cross-Origin-Opener-Policy: same-origin`, `Cross-Origin-Embedder-Policy: require-corp`, and `Cross-Origin-Resource-Policy: same-origin` headers required by `SharedArrayBuffer`.
- **Pure-Rust vs. Zig-linked WASM**: Without Zig on `PATH`, the pure-Rust `release` build outputs `124,196` B raw (`35,640` B Brotli-11). The stripped `wasm-release` bundle built via [`build_thinlto_wasm_bundle.sh`](scripts/build_thinlto_wasm_bundle.sh) outputs `94,394` B raw (`30,247` B Brotli-11).

### 30-Second Interactive Checklist

1. Confirm the three live header LEDs report `COOP/COEP`, `SAB 5.1 MiB`, and `WASM 67 fn` in Mint once cross-origin isolation and the compiled module initialize.
2. Cycle the 5 interactive lenses (`1`–`5`), toggle `CEL` / `ASCII` / `SPLIT` viewport modes (`[A]`), and press `[T]` to switch between `Neo Paper`, `Neo Dark`, and `Gruvbox`.
3. Press `[V]` to run the live WASM invariant check (`pm_abi_version=1`, `5,115,904` B SAB, `67` exports, FNV-1a torn-frame count `0`, Ajtai `|c| <= 1664`, and spec paths).
4. Press `[F]` to inject a fault, confirm Q8.24 containment and forensic `FNV64=` export, and verify in the Network tab that headless `@planetarymesh/browser-shim` imports `0` UI modules.

<p align="center">
  <img src="assets/media/cockpit_live_demo.gif" alt="Live local PlanetaryMesh soft-ink neo-brutalist cockpit running at 127.0.0.1:4173" width="100%"><br />
  <em>Live soft-ink neo-brutalist cockpit at <code>http://127.0.0.1:4173</code>: Neo Paper lenses, <code>SPLIT</code> mode, Neo Dark switch, fault containment, and <code>[V]</code> live WASM verification.</em>
</p>

<p align="center">
  <img src="assets/media/live_terminal_audit.gif" alt="Live terminal execution of PlanetaryMesh static and build audit scripts" width="100%"><br />
  <em>Local terminal execution of DAG, hygiene, docs, differential oracle, and audit checks.</em>
</p>

### Full Local Audit Commands

```bash
python3 scripts/verify_workspace_dag.py
python3 scripts/verify_source_hygiene.py
python3 scripts/verify_docs_style.py
python3 scripts/verify_llvm_ct_secret_taint.py
python3 scripts/verify_aeneas_refinement_manifest.py
python3 scripts/verify_differential_oracle.py

cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run --manifest-path sim-chaos-fmea/Cargo.toml --release
zig build test
pnpm --dir sim-chaos-fmea/browser-matrix test
bash scripts/run_full_audit.sh
```

<p align="center">
  <img src="assets/svg/divider_neo.svg" alt="" width="100%">
</p>

<a id="132-formal-proofs"></a>

## Verification Evidence and Proof Ledger

<p align="center">
  <img src="assets/svg/provers_neo.svg" alt="Seven-prover formal verification ledger with 132 of 132 machine-checked units" width="100%">
</p>

### Master Verification Matrix

| Suite / Gate | Result | Scope |
| :--- | :--- | :--- |
| **Coq** | `15 / 15` | Field, CRT, and protocol lemmas (`QED`) |
| **Lean 4** | `31 / 31` | Mathlib-free theorems and translation checks |
| **ProVerif** | `15 / 15` | Dolev-Yao secrecy and Sphinx unlinkability |
| **TLA+ (TLC)** | `15 / 15` | Safety, agreement, and liveness models |
| **Quint** | `12 / 12` | State-machine invariants (`MoE`, `VRAM`, `LRC`) |
| **Verus + Z3** | `21 / 21` | `441` verified items across core Rust modules |
| **Kani + CBMC** | `23 / 23` | `17` crates, `98` harnesses, `0` `assume` |
| **Clippy & Rust Tests** | `316 / 316` | Workspace unit and integration tests |
| **Chaos FMEA** | `46 / 46` | Deterministic fault-injection scenarios (`F01..F46`) |
| **WGSL Shaders** | `46 / 46` | Naga validation with zero errors |
| **Zig Crypto Tests** | `31 / 31` | FIPS 203/204/205, fields, and primitives |
| **Playwright Matrix** | `4 / 4` | Chromium, Firefox, WebKit & Mobile TBDR gates |
| **LLVM CT Taint** | Verified | Secret-independent control flow static audit |
| **Aeneas Manifest** | Verified | `7` crates / `28` refinement-tracked files |
| **Differential Oracle** | Verified | Cross-implementation Rust vs Zig checks |
| **Hygiene / DAG / Docs** | `19 / 19` | Acyclic DAG, source policy, and docs style |
| **EasyCrypt** | Structural | [`DualLpnPcgAndDpfInd.ec`](specs/easycrypt/DualLpnPcgAndDpfInd.ec) — solver host pending |
| **Physical Hardware** | Pending | Dudect `1M`, 4-browser GPU silicon, 2-ASN WAN |

> [!NOTE]
> **Public-CRT `@mod` Disclosure (Constant-Time Hygiene)**
>
> Two Zig field helpers use `@mod` strictly on **publicly known compile-time CRT moduli / shift indices** (never on secret key material or witness values):
>
> - [`dyadic_phi_rotate61.zig`](crypto-zig/src/fields/dyadic_phi_rotate61.zig#L29) (line `29`)
> - [`garner_mrc_signed.zig`](crypto-zig/src/fields/garner_mrc_signed.zig#L65) (line `65`)
>
> Confirm this property locally with [`verify_llvm_ct_secret_taint.py`](scripts/verify_llvm_ct_secret_taint.py) and [`check_constant_time_dudect_llvm.sh`](scripts/check_constant_time_dudect_llvm.sh).

### Clickable Proof Highlights

| Prover | Artifact | Property |
| :--- | :--- | :--- |
| `Coq` | [ReplicatedSecretSharingMpc.v](specs/coq/ReplicatedSecretSharingMpc.v) | Field arithmetic and modular soundness |
| `Coq` | [MlKem768NttCorrectness.v](specs/coq/MlKem768NttCorrectness.v) | Post-quantum routing / handshake lemma |
| `Lean 4` | [GlobalAbiAndBudgetInvariants.lean](specs/lean4/PlanetaryMesh/Verify/GlobalAbiAndBudgetInvariants.lean) | SAB layout and lock-free invariant |
| `Lean 4` | [GarnerMixedRadixSignTest.lean](specs/lean4/PlanetaryMesh/Numerics/GarnerMixedRadixSignTest.lean) | Exact fixed-point reconstruction bound |
| `ProVerif` | [loopix_gpa_timing_unlinkability.pv](specs/proverif/loopix_gpa_timing_unlinkability.pv) | Dolev-Yao Sphinx unlinkability / secrecy |
| `ProVerif` | [hybrid_x25519_mlkem768_handshake.pv](specs/proverif/hybrid_x25519_mlkem768_handshake.pv) | Session key forward secrecy query |
| `TLA+` | [DagBftControlPlane.tla](specs/tla/DagBftControlPlane.tla) | DAG-BFT quorum safety and agreement |
| `TLA+` | [LazyTwoLevelBisectionGame.tla](specs/tla/LazyTwoLevelBisectionGame.tla) | Bisection dispute liveness bound |
| `Quint` | [cow_vram_12_5_bound.qnt](specs/quint/cow_vram_12_5_bound.qnt) | VRAM copy-on-write `12.5%` ceiling |
| `Quint` | [lrc_8_4_2_opfs_repair.qnt](specs/quint/lrc_8_4_2_opfs_repair.qnt) | OPFS LRC `(8,4,2)` repair invariant |
| `Verus+Z3` | [verus_sab_race_freedom.rs](crates/pm-abi/proofs/verus_sab_race_freedom.rs) | SAB cacheline race-freedom proof |
| `Verus+Z3` | [verus_fp61_u32_limb_mul.rs](crates/pm-webgpu-prover/proofs/verus_fp61_u32_limb_mul.rs) | `FP61` `u32`-limb multiplication safety |
| `Kani+CBMC` | [kani_wire_header_roundtrip.rs](crates/pm-abi/proofs/kani_wire_header_roundtrip.rs) | Wire header encode/decode roundtrip |
| `EasyCrypt` | [DualLpnPcgAndDpfInd.ec](specs/easycrypt/DualLpnPcgAndDpfInd.ec) | Structural audit only (OCaml pending) |

<p align="center">
  <img src="assets/svg/divider_neo.svg" alt="" width="100%">
</p>

<a id="hardware-testbed"></a>

## Hardware Testbed and Bare-Metal Benchmarks

Contributors with physical hardware can close the remaining four unfunded verification gates directly:

1. **Bare-Metal Dudect (`1M` samples)**: Compile and run [`dudect_baremetal_1m.c`](bench/dudect_baremetal_1m.c) on an isolated CPU core (turbo disabled, pinned affinity, no hypervisor noise) to confirm `|t| < 4.5` across `1,000,000` traces.
2. **Physical 4-Browser WebGPU Profiling**: Run [`playwright.config.ts`](sim-chaos-fmea/browser-matrix/playwright.config.ts) against non-headless Chromium, Firefox, Safari, and mobile WebGPU GPUs; record frame pacing from [`timestamp_governor.ts`](packages/ui-cockpit/src/timestamp_governor.ts).
3. **Multi-ASN Physical WAN (`2+` VPS)**: Deploy [`Caddyfile`](deploy/2vps-multi-asn/Caddyfile) and [`edge-rendezvous.service`](deploy/2vps-multi-asn/edge-rendezvous.service) on two separate ASNs to exercise NAT traversal, RLNC recovery, and Sphinx hop latency over live internet paths.
4. **Strict Live EasyCrypt + All Provers**: On a host with OCaml/opam `easycrypt` and all 7 provers installed, run:

```bash
easycrypt specs/easycrypt/DualLpnPcgAndDpfInd.ec
PM_STRICT_PROVERS=1 bash scripts/run_full_audit.sh
```

**Community Telemetry Report Checklist**

- CPU microarchitecture, OS kernel, compiler versions (`rustc -V`, `zig version`, `naga --version`)
- GPU vendor/driver and browser build string (for WebGPU matrix runs)
- Dudect peak `|t|` score and sample count (`N >= 1,000,000`)
- Commit SHA under test plus SHA-256 of raw JSON/CSV benchmark logs

<p align="center">
  <img src="assets/svg/divider_neo.svg" alt="" width="100%">
</p>

## Engineering Dossiers

<details>
<summary><strong>Dossier 1 — All 32 Acyclic Zero-Dependency Crates (Kahn DAG)</strong></summary>

Computed topologically from workspace `Cargo.toml` manifests (`15` crates `#![forbid(unsafe_code)]`, `29` `#![no_std]`, max DAG depth `L9`).

| Layer | Crate | Unsafe | Deps | Summary |
| :--- | :--- | :--- | ---: | :--- |
| L0 | [`pm-abi`](crates/pm-abi/Cargo.toml) | `scoped` | 0 | Frozen `5,115,904` B SAB map, `CL0..CL31` cachelines, wire headers |
| L1 | [`pm-numerics`](crates/pm-numerics/Cargo.toml) | `scoped` | 1 | RNS4/RNS5, Garner signed CRT, Minami-Ozaki, E8 lattice math |
| L1 | [`pm-opfs-dag`](crates/pm-opfs-dag/Cargo.toml) | `scoped` | 1 | OPFS Merkle DAG, `280` KiB alignment, LRC `(8,4,2)` repair |
| L1 | [`pm-telemetry-lockfree`](crates/pm-telemetry-lockfree/Cargo.toml) | `scoped` | 1 | Lock-free SPSC ring, `16,384 x 64` B flight recorder |
| L2 | [`pm-fec-transport`](crates/pm-fec-transport/Cargo.toml) | `scoped` | 2 | Banded RLNC, coupled OLIA congestion, `1280` B MTU framing |
| L2 | [`pm-profiler`](crates/pm-profiler/Cargo.toml) | `scoped` | 2 | Deterministic cycle, roofline, and phase profiler |
| L2 | [`pm-zk-sumcheck`](crates/pm-zk-sumcheck/Cargo.toml) | `scoped` | 2 | Multilinear sumcheck prover and verifier kernels |
| L3 | [`pm-mpc-pcg`](crates/pm-mpc-pcg/Cargo.toml) | `forbid` | 3 | Pseudorandom correlation generator over GGM trees |
| L3 | [`pm-mpc-rss`](crates/pm-mpc-rss/Cargo.toml) | `forbid` | 3 | 3-party RSS fixed-point `FP61` arithmetic and masking |
| L3 | [`pm-overlay-p2p`](crates/pm-overlay-p2p/Cargo.toml) | `scoped` | 3 | NAT traversal escalation FSM and WebRTC/relay peering |
| L3 | [`pm-tlsf-vram`](crates/pm-tlsf-vram/Cargo.toml) | `scoped` | 3 | TLSF VRAM arena, 4-tier watermarks, `12.5%` CoW ceiling |
| L3 | [`pm-wgsl-jit`](crates/pm-wgsl-jit/Cargo.toml) | `scoped` | 3 | WGSL shader emitter, bounds checks, `46`-shader pipeline |
| L4 | [`edge-rendezvous`](packages/edge-rendezvous/Cargo.toml) | `scoped` | 2 | Dual-STUN PQ rendezvous relay (VPS kit) |
| L4 | [`pm-consensus-dag`](crates/pm-consensus-dag/Cargo.toml) | `scoped` | 3 | DAG-BFT committee quorum and checkpoint ordering |
| L4 | [`pm-mpc-fss`](crates/pm-mpc-fss/Cargo.toml) | `forbid` | 3 | Function secret sharing (DCF/DPF) interval evaluation |
| L4 | [`pm-pq-onion`](crates/pm-pq-onion/Cargo.toml) | `forbid` | 3 | Hybrid ML-KEM-768 + X25519, 3-hop Sphinx onion |
| L4 | [`pm-ternary-kv`](crates/pm-ternary-kv/Cargo.toml) | `forbid` | 3 | Ternary KV paging, TLSF isolation, megakernel tiling |
| L5 | [`pm-lora-pir-rag`](crates/pm-lora-pir-rag/Cargo.toml) | `forbid` | 4 | LoRA rank bounds and private-information RAG lookup |
| L5 | [`pm-mla-latent`](crates/pm-mla-latent/Cargo.toml) | `forbid` | 3 | Multi-head latent attention compression and E8P quant |
| L5 | [`pm-pq-sig-mixnet`](crates/pm-pq-sig-mixnet/Cargo.toml) | `forbid` | 3 | ML-DSA-65, SLH-DSA-128s, 1,088 B Loopix mixnet |
| L5 | [`pm-recursive-ivc`](crates/pm-recursive-ivc/Cargo.toml) | `forbid` | 3 | Epoch IVC folding and NTT utilities |
| L5 | [`pm-scheduler`](crates/pm-scheduler/Cargo.toml) | `scoped` | 7 | FedNova weighting, tit-for-tat credits, disaggregated routing |
| L6 | [`pm-eagle-disagg`](crates/pm-eagle-disagg/Cargo.toml) | `forbid` | 4 | EAGLE-3 Q24 speculative verifier + KV router |
| L6 | [`pm-moe-router`](crates/pm-moe-router/Cargo.toml) | `forbid` | 4 | Sparse MoE expert routing and capacity control |
| L6 | [`pm-pcd-hypernova`](crates/pm-pcd-hypernova/Cargo.toml) | `forbid` | 4 | CCS folding and wire serialization for recursive proofs |
| L6 | [`pm-rln-dht`](crates/pm-rln-dht/Cargo.toml) | `forbid` | 3 | RLN rate limiting and PQ Kademlia DHT Sybil guard |
| L6 | [`pm-verify-adversarial`](crates/pm-verify-adversarial/Cargo.toml) | `scoped` | 4 | 2-level bisection game and `25%` sleeper cohort cap |
| L7 | [`bench`](bench/Cargo.toml) | `scoped` | 5 | Freivalds, GF(256), SAB, and C11 Dudect suite |
| L7 | [`pm-webgpu-prover`](crates/pm-webgpu-prover/Cargo.toml) | `forbid` | 3 | `FP61` `u32`-limb multiply and WebGPU prover dispatch |
| L8 | [`pm-lattice-pcd`](crates/pm-lattice-pcd/Cargo.toml) | `forbid` | 3 | Lattice-based proof-carrying data accumulator bounds |
| L9 | [`pm-wasm-entry`](crates/pm-wasm-entry/Cargo.toml) | `scoped` | 28 | CDylib WASM entrypoint (`67` fn exports, `env.memory`) |
| L9 | [`sim-chaos-fmea`](sim-chaos-fmea/Cargo.toml) | `scoped` | 28 | 46-scenario deterministic fault-injection simulator |

</details>

<details>
<summary><strong>Dossier 2 — Frozen 5,115,904-Byte SharedArrayBuffer Memory Map</strong></summary>

Source of truth: [`sab_memory_map.rs`](crates/pm-abi/src/sab_memory_map.rs), [`sab_ext_cl17_cl24.rs`](crates/pm-abi/src/sab_ext_cl17_cl24.rs), and [`sab_cl17_cl24_reader.ts`](packages/ui-cockpit/src/sab_cl17_cl24_reader.ts).

| Region | Cachelines / Count | Offset (B) | Size (B) | Guard / Role |
| :--- | :--- | ---: | ---: | :--- |
| Control & telemetry | `CL0..CL12` (`13 x 128`) | `0` | `1,664` | Atomics, flags, epoch |
| SPSC control ext | `CL13..CL16` (`4 x 128`) | `1,664` | `512` | Head/tail cacheline split |
| Plane control ext | `CL17..CL24` (`8 x 128`) | `2,176` | `1,024` | Active plane & FNV-1a |
| Reserved headroom | `CL25..CL31` (`7 x 128`) | `3,200` | `896` | Free aligned expansion |
| SPSC Ring | `128 KiB` lock-free | `4,096` | `131,072` | Worker-to-UI commands |
| Flight Recorder | `16,384 x 64 B` | `135,168` | `1,048,576` | Circular event trace |
| Plane 0 | Triple-buffer slot `0` | `1,183,744` | `1,310,720` | Writer / reader snap |
| Plane 1 | Triple-buffer slot `1` | `2,494,464` | `1,310,720` | Writer / reader snap |
| Plane 2 | Triple-buffer slot `2` | `3,805,184` | `1,310,720` | Writer / reader snap |

**Exact partition closure**: `4,096 + 131,072 + 1,048,576 + 3 x 1,310,720 = 5,115,904` B (`1,249` pages of `4,096` B, `0` B overlap). Readers validate the FNV-1a checksum across plane header and sequence number to drop torn frames without locking.

</details>

<details>
<summary><strong>Dossier 3 — Per-Crate Kani Verification Breakdown (17 Crates, 23 Files, 98 Harnesses)</strong></summary>

Every harness verifies bounded execution with `0` `kani::assume` calls across all `23` proof files.

| Crate | Harness File | Proofs | Assumes |
| :--- | :--- | ---: | ---: |
| `pm-abi` | [kani_wire_header_roundtrip.rs](crates/pm-abi/proofs/kani_wire_header_roundtrip.rs) | `7` | `0` |
| `pm-fec-transport` | [kani_coupled_olia_bounds.rs](crates/pm-fec-transport/proofs/kani_coupled_olia_bounds.rs) | `2` | `0` |
| `pm-fec-transport` | [kani_mtu_1280_invariant.rs](crates/pm-fec-transport/proofs/kani_mtu_1280_invariant.rs) | `2` | `0` |
| `pm-fec-transport` | [kani_rlnc_1072b_simd_alignment.rs](crates/pm-fec-transport/proofs/kani_rlnc_1072b_simd_alignment.rs) | `2` | `0` |
| `pm-lattice-pcd` | [kani_lattice_pcd_bounds.rs](crates/pm-lattice-pcd/proofs/kani_lattice_pcd_bounds.rs) | `5` | `0` |
| `pm-mla-latent` | [kani_mla_and_e8p_bounds.rs](crates/pm-mla-latent/proofs/kani_mla_and_e8p_bounds.rs) | `6` | `0` |
| `pm-mpc-fss` | [kani_fss_dcf_bounds.rs](crates/pm-mpc-fss/proofs/kani_fss_dcf_bounds.rs) | `6` | `0` |
| `pm-mpc-pcg` | [kani_pcg_ggm_bounds.rs](crates/pm-mpc-pcg/proofs/kani_pcg_ggm_bounds.rs) | `3` | `0` |
| `pm-mpc-rss` | [kani_mpc_rss_invariants.rs](crates/pm-mpc-rss/proofs/kani_mpc_rss_invariants.rs) | `5` | `0` |
| `pm-numerics` | [kani_garner_sign_exactness.rs](crates/pm-numerics/proofs/kani_garner_sign_exactness.rs) | `5` | `0` |
| `pm-numerics` | [kani_minami_ozaki_residual_exact.rs](crates/pm-numerics/proofs/kani_minami_ozaki_residual_exact.rs) | `4` | `0` |
| `pm-numerics` | [kani_rns4_rns5_e8_bounds.rs](crates/pm-numerics/proofs/kani_rns4_rns5_e8_bounds.rs) | `6` | `0` |
| `pm-opfs-dag` | [kani_chunk_280kib_dual_alignment.rs](crates/pm-opfs-dag/proofs/kani_chunk_280kib_dual_alignment.rs) | `4` | `0` |
| `pm-opfs-dag` | [kani_lrc_8_4_2_and_wire_15.rs](crates/pm-opfs-dag/proofs/kani_lrc_8_4_2_and_wire_15.rs) | `4` | `0` |
| `pm-pcd-hypernova` | [kani_pcd_wire_and_ccs.rs](crates/pm-pcd-hypernova/proofs/kani_pcd_wire_and_ccs.rs) | `3` | `0` |
| `pm-rln-dht` | [kani_rln_and_kademlia.rs](crates/pm-rln-dht/proofs/kani_rln_and_kademlia.rs) | `6` | `0` |
| `pm-scheduler` | [kani_fednova_normalization_weights.rs](crates/pm-scheduler/proofs/kani_fednova_normalization_weights.rs) | `4` | `0` |
| `pm-scheduler` | [kani_tit_for_tat_accounting.rs](crates/pm-scheduler/proofs/kani_tit_for_tat_accounting.rs) | `4` | `0` |
| `pm-tlsf-vram` | [kani_cow_12_5_ceiling.rs](crates/pm-tlsf-vram/proofs/kani_cow_12_5_ceiling.rs) | `3` | `0` |
| `pm-verify-adversarial` | [kani_cohort_25pct_bound.rs](crates/pm-verify-adversarial/proofs/kani_cohort_25pct_bound.rs) | `3` | `0` |
| `pm-webgpu-prover` | [kani_gpu_prover_dispatch.rs](crates/pm-webgpu-prover/proofs/kani_gpu_prover_dispatch.rs) | `6` | `0` |
| `pm-wgsl-jit` | [kani_wgsl_jit_invariants.rs](crates/pm-wgsl-jit/proofs/kani_wgsl_jit_invariants.rs) | `3` | `0` |
| `pm-zk-sumcheck` | [kani_zk_sumcheck_bounds.rs](crates/pm-zk-sumcheck/proofs/kani_zk_sumcheck_bounds.rs) | `5` | `0` |

</details>

<details>
<summary><strong>Dossier 4 — 46-Scenario Chaos FMEA Fault Catalog (F01..F46)</strong></summary>

Deterministic fault-injection coverage verified under [`sim-chaos-fmea/scenarios/`](sim-chaos-fmea/scenarios/) and documented in [`05_CHAOS_FMEA_46_AND_SECURITY_THREAT_MODEL.md`](docs/engineering/05_CHAOS_FMEA_46_AND_SECURITY_THREAT_MODEL.md).

| ID | Scenario Module | Fault / Invariant |
| :--- | :--- | :--- |
| `F01` | [fmea_p10_cascade_forensic_replay.rs](sim-chaos-fmea/scenarios/fmea_p10_cascade_forensic_replay.rs) | p10 cascade forensic replay |
| `F02` | [fmea_p10_ct_taint_refinement_lockdown.rs](sim-chaos-fmea/scenarios/fmea_p10_ct_taint_refinement_lockdown.rs) | p10 ct taint refinement lockdown |
| `F03` | [fmea_p10_federated_lora_byzantine_clip.rs](sim-chaos-fmea/scenarios/fmea_p10_federated_lora_byzantine_clip.rs) | p10 federated lora byzantine clip |
| `F04` | [fmea_p10_latticefold16_ajtai_norm_r....rs](sim-chaos-fmea/scenarios/fmea_p10_latticefold16_ajtai_norm_reject.rs) | p10 latticefold16 ajtai norm reject |
| `F05` | [fmea_p10_megakernel_shmem_tiling_ov....rs](sim-chaos-fmea/scenarios/fmea_p10_megakernel_shmem_tiling_overflow.rs) | p10 megakernel shmem tiling overflow |
| `F06` | [fmea_p10_opfs_pir_dpf_oob_privacy_pad.rs](sim-chaos-fmea/scenarios/fmea_p10_opfs_pir_dpf_oob_privacy_pad.rs) | p10 opfs pir dpf oob privacy pad |
| `F07` | [fmea_p10_sab_cl17_cl24_torn_write_g....rs](sim-chaos-fmea/scenarios/fmea_p10_sab_cl17_cl24_torn_write_guard.rs) | p10 sab cl17 cl24 torn write guard |
| `F08` | [fmea_p10_tit_for_tat_freerider_isol....rs](sim-chaos-fmea/scenarios/fmea_p10_tit_for_tat_freerider_isolation.rs) | p10 tit for tat freerider isolation |
| `F09` | [fmea_p1_rns_crt_vs_minami_ozaki_out....rs](sim-chaos-fmea/scenarios/fmea_p1_rns_crt_vs_minami_ozaki_outliers.rs) | p1 rns crt vs minami ozaki outliers |
| `F10` | [fmea_p1_tdr_jetsam_bank_conflict.rs](sim-chaos-fmea/scenarios/fmea_p1_tdr_jetsam_bank_conflict.rs) | p1 tdr jetsam bank conflict |
| `F11` | [fmea_p2_partition_50pct_flash_crowd....rs](sim-chaos-fmea/scenarios/fmea_p2_partition_50pct_flash_crowd_100k.rs) | p2 partition 50pct flash crowd 100k |
| `F12` | [fmea_p2_quartz_skew_ntp_dcsctp_bloat.rs](sim-chaos-fmea/scenarios/fmea_p2_quartz_skew_ntp_dcsctp_bloat.rs) | p2 quartz skew ntp dcsctp bloat |
| `F13` | [fmea_p2_rlnc_relay_pollution_replay.rs](sim-chaos-fmea/scenarios/fmea_p2_rlnc_relay_pollution_replay.rs) | p2 rlnc relay pollution replay |
| `F14` | [fmea_p3_cow_12_5_oom_multitab_colli....rs](sim-chaos-fmea/scenarios/fmea_p3_cow_12_5_oom_multitab_collision.rs) | p3 cow 12 5 oom multitab collision |
| `F15` | [fmea_p3_streaming_fednova_heterogen....rs](sim-chaos-fmea/scenarios/fmea_p3_streaming_fednova_heterogeneous_steps.rs) | p3 streaming fednova heterogeneous steps |
| `F16` | [fmea_p3_thermal_cascade_hedge_storm.rs](sim-chaos-fmea/scenarios/fmea_p3_thermal_cascade_hedge_storm.rs) | p3 thermal cascade hedge storm |
| `F17` | [fmea_p4_bilinear_freivalds_collusio....rs](sim-chaos-fmea/scenarios/fmea_p4_bilinear_freivalds_collusion_trap.rs) | p4 bilinear freivalds collusion trap |
| `F18` | [fmea_p4_bisection_6round_griefing_s....rs](sim-chaos-fmea/scenarios/fmea_p4_bisection_6round_griefing_stress.rs) | p4 bisection 6round griefing stress |
| `F19` | [fmea_p4_sleeper_cell_500_sybil_eclipse.rs](sim-chaos-fmea/scenarios/fmea_p4_sleeper_cell_500_sybil_eclipse.rs) | p4 sleeper cell 500 sybil eclipse |
| `F20` | [fmea_p5_frame_budget_300us_4k_dpi_o....rs](sim-chaos-fmea/scenarios/fmea_p5_frame_budget_300us_4k_dpi_overflow.rs) | p5 frame budget 300us 4k dpi overflow |
| `F21` | [fmea_p6_bgp_eclipse_fiber_rtt_spoof.rs](sim-chaos-fmea/scenarios/fmea_p6_bgp_eclipse_fiber_rtt_spoof.rs) | p6 bgp eclipse fiber rtt spoof |
| `F22` | [fmea_p6_dag_bft_33pct_equivocation.rs](sim-chaos-fmea/scenarios/fmea_p6_dag_bft_33pct_equivocation.rs) | p6 dag bft 33pct equivocation |
| `F23` | [fmea_p6_mobile_wifi_5g_0rtt_handoff.rs](sim-chaos-fmea/scenarios/fmea_p6_mobile_wifi_5g_0rtt_handoff.rs) | p6 mobile wifi 5g 0rtt handoff |
| `F24` | [fmea_p6_nonlinear_1bit_backdoor_logup.rs](sim-chaos-fmea/scenarios/fmea_p6_nonlinear_1bit_backdoor_logup.rs) | p6 nonlinear 1bit backdoor logup |
| `F25` | [fmea_p6_opfs_triple_erasure_safari_itp.rs](sim-chaos-fmea/scenarios/fmea_p6_opfs_triple_erasure_safari_itp.rs) | p6 opfs triple erasure safari itp |
| `F26` | [fmea_p7_gpu_indirect_queue_saturation.rs](sim-chaos-fmea/scenarios/fmea_p7_gpu_indirect_queue_saturation.rs) | p7 gpu indirect queue saturation |
| `F27` | [fmea_p7_moe_hotspot_churn_byzantine.rs](sim-chaos-fmea/scenarios/fmea_p7_moe_hotspot_churn_byzantine.rs) | p7 moe hotspot churn byzantine |
| `F28` | [fmea_p7_mpc_rss_1bit_spdz_forgery.rs](sim-chaos-fmea/scenarios/fmea_p7_mpc_rss_1bit_spdz_forgery.rs) | p7 mpc rss 1bit spdz forgery |
| `F29` | [fmea_p7_opfs_post_erasure_timeout_lrc.rs](sim-chaos-fmea/scenarios/fmea_p7_opfs_post_erasure_timeout_lrc.rs) | p7 opfs post erasure timeout lrc |
| `F30` | [fmea_p7_recursive_ivc_forged_splice.rs](sim-chaos-fmea/scenarios/fmea_p7_recursive_ivc_forged_splice.rs) | p7 recursive ivc forged splice |
| `F31` | [fmea_p8_flight_recorder_wraparound_....rs](sim-chaos-fmea/scenarios/fmea_p8_flight_recorder_wraparound_integrity.rs) | p8 flight recorder wraparound integrity |
| `F32` | [fmea_p8_gpu_timestamp_governor_overrun.rs](sim-chaos-fmea/scenarios/fmea_p8_gpu_timestamp_governor_overrun.rs) | p8 gpu timestamp governor overrun |
| `F33` | [fmea_p8_mlkem768_downgrade_and_onio....rs](sim-chaos-fmea/scenarios/fmea_p8_mlkem768_downgrade_and_onion_corr.rs) | p8 mlkem768 downgrade and onion corr |
| `F34` | [fmea_p8_multipath_30pct_burst_loss_fec.rs](sim-chaos-fmea/scenarios/fmea_p8_multipath_30pct_burst_loss_fec.rs) | p8 multipath 30pct burst loss fec |
| `F35` | [fmea_p8_pcg_n_minus_1_collusion_spdz.rs](sim-chaos-fmea/scenarios/fmea_p8_pcg_n_minus_1_collusion_spdz.rs) | p8 pcg n minus 1 collusion spdz |
| `F36` | [fmea_p8_ring_attention_mid_prefix_c....rs](sim-chaos-fmea/scenarios/fmea_p8_ring_attention_mid_prefix_churn.rs) | p8 ring attention mid prefix churn |
| `F37` | [fmea_p8_ternary_bitflip_and_pagedkv....rs](sim-chaos-fmea/scenarios/fmea_p8_ternary_bitflip_and_pagedkv_isolation.rs) | p8 ternary bitflip and pagedkv isolation |
| `F38` | [fmea_p8_whir_pcd_rate_shrink_forgery.rs](sim-chaos-fmea/scenarios/fmea_p8_whir_pcd_rate_shrink_forgery.rs) | p8 whir pcd rate shrink forgery |
| `F39` | [fmea_p9_disagg_prefill_decode_kv_re....rs](sim-chaos-fmea/scenarios/fmea_p9_disagg_prefill_decode_kv_reroute.rs) | p9 disagg prefill decode kv reroute |
| `F40` | [fmea_p9_e8p_codebook_bitflip_recovery.rs](sim-chaos-fmea/scenarios/fmea_p9_e8p_codebook_bitflip_recovery.rs) | p9 e8p codebook bitflip recovery |
| `F41` | [fmea_p9_eagle3_draft_rollback_integ....rs](sim-chaos-fmea/scenarios/fmea_p9_eagle3_draft_rollback_integrity.rs) | p9 eagle3 draft rollback integrity |
| `F42` | [fmea_p9_mla_latent_q2_dequant_fault.rs](sim-chaos-fmea/scenarios/fmea_p9_mla_latent_q2_dequant_fault.rs) | p9 mla latent q2 dequant fault |
| `F43` | [fmea_p9_mpc_fss_dpf_dcf_share_corru....rs](sim-chaos-fmea/scenarios/fmea_p9_mpc_fss_dpf_dcf_share_corruption.rs) | p9 mpc fss dpf dcf share corruption |
| `F44` | [fmea_p9_pq_sig_and_loopix_replay_drop.rs](sim-chaos-fmea/scenarios/fmea_p9_pq_sig_and_loopix_replay_drop.rs) | p9 pq sig and loopix replay drop |
| `F45` | [fmea_p9_webgpu_prover_sumcheck_forgery.rs](sim-chaos-fmea/scenarios/fmea_p9_webgpu_prover_sumcheck_forgery.rs) | p9 webgpu prover sumcheck forgery |
| `F46` | [fmea_p9_zk_rln_double_signal_slashing.rs](sim-chaos-fmea/scenarios/fmea_p9_zk_rln_double_signal_slashing.rs) | p9 zk rln double signal slashing |

</details>

<a id="release-ledger"></a>

<details>
<summary><strong>Dossier 5 — Release v1.0.0 Cryptographic Ledger</strong></summary>

| Artifact | Value / Digest |
| :--- | :--- |
| Certified tag | `v1.0.0` — `609760510cc87cbd150d998dee696868d9e8482b` |
| Git tree SHA | `0ad33d426288ae3e0c77b95f217559fb25285a18` |
| Merkle root | SHA-256<br />`e6ad4100c8197f29b5ea5eabd490fb96c49e389683a1140dcb21b0682308f194` |
| Release archive | `planetarymesh-v1.0.0-verified.zip` (`699` files, `1,180,166` B)<br />`6ddaa19367acd5d20824c250d92586f4894093c3fa74abd98fcfb21010a92318` |
| Aeneas manifest | `7` crates / `28` files<br />`4cb699fb57b960e5c0c84179d35727e64e8f27763c0af38adcb75ef3ef6c1148` |
| `rust-toolchain.toml` | Frozen toolchain pin<br />`949e61c40ca6afad135644bbba4e0b66fa8abaf460369d4b14ff146c4f26492c` |
| `playwright.config.ts` | Frozen browser matrix config<br />`ba4de0058553db229f972b891a055bd6c91b8e9dd63672d94ef5482b6d02a9a9` |
| `DualLpnPcgAndDpfInd.ec` | Structural EasyCrypt spec<br />`936e82731f8b4bc896cb34ecb2512bbf9a84890cbdd35c60cbce056e69932b98` |

```bash
git rev-parse v1.0.0^{commit}
git rev-parse v1.0.0^{tree}
sha256sum rust-toolchain.toml sim-chaos-fmea/browser-matrix/playwright.config.ts specs/easycrypt/DualLpnPcgAndDpfInd.ec
```

</details>

<details>
<summary><strong>Dossier 6 — Canonical Engineering Documentation Index (19/19 Docs)</strong></summary>

| Group | Document | Title |
| :--- | :--- | :--- |
| `about` | [purpose-and-authorship.md](docs/about/purpose-and-authorship.md) | Purpose and Anonymous Authorship |
| `engineering` | [01_SYSTEM_ARCHITECTURE_AND_FROZEN_ABI.md](docs/engineering/01_SYSTEM_ARCHITECTURE_AND_FROZEN_ABI.md) | System Architecture and Frozen Binary ABI |
| `engineering` | [02_POST_QUANTUM_CRYPTO_AND_MPC_PROTOCOL.md](docs/engineering/02_POST_QUANTUM_CRYPTO_AND_MPC_PROTOCOL.md) | Post-Quantum Cryptography, MPC, Signatures, and Mix... |
| `engineering` | [03_WEBGPU_MLIR_MEGAKERNEL_AND_PROVER.md](docs/engineering/03_WEBGPU_MLIR_MEGAKERNEL_AND_PROVER.md) | WebGPU Compute, MLIR Compiler, Megakernel, and GPU... |
| `engineering` | [04_FORMAL_VERIFICATION_MATRIX_132_PROVERS.md](docs/engineering/04_FORMAL_VERIFICATION_MATRIX_132_PROVERS.md) | Formal Verification Matrix for 132 Prover Artifacts... |
| `engineering` | [05_CHAOS_FMEA_46_AND_SECURITY_THREAT_MODEL.md](docs/engineering/05_CHAOS_FMEA_46_AND_SECURITY_THREAT_MODEL.md) | Chaos FMEA 46 Scenarios and Security Threat Model |
| `engineering` | [06_REPRODUCIBILITY_CI_AND_EPISTEMIC_LEDGER.md](docs/engineering/06_REPRODUCIBILITY_CI_AND_EPISTEMIC_LEDGER.md) | Reproducibility, CI Gates, and Epistemic Verificati... |
| `engineering` | [architecture-overview.md](docs/engineering/architecture-overview.md) | PlanetaryMesh System Architecture Overview |
| `engineering` | [binary-abi-and-wire.md](docs/engineering/binary-abi-and-wire.md) | Frozen Binary SAB ABI and Wire Framing Specification |
| `engineering` | [consensus-transport-and-storage.md](docs/engineering/consensus-transport-and-storage.md) | Consensus, Ring Attention Scheduling, Multi-Path FE... |
| `engineering` | [cryptography-and-mpc.md](docs/engineering/cryptography-and-mpc.md) | Cryptography, MPC Protocols, Post-Quantum PCD, and... |
| `engineering` | [formal-verification-and-fmea.md](docs/engineering/formal-verification-and-fmea.md) | Formal Verification Matrix, 132 Provers, and 46 Cha... |
| `engineering` | [numerics-and-compiler.md](docs/engineering/numerics-and-compiler.md) | Deterministic Numerics, Ternary LUT, PagedKV, and C... |
| `guides/de` | [user-guide.md](docs/guides/de/user-guide.md) | PlanetaryMesh Benutzerhandbuch |
| `guides/en` | [user-guide.md](docs/guides/en/user-guide.md) | PlanetaryMesh User Guide |
| `guides/es` | [user-guide.md](docs/guides/es/user-guide.md) | Guía de Usuario de PlanetaryMesh |
| `guides/id` | [user-guide.md](docs/guides/id/user-guide.md) | Panduan Pengguna PlanetaryMesh |
| `guides/ja` | [user-guide.md](docs/guides/ja/user-guide.md) | PlanetaryMesh ユーザーガイド |
| `guides/zh` | [user-guide.md](docs/guides/zh/user-guide.md) | PlanetaryMesh 用户指南 |
| `root` | [SECURITY.md](SECURITY.md) | Security disclosure policy |
| `root` | [LICENSE](LICENSE) | Dual Apache-2.0 OR MIT license |
| `root` | [Cargo.toml](Cargo.toml) | Workspace manifest (`32` crates) |

</details>

<p align="center">
  <img src="assets/svg/divider_neo.svg" alt="" width="100%">
</p>

<p align="center">
  Authored by Anonymous Author (Independent Systems Contributor). Dual-licensed under Apache-2.0 OR MIT (<a href="LICENSE">LICENSE</a>). Security disclosures: <a href="SECURITY.md">SECURITY.md</a>.
</p>
