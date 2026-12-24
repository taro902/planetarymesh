<p align="center"><img src="assets/media/hero_orbital.jpg" alt="PlanetaryMesh" width="100%"></p>

<p align="center">
  <code>Release v1.0.0 (6097605)</code>
  &nbsp;&middot;&nbsp;
  <a href="#experimental-status-and-hardware-testing-notice">Hardware Warning</a>
  &nbsp;&middot;&nbsp;
  <a href="#3d-visual-architecture">3D Visual Architecture</a>
  &nbsp;&middot;&nbsp;
  <a href="#live-web-cockpit">Live Web Cockpit</a>
  &nbsp;&middot;&nbsp;
  <a href="#try-it-locally">Try It Locally</a>
  &nbsp;&middot;&nbsp;
  <a href="#132-formal-proofs">132 Formal Proofs</a>
  &nbsp;&middot;&nbsp;
  <a href="#hardware-testbed-and-bare-metal-benchmarks">Hardware Testbed</a>
  &nbsp;&middot;&nbsp;
  <a href="#release-ledger">Release Ledger</a>
</p>

## Experimental Status and Hardware Testing Notice

> [!WARNING]
> **Experimental reference runtime. Not validated on physical hardware.**
>
> Apologies up front if you came looking for production-ready infrastructure: PlanetaryMesh `v1.0.0` (pinned at `6097605`) and the current `main` branch have **not** been tested on physical bare-metal machines, real multi-ASN links, or physical GPUs.
>
> This repository is maintained independently with no outside funding. Right now there is no budget to rent bare-metal multi-ASN VPS clusters, reserve isolated physical CPUs for 1M-sample Dudect timing audits, test a physical 4-browser GPU lab across vendors (CI executes WebGPU under ANGLE/SwiftShader), or run a dedicated OCaml/opam machine for live `EasyCrypt` verification.
>
> **Checked in Linux VM/CI today** (`Machine-Checked` / `Structural Audit`):
> - `132/132` core formal proofs across 7 provers (`Coq 15`, `Lean 4 31`, `ProVerif 15`, `TLA+ 15`, `Quint 12`, `Verus 21`, `Kani 23`)
> - `290/290` Rust workspace tests (`32` zero-dep crates, `-D warnings`), `46/46` release Chaos FMEA scenarios, `46/46` Naga WGSL checks, `31/31` Zig PQC tests
> - `4/4` Playwright browser matrix specs (under ANGLE/SwiftShader), `0` LLVM constant-time secret taint violations, `0`-bit differential oracle, `19/19` canonical docs
>
> **Still unverified on real hardware or external hosts** (`Hardware-Pending`):
> 1. Live `EasyCrypt` execution of [`specs/easycrypt/DualLpnPcgAndDpfInd.ec`](specs/easycrypt/DualLpnPcgAndDpfInd.ec) (structural audit only pending an OCaml/opam host)
> 2. Bare-metal isolated-CPU 1M-sample Dudect timing audit ([`bench/dudect_baremetal_1m.c`](bench/dudect_baremetal_1m.c))
> 3. Physical 4-browser WebGPU profiling across NVIDIA, AMD, Apple Silicon, Adreno, and Mali GPUs ([`sim-chaos-fmea/browser-matrix/`](sim-chaos-fmea/browser-matrix/))
> 4. Live 2+ multi-ASN VPS WAN deployment and IPv6 non-fragmenting MTU testing ([`deploy/2vps-multi-asn/`](deploy/2vps-multi-asn/))
>
> Physical testing and fixes will happen as hardware access or funding becomes available. If you have a spare desktop, mobile GPU, or two inexpensive VPS boxes on different ASNs, every harness is already in the tree below: run it, break it, and open an issue or pull request with raw telemetry.

## Why This Stack Exists

