<p align="center"><img src="assets/media/hero_orbital.jpg" alt="PlanetaryMesh" width="100%"></p>

<p align="center">
  <code>Release v1.0.0 (6097605)</code>
  &nbsp;&middot;&nbsp;
  <a href="#experimental-status-and-hardware-testing-notice">Hardware Warning</a>
  &nbsp;&middot;&nbsp;
  <a href="#interactive-3d--ascii-web-cockpit">Live Web Cockpit</a>
  &nbsp;&middot;&nbsp;
  <a href="#try-it-on-your-own-machine">Try It On Your Machine</a>
  &nbsp;&middot;&nbsp;
  <a href="#system-architecture">Architecture</a>
  &nbsp;&middot;&nbsp;
  <a href="#verification-evidence-and-proof-ledger">132 Formal Proofs</a>
  &nbsp;&middot;&nbsp;
  <a href="#hardware-testbed-and-bare-metal-benchmarks">Hardware Testbed</a>
  &nbsp;&middot;&nbsp;
  <a href="#release-v100-cryptographic-ledger">Release Ledger</a>
</p>

## Experimental Status and Hardware Testing Notice

> [!WARNING]
> **Experimental research and reference runtime. Not yet validated on physical hardware.**
>
> Apologies up front to anyone hoping to deploy this in production today: PlanetaryMesh `v1.0.0` (pinned at `6097605`) and the active web cockpit on `main` have **not** been tested on physical bare-metal infrastructure yet.
>
> This project is maintained independently with zero outside funding, so there is currently no budget to rent bare-metal multi-ASN VPS clusters, isolate non-VM physical CPUs for 1M-sample Dudect timing audits, run a physical 4-browser GPU lab across vendors (CI executes WebGPU under ANGLE/SwiftShader), or provision an OCaml/opam machine for live `EasyCrypt` execution.
>
> **Proven in Linux VM/CI today** (`Machine-Checked` / `Structural Audit`):
> - `132/132` core formal proofs across 7 provers (`Coq 15`, `Lean 4 31`, `ProVerif 15`, `TLA+ 15`, `Quint 12`, `Verus 21`, `Kani 23`)
> - `290/290` Rust workspace tests (`32` zero-dep crates, `-D warnings`), `46/46` release Chaos FMEA scenarios, `46/46` Naga WGSL checks, `31/31` Zig PQC tests
> - `4/4` Playwright browser matrix specs (under ANGLE/SwiftShader), `0` LLVM constant-time secret taint violations, `0`-bit differential oracle, `19/19` canonical docs
>
> **Still pending physical or external validation** (`Hardware-Pending` / external host):
> 1. Live `EasyCrypt` execution of [`specs/easycrypt/DualLpnPcgAndDpfInd.ec`](specs/easycrypt/DualLpnPcgAndDpfInd.ec) (structural audit only pending an OCaml/opam host)
> 2. Bare-metal isolated-CPU 1M-sample Dudect timing audit ([`bench/dudect_baremetal_1m.c`](bench/dudect_baremetal_1m.c))
> 3. Physical 4-browser WebGPU hardware profiling across NVIDIA, AMD, Apple Silicon, Adreno, and Mali GPUs ([`sim-chaos-fmea/browser-matrix/`](sim-chaos-fmea/browser-matrix/))
> 4. Live 2+ multi-ASN VPS WAN deployment and IPv6 non-fragmenting MTU testing ([`deploy/2vps-multi-asn/`](deploy/2vps-multi-asn/))
>
> Physical hardware validation and iterative fixes will happen as hardware access and funding become available. If you have a spare test computer, desktop or mobile GPU, or two VPS nodes on distinct ASNs, every harness is already in the tree: run it, break things, and open an issue or pull request with raw telemetry.

## Why This Stack Exists

Most distributed inference repos bundle a heavy Python stack, hide an API key behind a neat box diagram, and hope nobody checks the arithmetic or the network assumptions. PlanetaryMesh takes the opposite bet: peer-to-peer WebGPU inference running directly inside isolated browser tabs, with fixed-point deterministic math, post-quantum cryptography, and verifiable execution compiled into a tiny shared-memory runtime so untrusted consumer machines can cooperate without renting cloud GPUs.

The core workspace contains `32` acyclic Rust crates with zero external `crates.io` dependencies, verified on every run by Kahn topological sort ([`scripts/verify_workspace_dag.py`](scripts/verify_workspace_dag.py), `leaf=pm-abi`, `top=sim-chaos-fmea`). All `29` library crates under [`crates/`](crates/) build `#![no_std]` with `alloc`, and `15` core protocol crates enforce `#![forbid(unsafe_code)]`. Residual `unsafe` code is confined to the C-ABI boundary in [`crates/pm-wasm-entry/`](crates/pm-wasm-entry/) and the pointer helper `control_page_from_ptr` in [`crates/pm-abi/src/sab_memory_map.rs`](crates/pm-abi/src/sab_memory_map.rs).

Repository hygiene is intentionally strict. [`scripts/verify_source_hygiene.py`](scripts/verify_source_hygiene.py) rejects `unwrap()`, `expect()`, `panic!()`, `sorry`, `Admitted.`, `kani::assume(`, `native_decide`, and stray source comments across Rust, Zig, WGSL, TypeScript, C, TableGen, Python, and formal specifications. Around that Rust core sit freestanding Zig NIST post-quantum cryptography (`FIPS 203/204/205`), an MLIR `pm-gir` dialect with 5-to-1 megakernel fusion, `46` Naga-validated WGSL compute and render shaders, a frozen `5,115,904`-byte lock-free `SharedArrayBuffer` ABI, and a lazy 3D/ASCII web cockpit strictly under `49,152` B Brotli-11 with `0` B loaded in headless or worker mode.

## Interactive 3D & ASCII Web Cockpit

<p align="center"><img src="assets/media/cockpit_live_demo.gif" alt="PlanetaryMesh live 3D and ASCII web cockpit" width="100%"></p>

<table>
  <tr>
    <td align="center" width="50%" valign="top">
      <img src="assets/media/cockpit_split_ascii.png" alt="PlanetaryMesh Lens 3 split 3D and volumetric ASCII LatticeFold+ prover" width="100%" />
      <br />
      <sub>Lens 3 synchronized <code>3D | ASCII</code> split view with dual <code>AJTAI</code> and <code>2^-102 SOUND</code> gauges.</sub>
    </td>
    <td align="center" width="50%" valign="top">
      <img src="assets/media/cockpit_earth_console.png" alt="PlanetaryMesh Lens 2 3D Earth globe with open WASM and SAB console" width="100%" />
      <br />
      <sub>Lens 2 Earth topology with open <code>&gt;_ Console</code> running live <code>sab</code> and <code>probe</code> calls.</sub>
    </td>
  </tr>
</table>

Everything rendered inside [`packages/ui-cockpit/`](packages/ui-cockpit/) runs locally in the browser with zero external JavaScript or 3D libraries (`48,163` B Brotli-11 across JS, CSS, and WGSL; `0` imports from [`packages/browser-shim/`](packages/browser-shim/)):

- **5 drag-to-orbit 3D lenses (`1..5`)**: Hyperbolic Poincare ball with Sphinx 3-hop comets and `RELAY-07`/`RELAY-14` callouts, procedural 3D Earth continents with orbital rings and great-circle PoP beams, 16-ary `LatticeFold+` pyramid and linked tori, isometric `5,115,904`-byte `CL0..CL31` SAB skyline with SPSC conveyor and `P0/P1/P2` wave planes, and an 8-channel Chaos Oscilloscope waterfall.
- **3D, volumetric Braille/ASCII, and draggable split mode (`A`)**: rasterizes live geometry to Unicode Braille (`U+2800..U+28FF`) and density ramps synchronized with the 3D viewport, plus a draggable split divider (`split 0.15..0.85`).
- **Live WASM/SAB `>_ Console` (`K`)**: invokes real `pm_wasm_entry.wasm` C-ABI exports (`probe`), validates `CL17..CL24` FNV-1a checksums (`sab`), switches lenses/modes/themes, exports telemetry (`export`), and injects 4 fault presets (`fault lora|sybil|mtu|thermal`).
- **Time-Travel Flight Recorder (`Space`, `[`, `]`, `I`)**: scrubs the `16,384`-slot (`64` B/frame) lock-free ring buffer, jumps to prior incidents, and exports PII-free JSON Blobs stamped with `FNV64`.
- **`CL0..CL24` torn-frame monitor & device safety caps**: polls cache lines via `Atomics.load`, renders live card micro-bars, drops torn FNV-1a snapshots, and enqueues SPSC caps for GPU budget (`100..300` us), agents (`1,024..16,384`), VRAM, thermal duty, and bandwidth.
- **Accessibility & portability**: 6-language UI (`en`, `id`, `zh`, `ja`, `es`, `de`), 3 themes (`T`: Gruvbox Dark, Everforest Dark, Gruvbox Light), camera reset (`R`), fault trigger (`F`), WASM probe (`W`), `prefers-reduced-motion` support, and responsive `390x844` mobile layout.

## Live CLI Audit Execution

<p align="center"><img src="assets/media/live_terminal_audit.gif" alt="PlanetaryMesh CLI audit output" width="100%"></p>

## Try It On Your Own Machine

### 1. Prerequisites

- **Required for core runtime & cockpit**: Rust toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml) (`nightly-2026-10-01` with `rust-src`, `clippy`, `wasm32-unknown-unknown`), Node `22+`, `pnpm 10+`, and Python `3.12+`.
- **Optional toolchains**: `zig 0.15.2` (freestanding PQC archive & unit tests), `naga 31.0.1` (WGSL shader checks), `brotli` (size gates), `cc` (C11 Dudect compile check), Nix via [`flake.nix`](flake.nix), Playwright browsers, and formal prover binaries (`coqc`, `lake`, `proverif`, `tlc`, `quint`, `verus`, `cargo-kani`, `easycrypt`).

### 2. Boot the Live 3D / ASCII Web Cockpit (`http://127.0.0.1:4173`)

```bash
pnpm install --no-frozen-lockfile --lockfile=false
pnpm -r build
pnpm run build:wasm
bash scripts/serve_coop_coep_dev.sh
```

`pnpm run build:wasm` runs:

```bash
cargo build --profile wasm-release --target wasm32-unknown-unknown -Z build-std=core,alloc,panic_abort -p pm-wasm-entry
```

Because [`.cargo/config.toml`](.cargo/config.toml) compiles `wasm32-unknown-unknown` with `+atomics`, `--shared-memory`, and `--import-memory`, the browser must load the page from a cross-origin isolated origin. [`scripts/serve_coop_coep_dev.sh`](scripts/serve_coop_coep_dev.sh) serves `http://127.0.0.1:4173` with `Cross-Origin-Opener-Policy: same-origin`, `Cross-Origin-Embedder-Policy: require-corp`, and `Cross-Origin-Resource-Policy: same-origin` so `window.crossOriginIsolated === true` and `SharedArrayBuffer` activates (`Shared (SAB)`, `67 fn` exports). Opening `index.html` directly over `file://` disables `SharedArrayBuffer`.

Note on pure-Rust vs Zig-linked WASM builds: `pnpm run build:wasm` produces the stripped `92,833` B raw / `29,689` B Brotli-11 pure-Rust module (`67` fn exports + imported `env.memory`). Plain `cargo build -p pm-wasm-entry --target wasm32-unknown-unknown --release` also builds (`121,392` B raw / `34,921` B Brotli-11, `67` fn exports). Linking Zig's optional `libpm_crypto.a` archive is handled by [`scripts/build_thinlto_wasm_bundle.sh`](scripts/build_thinlto_wasm_bundle.sh) when `zig 0.15.2` is installed (`build.rs` guards it behind `cfg(pm_crypto_linked)`).

Quick 30-second interactive checklist once `http://127.0.0.1:4173` opens:

1. Confirm the bottom WASM strip reports `Verified`, `Shared (SAB)`, `v1`, `5,115,904`, `67 fn`, and `KV=OK DPF=1 TfT=10000`.
2. Press `1` through `5` to cycle all five 3D lenses, drag to orbit, scroll to zoom, and press `R` to reset the camera.
3. Press `A` to cycle `3D`, `ASCII`, and `SPLIT`, then drag the vertical orange handle in `SPLIT` mode.
4. Press `K` to open `>_ Console` and run `probe`, `sab`, `split 0.60`, and `fault lora` (or click `Inject Fault` / press `F` on Lens 5 to trigger the containment shockwave and `RLN SLASH=1`).
5. Press `T` to cycle themes, test the language selector, scrub the Flight Recorder (`Space`, `[`, `]`, `I`), and click `Export Forensic JSON` to download an `FNV64`-stamped snapshot.

### 3. Run the Full Local Software, Chaos FMEA, and Security Suite

```bash
python3 scripts/verify_workspace_dag.py
python3 scripts/verify_workspace_dag.py
python3 scripts/verify_source_hygiene.py
python3 scripts/verify_docs_style.py
python3 scripts/verify_llvm_ct_secret_taint.py
python3 scripts/verify_aeneas_refinement_manifest.py
python3 scripts/verify_differential_oracle.py
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --release -p sim-chaos-fmea --no-fail-fast
bash scripts/run_full_audit.sh
(cd crypto-zig && zig build test)
pnpm exec playwright test -c sim-chaos-fmea/browser-matrix/playwright.config.ts
```

Note: run `bash scripts/serve_coop_coep_dev.sh` in another terminal (or background it) before running Playwright, and note that `zig build test` requires `zig 0.15.2` on `PATH`. Use `PM_STRICT_PROVERS=1 bash scripts/run_full_audit.sh` on a runner provisioned with every prover binary so missing tools fail instead of skipping.

## System Architecture