Most distributed inference repositories wrap a Python server, hide a rented API key behind a box diagram, and leave the arithmetic, packet framing, and fault handling unchecked. PlanetaryMesh tests the opposite trade-off: peer-to-peer WebGPU inference inside isolated browser tabs, built on fixed-point deterministic math, post-quantum cryptography, and verifiable execution packed into a small shared-memory runtime so untrusted consumer machines can coordinate without cloud GPUs.

The Rust workspace holds `32` acyclic crates with zero external `crates.io` dependencies, enforced by Kahn topological sort ([`scripts/verify_workspace_dag.py`](scripts/verify_workspace_dag.py), `leaf=pm-abi`, `top=sim-chaos-fmea`). All `29` library crates under [`crates/`](crates/) compile `#![no_std]` with `alloc`, and `15` core protocol crates enforce `#![forbid(unsafe_code)]`. Residual `unsafe` code is restricted to the C-ABI boundary in [`crates/pm-wasm-entry/`](crates/pm-wasm-entry/) and the pointer helper `control_page_from_ptr` in [`crates/pm-abi/src/sab_memory_map.rs`](crates/pm-abi/src/sab_memory_map.rs).

Hygiene rules are enforced statically. [`scripts/verify_source_hygiene.py`](scripts/verify_source_hygiene.py) rejects `unwrap()`, `expect()`, `panic!()`, `sorry`, `Admitted.`, `kani::assume(`, `native_decide`, and stray source comments across Rust, Zig, WGSL, TypeScript, C, TableGen, Python, and formal specifications. Around that Rust core sit freestanding Zig NIST post-quantum cryptography (`FIPS 203/204/205`), an MLIR `pm-gir` dialect with 5-to-1 megakernel fusion, `46` Naga-validated WGSL compute and render shaders, a frozen `5,115,904`-byte lock-free `SharedArrayBuffer` ABI, and a lazy 3D/ASCII web cockpit capped below `49,152` B Brotli-11 with `0` B loaded in headless or worker mode.

<a id="live-web-cockpit"></a>

## Interactive 3D and Volumetric ASCII Web Cockpit

<p align="center"><img src="assets/media/cockpit_live_demo.gif" alt="PlanetaryMesh interactive 3D and volumetric ASCII web cockpit" width="100%"></p>

<table>
  <tr>
    <td align="center" width="50%" valign="top">
      <img src="assets/media/cockpit_split_ascii.png" alt="Synchronized 3D and volumetric ASCII split view of Lens 3 LatticeFold+ prover" width="100%" />
      <br />
      <sub>Lens 3 synchronized <code>3D | ASCII</code> split view with live <code>AJTAI</code> and <code>2^-102 SOUND</code> gauges.</sub>
    </td>
    <td align="center" width="50%" valign="top">
      <img src="assets/media/cockpit_earth_console.png" alt="Lens 2 Earth relay topology with live WASM and SAB console open" width="100%" />
      <br />
      <sub>Lens 2 Earth relay topology with <code>&gt;_ Console</code> running live <code>sab</code> and <code>probe</code> calls.</sub>
    </td>
  </tr>
</table>

Everything inside [`packages/ui-cockpit/`](packages/ui-cockpit/) runs locally in the browser with no external JavaScript or 3D libraries (`48,163` B Brotli-11 across JS, CSS, and WGSL; `0` imports from [`packages/browser-shim/`](packages/browser-shim/)):