```mermaid
flowchart TB
  subgraph L1["1. Ingress and Admission"]
    RLN["pm-rln-dht: PQ-Kademlia 256-bit DHT + ZK-RLN Anti-Sybil"]
    SCHED["pm-scheduler: Tit-for-Tat Accounting (TFT_MAX_PEERS = 64) + Ring Overlap"]
  end

  subgraph L2["2. Post-Quantum Transport and Privacy"]
    ZIG["crypto-zig: ML-KEM-768 + X25519, ML-DSA-65, SLH-DSA-128s"]
    ONION["pm-pq-onion + pm-pq-sig-mixnet: 3-Hop Sphinx + 1,088 B Loopix Frames"]
    FEC["pm-fec-transport: GF(256) 0x11D Cauchy K=64, N=128 (<= 1,152 B < 1,280 B MTU)"]
  end

  subgraph L3["3. Distributed Inference and Compression"]
    MLA["pm-mla-latent: MLA+Q2 28.44x KV (144 B/tok-layer) + 1-bit E8P"]
    EAGLE["pm-eagle-disagg: EAGLE-3 Q24 Tree Decode (M=4, gamma=6, 5.63x) + Disagg Pools"]
    LORA["pm-lora-pir-rag: Rank-16 Q8.24 LoRA Clipping + DPF OPFS-PIR RAG"]
  end

  subgraph L4["4. MLIR and WebGPU Compute"]
    MLIR["compiler/pm-gir-mlir: 5-to-1 Megakernel Fusion (8,000 bps launch reduction)"]
    WGSL["46 WGSL Shaders: 39 uber-kernels + 7 cockpit passes (<= 300 us)"]
  end

  subgraph L5["5. Cryptographic Proof and Folding"]
    PROVER["pm-webgpu-prover: Fp61Ext2 (p = 2^61 - 1) 31+30-bit Limb NTT / SumCheck"]
    FOLD["pm-lattice-pcd: 16-Ary LatticeFold+ (d=5, 1,048,576 leaves, q=3329, |c|<=1664)"]
    CHECK["Freivalds 2^-101.9972 + LogUp 2^-100.4262 + 4-Ary HyperNova/WHIR"]
  end

  subgraph L6["6. Lock-Free Browser Runtime"]
    ABI["pm-abi + pm-wasm-entry: 5,115,904 B 128B-Aligned SAB (CL0..CL31), 67 fn exports"]
    UI["browser-shim + ui-cockpit: 131 KB SPSC, 16,384x64 B Ring, 0 B headless UI"]
  end

  RLN --> SCHED --> ZIG --> ONION --> FEC
  FEC --> MLA --> EAGLE --> LORA
  MLA --> MLIR --> WGSL
  EAGLE --> MLIR
  LORA --> MLIR
  WGSL --> PROVER --> FOLD --> CHECK
  CHECK --> ABI --> UI
  WGSL -.->|"N-2 timestamp-query <= 300 us"| UI
```

### Mathematical and Geometric Reference Gallery

<table>
  <tr>
    <td align="center" width="50%" valign="top">
      <img src="assets/media/hyperbolic_honeycomb.gif" alt="Raytraced 3D {7,3,3} hyperbolic honeycomb inside the Poincare ball" width="280" />
      <br />
      <strong>Hyperbolic Mesh Layout</strong>
      <br />
      <sub>Negative curvature expands neighborhood capacity exponentially, matching the Mobius projection in <a href="packages/ui-cockpit/shaders/pass_07_hyperbolic_mesh_10k.wgsl"><code>pass_07_hyperbolic_mesh_10k.wgsl</code></a> under the <code>&lt;= 300</code> us GPU frame governor.</sub>
    </td>
    <td align="center" width="50%" valign="top">
      <img src="assets/media/orbital_constellation.gif" alt="Rotating Blue Marble Earth visualization" width="280" />
      <br />
      <strong>Loopix and PQ-Onion Routing</strong>
      <br />
      <sub>Wide-area relay traffic across hostile ASNs uses hybrid <code>ML-KEM-768</code> + <code>X25519</code> ratchets, 3-hop Sphinx encapsulation, fixed <code>1,088</code> B Loopix Poisson frames, and GF(256) <code>0x11D</code> Cauchy FEC.</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%" valign="top">
      <img src="assets/media/hopf_fibration_3sphere.gif" alt="Stereographic projection of Hopf fibration circles in the 3-sphere" width="280" />
      <br />
      <strong>Ring Fibers and Recursive Folding</strong>
      <br />
      <sub>Linked fiber geometry in <i>S</i><sup>3</sup> echoes 16-ary <code>LatticeFold+</code> Ajtai module folding over <code>q = 3,329</code>, <code>n = 256</code> (<code>1,048,576</code> leaves at depth <code>5</code>) and two-limb <code>Fp61Ext2</code> WebGPU NTT/SumCheck proving.</sub>
    </td>
    <td align="center" width="50%" valign="top">
      <img src="assets/media/voronoi_mesh_partition.gif" alt="Euclidean Voronoi spatial cell growth animation" width="280" />
      <br />
      <strong>PQ-Kademlia and MLA Partitioning</strong>
      <br />
      <sub>Nearest-neighbor region carving mirrors <code>256</code>-bit ML-DSA-bound Kademlia routing buckets (<code>k = 20, alpha = 3</code>), <code>1</code>-bit E8P codebook placement, and <code>MLA+Q2</code> latent KV cache sharding.</sub>
    </td>
  </tr>
</table>

### Cryptographic Soundness, Inference, and Wire Bounds

| Mechanism | Locked Parameter / Bound | Scope Tag | Notes |
| :--- | :--- | :--- | :--- |
| Bilinear Freivalds check | `2^-101.9972` soundness error | `Analytic Bound` | Two-sided check over `Fp61Ext2` (`p = 2^61 - 1`) |
| LogUp lookup argument | `2^-100.4262` soundness error | `Analytic Bound` | Nonlinear LUT verification |
| Base & extension field | `Fp61 = 2^61 - 1`, `Fp61Ext2` | `Machine-Checked` | Two-limb `31+30`-bit GPU NTT & SumCheck |
| 16-ary `LatticeFold+` PCD | `d = 5`, `1,048,576` leaves, `q = 3,329`, `\|c\| <= 1,664` | `Machine-Checked` | Ajtai centered infinity-norm rejection |
| 4-ary HyperNova + WHIR PCD | `NU_PCD = 10`, `N = 1,024`, `<= 26,000` B | `Analytic Bound` | `20`-bit PoW, `3`-round rate shrinking |
| `MLA+Q2` latent KV cache | `28.44x` compression (`144` B/tok-layer) | `Analytic Bound` | Paired with `1`-bit E8P codebook |
| `EAGLE-3` Q24 tree decode | `5.63x` speedup (`M = 4`, `gamma = 6`) | `Analytic Bound` | Exact Q24 rollback on draft mismatch |
| MLIR `pm-gir` megakernel | `5 -> 1` fusion (`8,000` bps launch reduction) | `Analytic Bound` | Shared memory capped at `16,384` B |
| IPv6-safe authenticated frame | `<= 1,152` B (`32` B BE hdr + `<= 1,120` B body) | `Machine-Checked` | `128` B margin under `1,280` B IPv6 Min MTU |
| Loopix mixnet frame | `1,088` B fixed | `Analytic Bound` | `32` B wire hdr + `32` B cell hdr + `1,024` B body |
| Multipath erasure coding | `GF(256)` poly `0x11D`, Cauchy `K = 64`, `N = 128` | `Analytic Bound` | `P_fail = 7.068e-7` under burst loss |

### Live Measured Brotli-11 and Runtime Budgets (on `HEAD`)

Measured directly with `brotli -q 11` matching [`.github/workflows/polyglot-thinlto-size-gate.yml`](.github/workflows/polyglot-thinlto-size-gate.yml):

| Surface | Raw Bytes | Brotli-11 Bytes | Hard Ceiling | Utilization |
| :--- | ---: | ---: | ---: | :--- |
| `pm_wasm_entry.wasm` (`wasm-release`, pure Rust, stripped) | `92,833` B | `29,689` B | `352,256` B | `8.43%` (`67` fn exports + imported `memory`) |
| `pm_wasm_entry.wasm` (`release`, pure Rust) | `121,392` B | `34,921` B | `352,256` B | `9.91%` (`67` fn exports; `34,920` B in baseline CI receipt) |
| `@planetarymesh/browser-shim` (`21` `.js` files) | `66,501` B | `12,090` B | `18,432` B | `65.59%` (`0` imports from `ui-cockpit`) |
| Core Combined (`wasm-release` + `browser-shim`) | `159,334` B | `41,779` B | `370,688` B | `11.27%` (`362` KiB gate) |
| Core Combined (`release` + `browser-shim`) | `187,893` B | `47,011` B | `370,688` B | `12.68%` (`362` KiB gate) |
| `@planetarymesh/ui-cockpit` (`17` `.js` + `.css` + `7` `.wgsl`) | `192,426` B | `48,163` B | `49,152` B | `97.99%` (`145,916` B JS, `12,207` B CSS, `34,303` B WGSL; **`0` B headless**) |
| `SharedArrayBuffer` layout | `5,115,904` B | n/a | `5,115,904` B | Frozen `1,249` pages (`4,096` B), `128` B aligned `CL0..CL31` |
| WebGPU cockpit frame governor | n/a | n/a | `300` us | `6`-pass N-2 `timestamp-query` (`18+34+68+74+58+48` us) |