- **5 drag-to-orbit 3D lenses (`1..5`)**: Hyperbolic Poincare ball with 3-hop Sphinx traffic and relay callouts, 3D Earth topology with orbital rings and great-circle PoP beams, 16-ary `LatticeFold+` pyramid and linked fibers, isometric `5,115,904`-byte `CL0..CL31` SAB layout with SPSC ring and `P0/P1/P2` render planes, and an 8-channel Chaos Oscilloscope waterfall.
- **3D, volumetric ASCII/Braille, and split mode (`A`)**: rasterizes live geometry to Unicode Braille (`U+2800..U+28FF`) and density ramps locked to the 3D camera, with a draggable divider (`split 0.15..0.85`).
- **Live WASM/SAB `>_ Console` (`K`)**: calls `pm_wasm_entry.wasm` C-ABI exports (`probe`), verifies `CL17..CL24` FNV-1a checksums (`sab`), switches lenses/modes/themes, exports telemetry (`export`), and triggers 4 fault presets (`fault lora|sybil|mtu|thermal`).
- **Flight Recorder (`Space`, `[`, `]`, `I`)**: scrubs the `16,384 x 64 B` lock-free ring buffer (`273.07` s at `60` Hz), jumps to prior fault marks, and downloads PII-free JSON stamped with `FNV64`.
- **`CL0..CL24` torn-frame guard & device safety caps**: polls cache lines with `Atomics.load`, drops torn FNV-1a frames, and pushes SPSC caps for GPU budget (`100..300` us), agents (`1,024..16,384`), VRAM, thermal duty, and bandwidth.
- **Localization & controls**: 6 UI languages (`en`, `id`, `zh`, `ja`, `es`, `de`), 3 contrast themes (`T`), camera reset (`R`), fault injection (`F`), WASM probe (`W`), `prefers-reduced-motion` support, and responsive mobile layout.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/svg/wave_divider_dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/svg/wave_divider_light.svg">
    <img alt="" src="assets/svg/wave_divider_dark.svg" width="100%">
  </picture>
</p>

## 3D Visual Architecture

<table>
  <tr>
    <td align="center" width="50%" valign="top">
      <img src="assets/media/3d_planetary_orbital_mesh.gif" alt="Global 3-hop PQ-Onion and Cauchy FEC orbital routing mesh" width="100%" />
      <br />
      <strong>Global PQ-Onion &amp; Cauchy FEC Mesh</strong>
      <br />
      <sub>3-hop <code>ML-KEM-768</code> + <code>X25519</code> Sphinx routing, fixed <code>1,088</code> B Loopix frames, and GF(256) <code>0x11D</code> Cauchy FEC (<code>K = 64, N = 128</code>) within the <code>1,152</code> B IPv6-safe MTU (<a href="crates/pm-pq-onion/"><code>pm-pq-onion</code></a>, <a href="crates/pm-pq-sig-mixnet/"><code>pm-pq-sig-mixnet</code></a>, <a href="crates/pm-fec-transport/"><code>pm-fec-transport</code></a>).</sub>
    </td>
    <td align="center" width="50%" valign="top">
      <img src="assets/media/3d_hyperbolic_poincare_ball.gif" alt="Hyperbolic Poincare ball 10k-node mesh projection" width="100%" />
      <br />
      <strong>Hyperbolic Poincare Ball Projection</strong>
      <br />
      <sub>10k-node Mobius layout matching <a href="packages/ui-cockpit/shaders/pass_07_hyperbolic_mesh_10k.wgsl"><code>pass_07_hyperbolic_mesh_10k.wgsl</code></a>, scheduled inside the <code>&lt;= 300</code> us N-2 <code>timestamp-query</code> GPU frame governor (<a href="packages/ui-cockpit/src/timestamp_governor.ts"><code>timestamp_governor.ts</code></a>).</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%" valign="top">
      <img src="assets/media/3d_latticefold_zk_crystal.gif" alt="16-ary LatticeFold+ Ajtai module folding and Fp61Ext2 SumCheck geometry" width="100%" />
      <br />
      <strong>16-Ary LatticeFold+ &amp; Fp61Ext2 SumCheck</strong>
      <br />
      <sub>Depth-<code>5</code> Ajtai folding tree (<code>1,048,576</code> leaves, <code>q = 3,329</code>, <code>|c| &lt;= 1,664</code>) paired with two-limb <code>31+30</code>-bit <code>Fp61Ext2</code> WebGPU NTT and degree-4 SumCheck proving (<a href="crates/pm-lattice-pcd/"><code>pm-lattice-pcd</code></a>, <a href="crates/pm-webgpu-prover/"><code>pm-webgpu-prover</code></a>, <a href="crates/pm-zk-sumcheck/"><code>pm-zk-sumcheck</code></a>).</sub>
    </td>
    <td align="center" width="50%" valign="top">
      <img src="assets/media/3d_sab_zero_copy_architecture.gif" alt="Frozen 5,115,904-byte lock-free SharedArrayBuffer architecture" width="100%" />
      <br />
      <strong>Frozen 5,115,904 B Lock-Free SAB Layout</strong>
      <br />
      <sub><code>128</code> B-aligned <code>CL0..CL31</code> control page, <code>131,072</code> B SPSC ring, triple-buffered render planes (<code>P0/P1/P2</code>), and <code>60</code> Hz Flight Recorder (<a href="crates/pm-abi/src/sab_memory_map.rs"><code>sab_memory_map.rs</code></a>, <a href="crates/pm-abi/src/sab_ext_cl17_cl24.rs"><code>sab_ext_cl17_cl24.rs</code></a>).</sub>
    </td>
  </tr>
</table>

## System Architecture and Frozen Memory Map

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/svg/pipeline_architecture_dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/svg/pipeline_architecture_light.svg">
    <img alt="PlanetaryMesh end-to-end six-layer runtime pipeline architecture" src="assets/svg/pipeline_architecture_dark.svg" width="100%">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/svg/sab_memory_layout_dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/svg/sab_memory_layout_light.svg">
    <img alt="Frozen 5,115,904-byte SharedArrayBuffer memory layout across CL0 to CL31, SPSC ring, Flight Recorder, and triple-buffered planes" src="assets/svg/sab_memory_layout_dark.svg" width="100%">
  </picture>
</p>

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
| `pm_wasm_entry.wasm` (`release`, pure Rust) | `121,392` B | `34,921` B | `352,256` B | `9.91%` (`67` fn exports) |
| `@planetarymesh/browser-shim` (`21` `.js` files) | `66,501` B | `12,090` B | `18,432` B | `65.59%` (`0` imports from `ui-cockpit`) |
| Core Combined (`wasm-release` + `browser-shim`) | `159,334` B | `41,779` B | `370,688` B | `11.27%` (`362` KiB gate) |
| Core Combined (`release` + `browser-shim`) | `187,893` B | `47,011` B | `370,688` B | `12.68%` (`362` KiB gate) |
| `@planetarymesh/ui-cockpit` (`17` `.js` + `1` `.css` + `7` `.wgsl`) | `192,426` B | `48,163` B | `49,152` B | `97.99%` (`145,916` B JS, `12,207` B CSS, `34,303` B WGSL; **`0` B headless**) |
| `SharedArrayBuffer` layout | `5,115,904` B | n/a | `5,115,904` B | Frozen `1,249` pages (`4,096` B), `128` B aligned `CL0..CL31` |
| WebGPU cockpit frame governor | n/a | n/a | `300` us | `6`-pass N-2 `timestamp-query` (`18+34+68+74+58+48` us) |

## Live CLI Audit Execution

<p align="center"><img src="assets/media/live_terminal_audit.gif" alt="PlanetaryMesh live CLI audit suite execution" width="100%"></p>

<a id="try-it-locally"></a>

## Try It Locally

### 1. Prerequisites

- **Core runtime and web cockpit**: Rust pinned in [`rust-toolchain.toml`](rust-toolchain.toml) (`nightly-2026-10-01` with `rust-src`, `clippy`, `wasm32-unknown-unknown`), Node `22+`, `pnpm 10+`, and Python `3.12+`.
- **Optional toolchains**: `zig 0.15.2` (freestanding PQC archive and unit tests), `naga 31.0.1` (WGSL checks), `brotli` (size gates), `cc` (C11 Dudect compile check), Nix via [`flake.nix`](flake.nix), Playwright browsers, and prover binaries (`coqc`, `lake`, `proverif`, `tlc`, `quint`, `verus`, `cargo-kani`, `easycrypt`).

### 2. Boot the Local 3D / ASCII Web Cockpit (`http://127.0.0.1:4173`)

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