## Verification Evidence and Proof Ledger

Every line below separates what ran through a compiler, solver, or proof assistant (`Machine-Checked`), what ran through static scripts (`Structural Audit`), and what still waits for physical hardware or an external host (`Hardware-Pending`).

### Master Verification Matrix

| Suite / Gate | Version | Observed Result | Scope Tag | Details |
| :--- | :--- | :--- | :--- | :--- |
| Coq | `8.16.1` | `15/15` | `Machine-Checked` | `specs/coq/*.v`, `0` `Admitted.`, `ExtractionToLlvmIr.v` compiled last |
| Lean 4 (core only) | `4.20.0` | `31/31` | `Machine-Checked` | `specs/lean4/PlanetaryMesh/**/*.lean` (excl. `lakefile.lean`), `0` `sorry`, no Mathlib |
| ProVerif | `2.05` | `15/15` | `Machine-Checked` | `specs/proverif/*.pv`, `RESULT` present, `0` falsified queries |
| TLA+ (`TLC2`) | `1.8.0` | `15/15` | `Machine-Checked` | `specs/tla/*.tla`, `0` deadlocks/invariant violations (`EndToEndMeshLiveness.tla`: `1,041` states / `306` distinct) |
| Quint | `0.35.0` | `12/12` | `Machine-Checked` | `specs/quint/*.qnt`, `typecheck` + `run --invariant=invAll` |
| Verus + Z3 | `0.2026.12.13` / `4.16.0` | `21/21` (`441` verified items) | `Machine-Checked` | `crates/*/proofs/verus_*.rs`, `0` errors |
| Kani + CBMC | `0.68.0` / `6.11.0` | `23/23` files (`17` crates, `98` harnesses) | `Machine-Checked` | `crates/*/proofs/kani_*.rs`, `0` `kani::assume` |
| Rust Clippy & Tests | `nightly-2026-10-01` | `0` warnings, `290/290` tests | `Machine-Checked` | `32/32` crates (`0` external deps), `-D warnings` |
| Chaos FMEA (`--release`) | `sim-chaos-fmea` | `46/46` | `Machine-Checked` | All `F01..F46` scenarios under `cargo test --release -p sim-chaos-fmea --no-fail-fast` |
| WGSL Shader Validation | `naga 31.0.1` | `46/46` | `Machine-Checked` | `39` uber-kernels + `7` cockpit shaders incl. `pass_07_hyperbolic_mesh_10k.wgsl` |
| Freestanding Zig Crypto | `0.15.2` | `31/31` | `Machine-Checked` | `27` `.zig` + `4` `.ll` under `crypto-zig/` (FIPS 203 `2/2`, FIPS 205 `2/2`) |
| Playwright Browser Matrix | `1.56.1` | `4/4` projects (ANGLE/SwiftShader) | `Machine-Checked` | `chromium-dawn`, `firefox-wgpu`, `mobile-tbdr`, `webkit-metal` ([`sim-chaos-fmea/browser-matrix/`](sim-chaos-fmea/browser-matrix/)) |
| LLVM IR CT Secret Taint | Python script | `4 .ll / 10 fns / 23 .zig / 0 violations` | `Structural Audit` | [`scripts/verify_llvm_ct_secret_taint.py`](scripts/verify_llvm_ct_secret_taint.py) (public-CRT `@mod` note below) |
| Aeneas Refinement Manifest | Python script | `7` crates / `28` unique files / `0` missing | `Structural Audit` | [`scripts/verify_aeneas_refinement_manifest.py`](scripts/verify_aeneas_refinement_manifest.py), SHA-256 `4cb699fb57b960e5c0c84179d35727e64e8f27763c0af38adcb75ef3ef6c1148` |
| Differential Oracle | Python / Zig | `0`-bit diff (`zig_live_pass` with Zig) | `Structural Audit` | [`scripts/verify_differential_oracle.py`](scripts/verify_differential_oracle.py); reports `zig=python_ref_only` without `zig` |
| Hygiene, DAG & Docs | Python scripts | `19/19` docs, `0` comments/tokens | `Structural Audit` | [`verify_workspace_dag.py`](scripts/verify_workspace_dag.py), [`verify_source_hygiene.py`](scripts/verify_source_hygiene.py), [`verify_docs_style.py`](scripts/verify_docs_style.py) |
| EasyCrypt Game-Hopping | `easycrypt` | `177` lines, `16` decls, `0` `admit`/`abort` | `Structural Audit` | [`specs/easycrypt/DualLpnPcgAndDpfInd.ec`](specs/easycrypt/DualLpnPcgAndDpfInd.ec), pending OCaml/opam host |
| Physical Hardware Matrix | Bare metal / VPS / GPUs | Not run | `Hardware-Pending` | [`bench/dudect_baremetal_1m.c`](bench/dudect_baremetal_1m.c), physical 4-browser GPUs, [`deploy/2vps-multi-asn/`](deploy/2vps-multi-asn/) |

Explicit disclosure on the two public-CRT Zig helpers outside the constant-time key-handling scan list: [`crypto-zig/src/fields/dyadic_phi_rotate61.zig`](crypto-zig/src/fields/dyadic_phi_rotate61.zig) line `29` and [`crypto-zig/src/fields/garner_mrc_signed.zig`](crypto-zig/src/fields/garner_mrc_signed.zig) line `65` use `@mod` on public moduli with no secret key material.

### Clickable Proof Highlights