Because [`.cargo/config.toml`](.cargo/config.toml) compiles `wasm32-unknown-unknown` with `+atomics`, `--shared-memory`, and `--import-memory`, the browser requires cross-origin isolation. [`scripts/serve_coop_coep_dev.sh`](scripts/serve_coop_coep_dev.sh) serves `http://127.0.0.1:4173` with `Cross-Origin-Opener-Policy: same-origin`, `Cross-Origin-Embedder-Policy: require-corp`, and `Cross-Origin-Resource-Policy: same-origin` so `window.crossOriginIsolated === true` and `SharedArrayBuffer` enables (`Shared (SAB)`, `67 fn` exports). Opening `index.html` over `file://` disables `SharedArrayBuffer`.

Pure-Rust vs Zig-linked WASM builds: `pnpm run build:wasm` emits the stripped pure-Rust module at `92,833` B raw / `29,689` B Brotli-11 (`67` fn exports + imported `env.memory`). Standard `cargo build -p pm-wasm-entry --target wasm32-unknown-unknown --release` builds at `121,392` B raw / `34,921` B Brotli-11 (`67` fn exports). Optional Zig linking (`libpm_crypto.a`) runs via [`scripts/build_thinlto_wasm_bundle.sh`](scripts/build_thinlto_wasm_bundle.sh) when `zig 0.15.2` is present (`build.rs` gates it behind `cfg(pm_crypto_linked)`).

30-second interactive checklist at `http://127.0.0.1:4173`:

1. Confirm the bottom WASM strip reports `Verified`, `Shared (SAB)`, `v1`, `5,115,904`, `67 fn`, and `KV=OK DPF=1 TfT=10000`.
2. Press `1` through `5` to cycle all five 3D lenses, drag to orbit, scroll to zoom, and press `R` to reset the camera.
3. Press `A` to switch between `3D`, `ASCII`, and `SPLIT`, then drag the vertical split handle in `SPLIT` mode.
4. Press `K` to open `>_ Console` and run `probe`, `sab`, `split 0.60`, and `fault lora` (or press `F` / click `Inject Fault` on Lens 5 to trigger containment and `RLN SLASH=1`).
5. Press `T` to cycle themes, test the language switcher, scrub the Flight Recorder (`Space`, `[`, `]`, `I`), and click `Export Forensic JSON` to download an `FNV64`-stamped snapshot.