| Prover | File | What It Establishes |
| :--- | :--- | :--- |
| Coq | [`specs/coq/AjtaiModuleHomomorphism.v`](specs/coq/AjtaiModuleHomomorphism.v) | Ajtai lattice module commitment homomorphism over `q = 3,329, n = 256` |
| Coq | [`specs/coq/ZeroSpecGapRefinement.v`](specs/coq/ZeroSpecGapRefinement.v) | Branchless `Fp61` addition, arithmetic `ct_select`, two-limb packing injectivity, transitive `Refines` |
| Coq | [`specs/coq/ExtractionToLlvmIr.v`](specs/coq/ExtractionToLlvmIr.v) | Fiat-Crypto extraction driver (compiled last in Coq ordering) |
| Lean 4 | [`specs/lean4/PlanetaryMesh/Verify/LatticeFold16ArySoundness.lean`](specs/lean4/PlanetaryMesh/Verify/LatticeFold16ArySoundness.lean) | 16-ary `LatticeFold+` soundness and Ajtai norm constraints |
| Lean 4 | [`specs/lean4/PlanetaryMesh/Verify/GlobalAbiAndBudgetInvariants.lean`](specs/lean4/PlanetaryMesh/Verify/GlobalAbiAndBudgetInvariants.lean) | `5,115,904` B SAB closure, `CL17..CL24` alignment/disjointness, IPv6 MTU bound, inventory closure |
| Lean 4 | [`specs/lean4/PlanetaryMesh/Verify/ZeroSpecGapRefinement.lean`](specs/lean4/PlanetaryMesh/Verify/ZeroSpecGapRefinement.lean) | Core-only proof of `ctSelectArith_eq_ctSelect`, `fp61AddBranchless_eq_mod`, carry-fold modulo `P61` |
| ProVerif | [`specs/proverif/hybrid_mlkem768_onion_unlinkability.pv`](specs/proverif/hybrid_mlkem768_onion_unlinkability.pv) | Hybrid `ML-KEM-768` + `X25519` 3-hop Sphinx onion unlinkability |
| TLA+ | [`specs/tla/EndToEndMeshLiveness.tla`](specs/tla/EndToEndMeshLiveness.tla) | Pipeline ordering, no unproved SAB commit, forensic count bound, slashed-node exclusion |
| Quint | [`specs/quint/tit_for_tat_accounting.qnt`](specs/quint/tit_for_tat_accounting.qnt) | Integer credit conservation, debt cap, and throttling (`invAll`) |
| Verus | [`crates/pm-abi/proofs/verus_sab_cl17_cl24_invariants.rs`](crates/pm-abi/proofs/verus_sab_cl17_cl24_invariants.rs) | `36` region-pair + `28` `CL17..CL24`-pair disjointness checks and magic injectivity |
| Verus | [`crates/pm-verify-adversarial/proofs/verus_zero_spec_gap_refinement.rs`](crates/pm-verify-adversarial/proofs/verus_zero_spec_gap_refinement.rs) | Constant-time `exec_ct_select_u64` (`bit_vector`), `exec_fp61_add_canonical`, `exec_saturating_credit_add` |
| Kani | [`crates/pm-scheduler/proofs/kani_tit_for_tat_accounting.rs`](crates/pm-scheduler/proofs/kani_tit_for_tat_accounting.rs) | Conservation, `u64::MAX` overflow freedom, free-rider throttling, monotonic redemption (`unwind(66)`) |
| Kani / Verus | [`crates/pm-wgsl-jit/proofs/`](crates/pm-wgsl-jit/proofs/) | Runtime WGSL validation and specialization bounds safety |
| EasyCrypt | [`specs/easycrypt/DualLpnPcgAndDpfInd.ec`](specs/easycrypt/DualLpnPcgAndDpfInd.ec) | Two-party DPF share hiding and Dual-LPN PCG 3-game hop bound (pending OCaml/opam host) |

## Hardware Testbed and Bare-Metal Benchmarks

If you have spare silicon, real GPUs, or two inexpensive VPS instances on separate ASNs, these harnesses are ready to run out of the tree. Raw failures are just as valuable as passing logs.

### 1. Bare-Metal CPU Constant-Time Timing (`bench/dudect_baremetal_1m.c`)

Run on a non-virtualized physical CPU with turbo boost / dynamic scaling disabled (or `performance` governor pinned) and background daemons stopped to avoid hypervisor timing noise:

```bash
cc -O2 -std=c11 -Wall -Wextra -Werror bench/dudect_baremetal_1m.c -lm -o /tmp/dudect_1m
taskset -c 2 /tmp/dudect_1m
```

- Measures `1,000,000` fixed-vs-random samples (`500,000` per class) across Montgomery reduction, Barrett reduction, `ct_compress_10`, and `ct_gf256_mul` using `rdtscp` (x86-64) or `cntvct_el0` (arm64).
- Pass criterion: Welch's `|t| < 4.5`. Report the exact `t`-value, CPU model, microcode, governor, and OS kernel even if it fails.

### 2. Physical 4-Browser WebGPU Hardware Profiling

Run against `bash scripts/serve_coop_coep_dev.sh` on real NVIDIA, AMD, Apple Silicon, Adreno, or Mali GPUs (Chromium, Firefox, Safari/WebKit, mobile TBDR):

- Verify `navigator.gpu.requestAdapter()` returns a hardware adapter rather than a software fallback (`SwiftShader` / `WARP`).
- Check whether `timestamp-query` is granted on `GPUAdapter.features` and whether the cockpit status pill flips to `WebGPU Active (HW Timestamp Ready)`.
- Measure real steady-state 6-pass GPU duration against the `<= 300` us budget and record any adapter loss, TDR event, or mobile thermal throttling.
- Re-run the Playwright specs against the live server without SwiftShader overrides when testing desktop browsers.

### 3. Multi-ASN VPS WAN Test (`deploy/2vps-multi-asn/`)

[`deploy/2vps-multi-asn/`](deploy/2vps-multi-asn/) holds the reference [`Caddyfile`](deploy/2vps-multi-asn/Caddyfile) (HTTP/1/2/3 with COOP/COEP/CORP, HSTS, strict CSP, stripped `Server` header) and hardened [`edge-rendezvous.service`](deploy/2vps-multi-asn/edge-rendezvous.service) for [`packages/edge-rendezvous/`](packages/edge-rendezvous/):

- Deploy across 2+ VPS nodes in distinct ASNs.
- Verify non-fragmenting IPv6 transmission of `1,152`-byte authenticated wire frames (under `1,280` B IPv6 Min MTU).
- Record 3-hop PQ-Onion round-trip latency, NAT hole-punch success rate, and GF(256) `0x11D` Cauchy FEC (`K = 64, N = 128`) recovery under synthetic or natural packet bursts.

### 4. Live `EasyCrypt` and Independent 132-Prover Cold-Start Run

On a host provisioned with OCaml/opam + `easycrypt` and the remaining 7 provers:

```bash
easycrypt specs/easycrypt/DualLpnPcgAndDpfInd.ec
PM_STRICT_PROVERS=1 bash scripts/run_full_audit.sh
```

### 5. Community Telemetry Report Template

When opening a GitHub Issue or PR with hardware results, include:

- **Commit SHA**: output of `git rev-parse HEAD`
- **Hardware & OS**: CPU model / core count / governor, GPU model / driver, RAM, OS kernel, hypervisor (if any)
- **Browser / Toolchain**: exact versions of browser(s), `rustc`, `zig`, `cc`, `node`, `pnpm`, `easycrypt`
- **Command & Raw Output**: exact command line, exit code, Welch's `|t|`, GPU pass microseconds, `adapter.info`, RTT/loss/MTU numbers, and any errors or crashes
- **Artifacts**: attach logs or screenshots free of personal paths, tokens, or IP addresses

## Engineering Dossiers

<details>
<summary><strong>1. All 32 Acyclic Zero-Dependency Crates (Kahn DAG)</strong></summary>

<br />

| Crate | Path | Role |
| :--- | :--- | :--- |
| `pm-abi` | [`crates/pm-abi/`](crates/pm-abi/) | Frozen `5,115,904` B SAB layout (`CL0..CL31`), IPv6-safe `1,152` B wire framing |
| `pm-numerics` | [`crates/pm-numerics/`](crates/pm-numerics/) | RNS-4/5/8 CRT, Garner MRC, Minami-Ozaki splitting, Q8.24 Remez, 3-bin superaccumulator |
| `pm-tlsf-vram` | [`crates/pm-tlsf-vram/`](crates/pm-tlsf-vram/) | Deterministic O(1) TLSF VRAM allocator with `12.5%` CoW ceiling |
| `pm-telemetry-lockfree` | [`crates/pm-telemetry-lockfree/`](crates/pm-telemetry-lockfree/) | Wait-free CAS swap and lock-free SPSC shadow ring |
| `pm-profiler` | [`crates/pm-profiler/`](crates/pm-profiler/) | Deterministic cycle, roofline, and phase telemetry profiler |
| `pm-zk-sumcheck` | [`crates/pm-zk-sumcheck/`](crates/pm-zk-sumcheck/) | Multilinear SumCheck, LogUp lookups, two-sided bilinear Freivalds |
| `pm-recursive-ivc` | [`crates/pm-recursive-ivc/`](crates/pm-recursive-ivc/) | Epoch IVC folding and NTT utilities |
| `pm-pcd-hypernova` | [`crates/pm-pcd-hypernova/`](crates/pm-pcd-hypernova/) | 4-ary HyperNova CCS (`NU_PCD = 10, N = 1024`) + 3-round WHIR PCD |
| `pm-lattice-pcd` | [`crates/pm-lattice-pcd/`](crates/pm-lattice-pcd/) | 16-ary `LatticeFold+` Ajtai module commitment (`q = 3,329, n = 256, 4x8` matrix) |
| `pm-mpc-rss` | [`crates/pm-mpc-rss/`](crates/pm-mpc-rss/) | 3-party replicated secret sharing over `Fp61` and `Fp61Ext2` |
| `pm-mpc-pcg` | [`crates/pm-mpc-pcg/`](crates/pm-mpc-pcg/) | Dishonest-majority `n`-party Dual-LPN PCG-MPC (`n in [3, 16], t = n - 1`) |
| `pm-mpc-fss` | [`crates/pm-mpc-fss/`](crates/pm-mpc-fss/) | DCF/DPF Function Secret Sharing, silent OT, and 1-RTT nonlinear splines |
| `pm-ternary-kv` | [`crates/pm-ternary-kv/`](crates/pm-ternary-kv/) | 5-trit BitNet (`3^5 = 243`), 81-entry LUT-4 GEMV, Q2/E8 PagedKV, fused megakernel specializer |
| `pm-mla-latent` | [`crates/pm-mla-latent/`](crates/pm-mla-latent/) | MLA Q2 latent KV (`144` B/tok-layer, `28.44x`), 1-bit E8P codebook, 2D Ring-Torus planner |
| `pm-eagle-disagg` | [`crates/pm-eagle-disagg/`](crates/pm-eagle-disagg/) | EAGLE-3 Q24 tree speculative verifier (`M = 4, gamma = 6, 5.63x`) + disaggregated KV router |
| `pm-webgpu-prover` | [`crates/pm-webgpu-prover/`](crates/pm-webgpu-prover/) | Two-limb `31+30`-bit `Fp61`/`Fp61Ext2` GPU NTT, degree-4 SumCheck, batched BLAKE3 Merkle |
| `pm-pq-onion` | [`crates/pm-pq-onion/`](crates/pm-pq-onion/) | Hybrid `ML-KEM-768` + `X25519` ratchet, 3-hop Sphinx onion, GF(256) `0x11D` Cauchy FEC |
| `pm-pq-sig-mixnet` | [`crates/pm-pq-sig-mixnet/`](crates/pm-pq-sig-mixnet/) | `ML-DSA-65`, `SLH-DSA-128s`, and fixed `1,088` B Loopix Poisson mixnet |
| `pm-rln-dht` | [`crates/pm-rln-dht/`](crates/pm-rln-dht/) | ZK-RLN epoch double-signal slashing and `256`-bit PQ-Kademlia DHT (`k = 20, alpha = 3`) |
| `pm-lora-pir-rag` | [`crates/pm-lora-pir-rag/`](crates/pm-lora-pir-rag/) | Rank-16 federated LoRA MPC adapter, Q8.24 L2 Byzantine clipping, OPFS DPF-PIR RAG |
| `pm-moe-router` | [`crates/pm-moe-router/`](crates/pm-moe-router/) | Sparse MoE expert routing with capacity conservation |
| `pm-opfs-dag` | [`crates/pm-opfs-dag/`](crates/pm-opfs-dag/) | `280` KiB dual-aligned OPFS chunk DAG with LRC `(8, 4, 2)` and PoSt challenges |
| `pm-consensus-dag` | [`crates/pm-consensus-dag/`](crates/pm-consensus-dag/) | DAG-BFT committee control plane |
| `pm-fec-transport` | [`crates/pm-fec-transport/`](crates/pm-fec-transport/) | Banded RLNC over GF(256) with coupled OLIA congestion control |
| `pm-overlay-p2p` | [`crates/pm-overlay-p2p/`](crates/pm-overlay-p2p/) | NAT traversal FSM and overlay routing |
| `pm-scheduler` | [`crates/pm-scheduler/`](crates/pm-scheduler/) | Ring Attention overlap, EWMA pre-migration, FedNova DiLoCo, integer Tit-for-Tat ledger |
| `pm-verify-adversarial` | [`crates/pm-verify-adversarial/`](crates/pm-verify-adversarial/) | Two-level bisection dispute game and sleeper-cohort defense |
| `pm-wgsl-jit` | [`crates/pm-wgsl-jit/`](crates/pm-wgsl-jit/) | Runtime WGSL validation and specialization |
| `pm-wasm-entry` | [`crates/pm-wasm-entry/`](crates/pm-wasm-entry/) | ThinLTO `wasm32-unknown-unknown` C-ABI facade exporting `67` functions (`68` incl. `memory`) |
| `edge-rendezvous` | [`packages/edge-rendezvous/`](packages/edge-rendezvous/) | Dual-STUN PQ rendezvous relay (`Hardware-Pending` VPS kit) |
| `sim-chaos-fmea` | [`sim-chaos-fmea/`](sim-chaos-fmea/) | Adversarial network emulator, deterministic clock injector, 100K harness, `46` FMEA binaries |
| `bench` | [`bench/`](bench/) | Freivalds, GF(256) SIMD, SAB false sharing, and C11 `dudect_baremetal_1m.c` microbenchmarks |

Outside Cargo: [`crypto-zig/`](crypto-zig/) (freestanding Zig `0.15.2`, `27` `.zig` + `4` `.ll`), [`compiler/pm-gir-mlir/`](compiler/pm-gir-mlir/) (MLIR `19.1.7` `pm-gir` dialect + TableGen passes), [`wit/`](wit/) (`7` WIT definitions), [`packages/browser-shim/`](packages/browser-shim/), [`packages/ui-cockpit/`](packages/ui-cockpit/), and [`deploy/2vps-multi-asn/`](deploy/2vps-multi-asn/).

</details>

<details>
<summary><strong>2. Frozen 5,115,904-Byte SharedArrayBuffer Memory Map (CL0..CL31)</strong></summary>

<br />

Total allocation: `5,115,904` bytes (`1,249` pages of `4,096` bytes, `1,278,976` `i32` words). Exact partition closure: `4,096 + 131,072 + 1,048,576 + 3 * 1,310,720 = 5,115,904`.