### 3. Run the Full Local Audit Suite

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
bash scripts/run_full_audit.sh
(cd crypto-zig && zig build test)
pnpm exec playwright test -c sim-chaos-fmea/browser-matrix/playwright.config.ts
```

Run `bash scripts/serve_coop_coep_dev.sh` in a separate terminal before launching Playwright. `zig build test` requires `zig 0.15.2` on `PATH`. On a runner provisioned with every formal prover binary, run `PM_STRICT_PROVERS=1 bash scripts/run_full_audit.sh` so missing tools fail closed instead of skipping.

<a id="132-formal-proofs"></a>

## Verification Evidence and Proof Ledger

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/svg/prover_matrix_dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/svg/prover_matrix_light.svg">
    <img alt="Verification breakdown across 132 core formal proofs and 7 provers" src="assets/svg/prover_matrix_dark.svg" width="100%">
  </picture>
</p>

Each row separates what executed inside a compiler, solver, or proof assistant (`Machine-Checked`), what ran as a static script (`Structural Audit`), and what still waits for physical hardware or an external host (`Hardware-Pending`).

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
| LLVM IR CT Secret Taint | Python script | `4 .ll / 10 fns / 23 .zig / 0 violations` | `Structural Audit` | [`scripts/verify_llvm_ct_secret_taint.py`](scripts/verify_llvm_ct_secret_taint.py) (public-CRT `@mod` disclosure below) |
| Aeneas Refinement Manifest | Python script | `7` crates / `28` unique files / `0` missing | `Structural Audit` | [`scripts/verify_aeneas_refinement_manifest.py`](scripts/verify_aeneas_refinement_manifest.py), SHA-256 `4cb699fb57b960e5c0c84179d35727e64e8f27763c0af38adcb75ef3ef6c1148` |
| Differential Oracle | Python / Zig | `0`-bit diff (`zig_live_pass` with Zig) | `Structural Audit` | [`scripts/verify_differential_oracle.py`](scripts/verify_differential_oracle.py); reports `zig=python_ref_only` without `zig` |
| Hygiene, DAG & Docs | Python scripts | `19/19` docs, `0` comments/tokens | `Structural Audit` | [`verify_workspace_dag.py`](scripts/verify_workspace_dag.py), [`verify_source_hygiene.py`](scripts/verify_source_hygiene.py), [`verify_docs_style.py`](scripts/verify_docs_style.py) |
| EasyCrypt Game-Hopping | `easycrypt` | `177` lines, `16` decls, `0` `admit`/`abort` | `Structural Audit` | [`specs/easycrypt/DualLpnPcgAndDpfInd.ec`](specs/easycrypt/DualLpnPcgAndDpfInd.ec), pending OCaml/opam host |
| Physical Hardware Matrix | Bare metal / VPS / GPUs | Not run | `Hardware-Pending` | [`bench/dudect_baremetal_1m.c`](bench/dudect_baremetal_1m.c), physical 4-browser GPUs, [`deploy/2vps-multi-asn/`](deploy/2vps-multi-asn/) |

Public-CRT `@mod` disclosure: two Zig helpers outside the constant-time secret-key scan list use `@mod` on public moduli with no secret key material: [`crypto-zig/src/fields/dyadic_phi_rotate61.zig`](crypto-zig/src/fields/dyadic_phi_rotate61.zig) line `29` (`61`) and [`crypto-zig/src/fields/garner_mrc_signed.zig`](crypto-zig/src/fields/garner_mrc_signed.zig) line `65` (`PRIMES[i]`).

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

If you have physical hardware, dedicated GPUs, or two low-cost VPS nodes on distinct ASNs, these harnesses run straight from the repository. Failing logs are just as useful as passing runs.

### 1. Bare-Metal CPU Constant-Time Timing (`bench/dudect_baremetal_1m.c`)

Run on a non-virtualized physical CPU with turbo boost / dynamic frequency scaling disabled (or `performance` governor pinned) and background services stopped to eliminate hypervisor scheduling noise:

```bash
cc -O2 -std=c11 -Wall -Wextra -Werror bench/dudect_baremetal_1m.c -lm -o /tmp/dudect_1m
taskset -c 2 /tmp/dudect_1m
```

- Measures `1,000,000` fixed-vs-random samples (`500,000` per class) across Montgomery reduction, Barrett reduction, `ct_compress_10`, and `ct_gf256_mul` using `rdtscp` (x86-64) or `cntvct_el0` (arm64).
- Pass criterion: Welch's `|t| < 4.5`. Report exact `t`-values, CPU model, microcode, frequency governor, and kernel version even if a run exceeds the threshold.

### 2. Physical 4-Browser WebGPU Hardware Profiling

Point real browsers on NVIDIA, AMD, Apple Silicon, Adreno, or Mali GPUs (Chromium, Firefox, Safari/WebKit, mobile TBDR) at `bash scripts/serve_coop_coep_dev.sh`:

- Confirm `navigator.gpu.requestAdapter()` selects a physical GPU adapter rather than software fallback (`SwiftShader` / `WARP`).
- Check whether `timestamp-query` is granted on `GPUAdapter.features` and whether the cockpit indicator switches to `WebGPU Active (HW Timestamp Ready)`.
- Record steady-state 6-pass GPU timings against the `<= 300` us budget plus any adapter loss, TDR reset, or mobile thermal throttling.
- Re-run [`sim-chaos-fmea/browser-matrix/`](sim-chaos-fmea/browser-matrix/) against the live server without software-rasterizer flags on desktop hosts.

### 3. Multi-ASN VPS WAN Test (`deploy/2vps-multi-asn/`)

[`deploy/2vps-multi-asn/`](deploy/2vps-multi-asn/) provides the reference [`Caddyfile`](deploy/2vps-multi-asn/Caddyfile) (HTTP/1/2/3 with COOP/COEP/CORP, HSTS, strict CSP, stripped `Server` header) and hardened [`edge-rendezvous.service`](deploy/2vps-multi-asn/edge-rendezvous.service) for [`packages/edge-rendezvous/`](packages/edge-rendezvous/):

- Deploy across 2+ VPS hosts in distinct ASNs.
- Verify non-fragmenting IPv6 transmission of `1,152`-byte authenticated wire frames (under `1,280` B IPv6 Min MTU).
- Record 3-hop PQ-Onion RTT, NAT hole-punch success rate, and GF(256) `0x11D` Cauchy FEC (`K = 64, N = 128`) recovery under synthetic or natural packet bursts.

### 4. Live `EasyCrypt` and Strict 132-Prover Cold-Start Run

On a host with OCaml/opam + `easycrypt` and all 7 prover toolchains installed:

```bash
easycrypt specs/easycrypt/DualLpnPcgAndDpfInd.ec
PM_STRICT_PROVERS=1 bash scripts/run_full_audit.sh
```

### 5. Community Telemetry Report Checklist

When opening a GitHub Issue or PR with hardware telemetry, include:

- **Commit SHA**: output of `git rev-parse HEAD`
- **Hardware & OS**: CPU model / core count / governor, GPU model / driver, RAM, OS kernel, hypervisor (if any)
- **Browser / Toolchain**: exact versions of browser(s), `rustc`, `zig`, `cc`, `node`, `pnpm`, `easycrypt`
- **Command & Raw Output**: exact command line, exit code, Welch's `|t|`, GPU pass microseconds, `adapter.info`, RTT/loss/MTU numbers, and any errors or crashes
- **Artifacts**: attach logs or screenshots stripped of personal paths, tokens, and IP addresses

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

Each `CL17..CL24` record (`SabCl17To24Line` in [`crates/pm-abi/src/sab_ext_cl17_cl24.rs`](crates/pm-abi/src/sab_ext_cl17_cl24.rs)) holds `magic` (`word[0]`), schema version `1` (`word[1]`), `20` payload words (`words[2..22]`), a little-endian FNV-1a 32-bit checksum over `words[0..22]` (`word[22]`, basis `0x811C9DC5`, prime `0x01000193`), and zero-padded `words[23..32]`. [`packages/ui-cockpit/src/sab_cl17_cl24_reader.ts`](packages/ui-cockpit/src/sab_cl17_cl24_reader.ts) reads via `Atomics.load` and drops any torn snapshot where magic, version, or FNV-1a mismatches.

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

<a id="release-ledger"></a>

<details>
<summary><strong>5. Release v1.0.0 Cryptographic Ledger &amp; Reproducibility</strong></summary>

<br />

Tag `v1.0.0` remains pinned unmodified to the baseline commit below:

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
- `assets/media/3d_planetary_orbital_mesh.gif`: orbital mesh render incorporating NASA Visible Earth / Blue Marble and Black Marble topography and night-lights textures, Public Domain.
- `assets/media/3d_hyperbolic_poincare_ball.gif`, `assets/media/3d_latticefold_zk_crystal.gif`, `assets/media/3d_sab_zero_copy_architecture.gif`, and `assets/svg/*.svg`: original procedural animations and technical diagrams generated for this repository.
- `assets/media/cockpit_live_demo.gif`, `assets/media/cockpit_split_ascii.png`, `assets/media/cockpit_earth_console.png`, and `assets/media/live_terminal_audit.gif`: captured directly from live local runs of this repository's web cockpit and CLI verification suite.

---

Authored by `Anonymous Author (Independent Systems Contributor)`. Dual-licensed under `Apache-2.0 OR MIT` ([`LICENSE`](LICENSE)). Security disclosures: [`SECURITY.md`](SECURITY.md).