| Region | Byte Range | `i32` Index Range | Size (B) | Magic / Layout |
| :--- | :--- | :--- | :--- | :--- |
| `CL0..CL4` | `0..639` | `0..159` | `640` | `0x504D5342` (`PMSB`): plane state, SPSC pointers, Flight Recorder head/wrap, histogram control |
| `CL5..CL8` | `640..1,151` | `160..287` | `512` | `0x504D4532` (`PME2`): extended transport, verification, and scheduling telemetry |
| `CL9..CL12` | `1,152..1,663` | `288..415` | `512` | `0x504D4533` (`PME3`): indirect queue, MoE, RSS-MPC, and LRC control |
| `CL13` | `1,664..1,791` | `416..447` | `128` | `0x504D4534` (`PME4`): Dual-LPN PCG-MPC and SPDZ |
| `CL14` | `1,792..1,919` | `448..479` | `128` | `0x504D484E` (`PMHN`): 4-ary HyperNova CCS and WHIR PCD |
| `CL15` | `1,920..2,047` | `480..511` | `128` | `0x504D544B` (`PMTK`): ternary LUT-4, PagedKV, Subgroups |
| `CL16` | `2,048..2,175` | `512..543` | `128` | `0x504D5051` (`PMPQ`): `ML-KEM-768`, Sphinx onion, multipath FEC |
| `CL17` | `2,176..2,303` | `544..575` | `128` | `0x504D4D4C` (`PMML`): MLA Q2 latent KV, E8P, 2D Ring-Torus |
| `CL18` | `2,304..2,431` | `576..607` | `128` | `0x504D4750` (`PMGP`): WebGPU NTT, SumCheck deg-4, BLAKE3 Merkle |
| `CL19` | `2,432..2,559` | `608..639` | `128` | `0x504D4547` (`PMEG`): EAGLE-3 tree speculative decode and disaggregated KV |
| `CL20` | `2,560..2,687` | `640..671` | `128` | `0x504D4653` (`PMFS`): MPC-FSS DCF, 1-RTT splines, silent OT |
| `CL21` | `2,688..2,815` | `672..703` | `128` | `0x504D4453` (`PMDS`): `ML-DSA-65`, `SLH-DSA-128s`, Loopix mixnet |
| `CL22` | `2,816..2,943` | `704..735` | `128` | `0x504D524C` (`PMRL`): PQ-Kademlia DHT and ZK-RLN slashing |
| `CL23` | `2,944..3,071` | `736..767` | `128` | `0x504D4C46` (`PMLF`): fused megakernel and 16-ary `LatticeFold+` Ajtai PCD |
| `CL24` | `3,072..3,199` | `768..799` | `128` | `0x504D4C50` (`PMLP`): federated LoRA MPC and OPFS DPF-PIR RAG |
| `CL25..CL31` | `3,200..4,095` | `800..1,023` | `896` | `7` cache lines reserved free for future ABI extensions |
| SPSC Ring | `4,096..135,167` | `1,024..33,791` | `131,072` | `4,096` slots x `32` B |
| Flight Recorder | `135,168..1,183,743` | `33,792..295,935` | `1,048,576` | `16,384` frames x `64` B (`273.07` s at `60` Hz) |
| Render Plane 0 | `1,183,744..2,494,463` | `295,936..623,615` | `1,310,720` | `65,536` nodes x `16` B + `16,384` arcs x `16` B |
| Render Plane 1 | `2,494,464..3,805,183` | `623,616..951,295` | `1,310,720` | Triple-buffered render plane |
| Render Plane 2 | `3,805,184..5,115,903` | `951,296..1,278,975` | `1,310,720` | Triple-buffered render plane |

Each `CL17..CL24` record (`SabCl17To24Line` in [`crates/pm-abi/src/sab_ext_cl17_cl24.rs`](crates/pm-abi/src/sab_ext_cl17_cl24.rs)) stores `magic` (`word[0]`), schema version `1` (`word[1]`), `20` payload words (`words[2..22]`), a little-endian FNV-1a 32-bit checksum over `words[0..22]` (`word[22]`, basis `0x811C9DC5`, prime `0x01000193`), and zero-padded `words[23..32]`. [`packages/ui-cockpit/src/sab_cl17_cl24_reader.ts`](packages/ui-cockpit/src/sab_cl17_cl24_reader.ts) reads via `Atomics.load` and drops any torn snapshot where magic, version, or FNV-1a disagrees.

</details>

<details>
<summary><strong>3. Per-Crate Kani Verification Breakdown (17 Crates, 23 Files, 98/98 Harnesses)</strong></summary>

<br />

| Crate | Proof Directory | Files | Harnesses | `kani::assume` |
| :--- | :--- | ---: | ---: | ---: |
| `pm-abi` | [`crates/pm-abi/proofs/`](crates/pm-abi/proofs/) | `1` | `7` | `0` |
| `pm-fec-transport` | [`crates/pm-fec-transport/proofs/`](crates/pm-fec-transport/proofs/) | `3` | `6` | `0` |
| `pm-lattice-pcd` | [`crates/pm-lattice-pcd/proofs/`](crates/pm-lattice-pcd/proofs/) | `1` | `5` | `0` |
| `pm-mla-latent` | [`crates/pm-mla-latent/proofs/`](crates/pm-mla-latent/proofs/) | `1` | `6` | `0` |
| `pm-mpc-fss` | [`crates/pm-mpc-fss/proofs/`](crates/pm-mpc-fss/proofs/) | `1` | `6` | `0` |
| `pm-mpc-pcg` | [`crates/pm-mpc-pcg/proofs/`](crates/pm-mpc-pcg/proofs/) | `1` | `3` | `0` |
| `pm-mpc-rss` | [`crates/pm-mpc-rss/proofs/`](crates/pm-mpc-rss/proofs/) | `1` | `5` | `0` |
| `pm-numerics` | [`crates/pm-numerics/proofs/`](crates/pm-numerics/proofs/) | `3` | `15` | `0` |
| `pm-opfs-dag` | [`crates/pm-opfs-dag/proofs/`](crates/pm-opfs-dag/proofs/) | `2` | `8` | `0` |
| `pm-pcd-hypernova` | [`crates/pm-pcd-hypernova/proofs/`](crates/pm-pcd-hypernova/proofs/) | `1` | `3` | `0` |
| `pm-rln-dht` | [`crates/pm-rln-dht/proofs/`](crates/pm-rln-dht/proofs/) | `1` | `6` | `0` |
| `pm-scheduler` | [`crates/pm-scheduler/proofs/`](crates/pm-scheduler/proofs/) | `2` | `8` | `0` |
| `pm-tlsf-vram` | [`crates/pm-tlsf-vram/proofs/`](crates/pm-tlsf-vram/proofs/) | `1` | `3` | `0` |
| `pm-verify-adversarial` | [`crates/pm-verify-adversarial/proofs/`](crates/pm-verify-adversarial/proofs/) | `1` | `3` | `0` |
| `pm-webgpu-prover` | [`crates/pm-webgpu-prover/proofs/`](crates/pm-webgpu-prover/proofs/) | `1` | `6` | `0` |
| `pm-wgsl-jit` | [`crates/pm-wgsl-jit/proofs/`](crates/pm-wgsl-jit/proofs/) | `1` | `3` | `0` |
| `pm-zk-sumcheck` | [`crates/pm-zk-sumcheck/proofs/`](crates/pm-zk-sumcheck/proofs/) | `1` | `5` | `0` |
| **Total (`17` crates)** | `crates/*/proofs/kani_*.rs` | **`23`** | **`98`** | **`0`** |

</details>

<details>
<summary><strong>4. 46-Scenario Chaos FMEA Fault Catalog (F01..F46)</strong></summary>

<br />

All `46` integration test binaries under [`sim-chaos-fmea/scenarios/`](sim-chaos-fmea/scenarios/) pass deterministically in `--release` mode with zero panics and fail-closed rejection:

| Domain | Count | Covered Faults |
| :--- | ---: | :--- |
| Numerics, GPU stability, and frame budget | `3` | RNS vs Minami-Ozaki outliers, TDR/jetsam bank conflicts, `300` us 4K DPI frame overrun |
| Partitions, clocks, FEC, and handoffs | `5` | 50% partition + 100K flash crowd, NTP/dcSCTP bloat, RLNC pollution, 0-RTT Wi-Fi/5G handoff, 30% burst-loss FEC |
| Memory, FedNova, thermal, MoE, and Ring | `6` | `12.5%` CoW OOM + multi-tab collision, heterogeneous FedNova steps, thermal hedge storms, indirect queue saturation, MoE hotspot churn, mid-prefix Ring Attention churn |
| Adversarial proofs, BFT, and Sybils | `6` | Freivalds collusion, 6-round bisection griefing, 500-node sleeper Sybil eclipse, BGP/RTT spoof, 33% DAG-BFT equivocation, 1-bit LogUp backdoor |
| Storage, MPC, PCD, and PQ privacy | `10` | OPFS triple erasure / Safari ITP, PoSt timeout LRC, RSS/PCG forgery, IVC/WHIR splice forgery, ternary bitflip / PagedKV isolation, `ML-KEM-768` downgrade, GPU governor overrun, Flight Recorder wraparound |
| Inference, folding, privacy, and accounting | `16` | MLA Q2 fault, E8P bitflip, WebGPU SumCheck forgery, EAGLE-3 rollback, disaggregated KV reroute, MPC-FSS DPF/DCF share corruption, Loopix replay drop, ZK-RLN double-signal slashing, megakernel shmem `> 16,384` B reject, `LatticeFold+` norm `> 1,664` reject, LoRA Byzantine L2 clip, PIR OOB privacy pad, CT taint lockdown, Tit-for-Tat `DebtCapExceeded`, `CL17..CL24` torn-write guard, multi-fault cascade forensic replay |

</details>

<details>
<summary><strong>5. Release v1.0.0 Cryptographic Ledger &amp; Reproducibility</strong></summary>

<br />

<a id="release-v100-cryptographic-ledger"></a>

Tag `v1.0.0` remains pinned unmodified to the audited baseline commit below:

| Artifact | Verified Value |
| :--- | :--- |
| Tag `v1.0.0` Commit SHA | `609760510cc87cbd150d998dee696868d9e8482b` |
| Tag `v1.0.0` Tree SHA | `0ad33d426288ae3e0c77b95f217559fb25285a18` |
| Repository Merkle Root | `e6ad4100c8197f29b5ea5eabd490fb96c49e389683a1140dcb21b0682308f194` |
| Archive (`planetarymesh-v1.0.0-verified.zip`) | `699` files, `1,180,166` B, SHA-256 `6ddaa19367acd5d20824c250d92586f4894093c3fa74abd98fcfb21010a92318` |
| Aeneas Refinement Manifest (`7` crates / `28` files) | SHA-256 `4cb699fb57b960e5c0c84179d35727e64e8f27763c0af38adcb75ef3ef6c1148` |
| [`rust-toolchain.toml`](rust-toolchain.toml) | SHA-256 `949e61c40ca6afad135644bbba4e0b66fa8abaf460369d4b14ff146c4f26492c` |
| [`sim-chaos-fmea/browser-matrix/playwright.config.ts`](sim-chaos-fmea/browser-matrix/playwright.config.ts) | SHA-256 `ba4de0058553db229f972b891a055bd6c91b8e9dd63672d94ef5482b6d02a9a9` |
| [`specs/easycrypt/DualLpnPcgAndDpfInd.ec`](specs/easycrypt/DualLpnPcgAndDpfInd.ec) | SHA-256 `936e82731f8b4bc896cb34ecb2512bbf9a84890cbdd35c60cbce056e69932b98` |

Verify pinned tag and frozen file digests locally:

```bash
git rev-parse v1.0.0
git show --no-patch --format="commit=%H tree=%T" v1.0.0
sha256sum rust-toolchain.toml sim-chaos-fmea/browser-matrix/playwright.config.ts specs/easycrypt/DualLpnPcgAndDpfInd.ec
python3 scripts/verify_aeneas_refinement_manifest.py | grep manifest_sha256
```

</details>

<details>
<summary><strong>6. Canonical Engineering Documentation Index (19/19 Docs)</strong></summary>

<br />

- Engineering dossiers (`6`):
  [`01_SYSTEM_ARCHITECTURE_AND_FROZEN_ABI.md`](docs/engineering/01_SYSTEM_ARCHITECTURE_AND_FROZEN_ABI.md) &middot;
  [`02_POST_QUANTUM_CRYPTO_AND_MPC_PROTOCOL.md`](docs/engineering/02_POST_QUANTUM_CRYPTO_AND_MPC_PROTOCOL.md) &middot;
  [`03_WEBGPU_MLIR_MEGAKERNEL_AND_PROVER.md`](docs/engineering/03_WEBGPU_MLIR_MEGAKERNEL_AND_PROVER.md) &middot;
  [`04_FORMAL_VERIFICATION_MATRIX_132_PROVERS.md`](docs/engineering/04_FORMAL_VERIFICATION_MATRIX_132_PROVERS.md) &middot;
  [`05_CHAOS_FMEA_46_AND_SECURITY_THREAT_MODEL.md`](docs/engineering/05_CHAOS_FMEA_46_AND_SECURITY_THREAT_MODEL.md) &middot;
  [`06_REPRODUCIBILITY_CI_AND_EPISTEMIC_LEDGER.md`](docs/engineering/06_REPRODUCIBILITY_CI_AND_EPISTEMIC_LEDGER.md)
- Reference guides (`6`):
  [`architecture-overview.md`](docs/engineering/architecture-overview.md) &middot;
  [`binary-abi-and-wire.md`](docs/engineering/binary-abi-and-wire.md) &middot;
  [`numerics-and-compiler.md`](docs/engineering/numerics-and-compiler.md) &middot;
  [`cryptography-and-mpc.md`](docs/engineering/cryptography-and-mpc.md) &middot;
  [`consensus-transport-and-storage.md`](docs/engineering/consensus-transport-and-storage.md) &middot;
  [`formal-verification-and-fmea.md`](docs/engineering/formal-verification-and-fmea.md)
- About (`1`) and localized user guides (`6`):
  [`purpose-and-authorship.md`](docs/about/purpose-and-authorship.md) &middot;
  [`en`](docs/guides/en/user-guide.md) &middot;
  [`de`](docs/guides/de/user-guide.md) &middot;
  [`es`](docs/guides/es/user-guide.md) &middot;
  [`id`](docs/guides/id/user-guide.md) &middot;
  [`ja`](docs/guides/ja/user-guide.md) &middot;
  [`zh`](docs/guides/zh/user-guide.md)
- Security, license, and workspace manifest:
  [`SECURITY.md`](SECURITY.md) &middot; [`LICENSE`](LICENSE) &middot; [`Cargo.toml`](Cargo.toml)

</details>

## Media Credits

- `assets/media/hero_orbital.jpg`: *ISS-30 Night lights of the cities of Ireland and the United Kingdom*, NASA Johnson Space Center / [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:ISS-30_Night_lights_of_the_cities_of_Ireland_and_the_United_Kingdom.jpg), Public Domain.
- `assets/media/hyperbolic_honeycomb.gif`: *7-3-3 Hyperbolic Honeycomb Rotating* by Roice Nelson (`Roice3`), [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:7-3-3_Hyperbolic_Honeycomb_Rotating.gif), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).
- `assets/media/orbital_constellation.gif`: *Blue Marble Earth* (`SVS #2709`), [NASA GSFC Scientific Visualization Studio](https://svs.gsfc.nasa.gov/2709), Public Domain.
- `assets/media/hopf_fibration_3sphere.gif`: *Circles in the three sphere* by Brnbrnz, [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Circles_in_the_three_sphere.gif), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).
- `assets/media/voronoi_mesh_partition.gif`: *Voronoi growth euclidean* by Jahobr, [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Voronoi_growth_euclidean.gif), [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
- `assets/media/cockpit_live_demo.gif`, `assets/media/cockpit_split_ascii.png`, `assets/media/cockpit_earth_console.png`, and `assets/media/live_terminal_audit.gif`: captured directly from live local runs of this repository's web cockpit and CLI verification suite.

---

Authored by `Anonymous Author (Independent Systems Contributor)`. Dual-licensed under `Apache-2.0 OR MIT` ([`LICENSE`](LICENSE)). Security disclosures: [`SECURITY.md`](SECURITY.md).
