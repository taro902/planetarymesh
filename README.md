<p align="center"><img src="assets/media/hero_orbital.jpg" alt="PlanetaryMesh" width="100%"></p>

<p align="center">
  <a href="#release-ledger">Release v1.0.0</a> ·
  <a href="#hardware-warning">Hardware Notice</a> ·
  <a href="#visual-architecture">Architecture</a> ·
  <a href="#system-blueprint">Blueprint</a> ·
  <a href="#try-it-locally">Try It Locally</a> ·
  <a href="#verification-ledger">Verification</a> ·
  <a href="#hardware-testbed">Hardware Testbed</a> ·
  <a href="#reference-ledgers">Ledgers</a>
</p>

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│ PLANETARYMESH(7)          DISTRIBUTED COMPUTE MANUAL         PLANETARYMESH(7)│
├──────────────────────────────────────────────────────────────────────────────┤
│ RUNTIME : 32 Rust crates (0 ext deps) · Zig 0.15.2 PQC · 46 WGSL · MLIR      │
│ MEMORY  : 5,115,904 B lock-free SAB (128 B CL0..CL31) · 67 WASM C-ABI fn     │
│ SCOPE   : Machine-checked VM/CI proofs · Physical bare-metal silicon pending │
└──────────────────────────────────────────────────────────────────────────────┘
```

<a id="hardware-warning"></a>

> [!WARNING]
> **Experimental Status and Unfunded Hardware Transparency Notice**
>
> PlanetaryMesh `v1.0.0` is an independent, unfunded systems engineering research artifact. We sincerely apologize that this project currently lacks funding for physical bare-metal Dudect timing runs (`1,000,000` samples on isolated, non-virtualized CPUs via [`dudect_baremetal_1m.c`](bench/dudect_baremetal_1m.c)), physical 4-browser GPU lab profiling (non-headless Chromium, Firefox, Safari, and mobile WebGPU silicon), live OCaml/opam EasyCrypt execution (cryptographic game [`DualLpnPcgAndDpfInd.ec`](specs/easycrypt/DualLpnPcgAndDpfInd.ec) is audited structurally only), and a multi-ASN physical WAN deployment (`2+` independent VPS nodes across distinct ASNs under [`deploy/2vps-multi-asn/`](deploy/2vps-multi-asn/)). All claims in this document distinguish strictly between machine-checked software proofs, static structural audits, and hardware-pending measurements. Contributors with spare bare-metal x86_64/ARM64 silicon, discrete WebGPU hardware, or an opam EasyCrypt host are warmly invited to submit telemetry under [Hardware Testbed](#hardware-testbed).

<details>
<summary><strong>Verification Scope Overview</strong></summary>

| Verification Tier | Status | Scope |
| :--- | :--- | :--- |
| **Machine-Checked** | Verified locally | `132/132` proof files (Coq, Lean 4, ProVerif, TLA+, Quint, Verus+Z3, Kani+CBMC), `426/426` Rust tests (`106` suites, `76` non-zero, `0` failed, `0` ignored; `3x` debug + `--release`), `46/46` Chaos FMEA (`F01..F46`), `34/34` Zig `0.15.2` crypto tests (LLVM Dudect `\|t\| = 0.270 < 4.500`, `zig=zig_live_pass`), C11 Dudect (`abs_t = 0.8183` `-O2`, `0.5135` UBSan, `0` UB traps), `4/4` Playwright matrix (`--retries=0`, `30/30` layout checks) |
| **Structural Audit** | Verified statically | `46/46` WGSL shaders (static audit locally; `naga` absent in VM, Naga CI gate), [`DualLpnPcgAndDpfInd.ec`](specs/easycrypt/DualLpnPcgAndDpfInd.ec), LLVM CT taint check (`26` Zig files, `0` violations, `39` audited public-only allowlist hits), Aeneas `7`-crate / `28`-file manifest, `19/19` canonical docs |
| **Hardware-Pending** | Needs contributors | Bare-metal Dudect `1M`, physical 4-browser WebGPU silicon, live EasyCrypt solver host, `2+` multi-ASN VPS soak |

</details>

## 01 · SYSTEM DESIGN

Distributed large language model inference across untrusted browser tabs fails at three structural boundaries: floating-point nondeterminism invalidates consensus verification, centralized relays expose metadata and prompt graphs, and monolithic JavaScript bundles exceed cold-start budgets. PlanetaryMesh addresses each boundary inside a deterministic, zero-dependency protocol plane compiled to WebAssembly over a frozen `5,115,904`-byte `SharedArrayBuffer` (`0x000000..0x4E1000`).

### 01.1 · Determinism and Dependency Discipline

The Rust workspace comprises `32` acyclic crates verified topologically by [`verify_workspace_dag.py`](scripts/verify_workspace_dag.py) (maximum depth `L9`), with `29` crates targeting `#![no_std]` plus `alloc` (`3` host/tooling crates: `bench`, `edge-rendezvous`, and `sim-chaos-fmea`), `15` crates enforcing `#![forbid(unsafe_code)]`, and zero third-party crate dependencies. Fixed-point arithmetic is grounded in the Mersenne field `FP61` (`2^61 - 1`), `RNS4`/`RNS5` residue representations, and signed Garner mixed-radix reconstruction so participating peers produce bit-identical state transitions across CPU and GPU architectures. Across the workspace, `426/426` Rust tests pass across `106` suites (`76` non-zero, `0` failed, `0` ignored across `3x` consecutive debug runs and `--release`), with `0` Clippy/rustc code warnings (only pre-existing manifest unused-dep warnings from frozen `Cargo.toml`), including `10` production bug fixes and adversarial boundary/release-mode regression tests across `14` modules (including [`e2e_pipeline_tests.rs`](crates/pm-wasm-entry/src/e2e_pipeline_tests.rs)), alongside `46/46` deterministic Chaos FMEA fault scenarios (`F01..F46`). Source hygiene enforced by [`verify_source_hygiene.py`](scripts/verify_source_hygiene.py) keeps production files free of comments and forbidden panic or assumption tokens.

### 01.2 · Post-Quantum Transport and Privacy

Canonical post-quantum cryptography resides in freestanding Zig under [`crypto-zig/`](crypto-zig/), implementing FIPS 203 ML-KEM-768, FIPS 204 ML-DSA-65, and FIPS 205 SLH-DSA-128s with volatile `defer` secret zeroization and passing `34/34` Zig `0.15.2` crypto tests (LLVM Dudect `|t| = 0.270 < 4.500`, differential oracle `zig=zig_live_pass`). Transport routing pairs hybrid X25519 + ML-KEM-768 session keys with 3-hop Sphinx onion encapsulation in [`pm-pq-onion`](crates/pm-pq-onion/Cargo.toml) and fixed `1,088`-byte Loopix Poisson mixnet framing in [`pm-pq-sig-mixnet`](crates/pm-pq-sig-mixnet/Cargo.toml). Forward error correction encodes `GF(256)` systematic Cauchy shards and banded RLNC frames capped at `1,152` bytes, remaining strictly under the `1,280`-byte IPv6 minimum MTU to prevent path fragmentation. Seven privacy and cryptography crates (`pm-mpc-fss`, `pm-mpc-pcg`, `pm-mpc-rss`, `pm-pq-onion`, `pm-pq-sig-mixnet`, `pm-rln-dht`, and `pm-lora-pir-rag`) apply branchless masked selects and `core::hint::black_box` bitwise-OR accumulators across DCF, silent OT, GGM PRF, SPDZ MAC, Sphinx tag, RLN nullifier, and PIR shard digest checks to eliminate secret-dependent early exits.

### 01.3 · Inference, Megakernel Fusion, and Recursive Folding

Memory-bandwidth pressure during browser-side decoding is bounded through `MLA+Q2` latent compression (`28.44x`), sub-1-bit `E8P` lattice codebook quantization, and `EAGLE-3 Q24` speculative tree verification (`5.63x`) coupled to disaggregated KV handoff validation. The intermediate representation `pm-gir` under [`compiler/pm-gir-mlir/`](compiler/pm-gir-mlir/) lowers fused computation into 5-to-1 megakernel tile plans backed by `46/46` WGSL compute shaders (static audit verified locally; `naga` absent in this VM, validated in CI). Verifiable compute combines `Fp61Ext2` multilinear SumCheck proving with 16-Ary `LatticeFold+` Ajtai ring commitments (`d = 5`, `q = 3329`, centered infinity norm `|c| <= 1664`), bounding recursive proof accumulation inside the same `1,152`-byte wire ceiling.

### 01.4 · Zero-Copy Shared Memory and Cockpit Isolation

Runtime coordination between browser workers, WebGPU dispatch, and the optional inspector proceeds without heap churn across a frozen `5,115,904`-byte `SharedArrayBuffer` (`0x000000..0x4E1000`, `1,249` pages of `4,096` bytes) partitioned into `128`-byte-aligned cache lines `CL0..CL31`, a `128` KiB SPSC command ring, a `16,384 x 64` B flight recorder, and three `1,310,720`-byte triple-buffer planes guarded by FNV-1a torn-read detection. The stripped pure-Rust `wasm-release` module [`pm_wasm_entry.wasm`](crates/pm-wasm-entry/Cargo.toml) exports `67` C-ABI functions at `95,274` B raw (`30,503` B Brotli-11), the Zig `0.15.2`-linked ThinLTO bundle `planetarymesh_runtime.wasm` exports `67` C-ABI functions at `131,940` B raw (`38,782` B Brotli-11), and `@planetarymesh/browser-shim` weighs `74,791` B raw (`13,189` B Brotli-11) with zero imports from the UI package, keeping headless UI overhead at `0` B. The optional `@planetarymesh/ui-cockpit` (`170,901` B raw, `46,164` B Brotli-11, strictly `<= 46,500` B) presents a single-screen `100vh` studio interface driven directly by live Rust C-ABI exports over a `64` KiB scratch page.

<a id="visual-architecture"></a>

## 02 · VISUAL ARCHITECTURE

Deterministic dark-studio simulation captures of the four core runtime planes.

<table>
  <tr>
    <td width="50%" align="center" valign="top">
      <img src="assets/media/orbital_earth_constellation.gif" alt="Orbital Peer Mesh" width="100%"><br />
      <strong>Orbital Peer Mesh</strong><br />
      <a href="crates/pm-overlay-p2p/Cargo.toml">pm-overlay-p2p</a> · <a href="crates/pm-rln-dht/Cargo.toml">pm-rln-dht</a> · <a href="crates/pm-consensus-dag/Cargo.toml">pm-consensus-dag</a>
    </td>
    <td width="50%" align="center" valign="top">
      <img src="assets/media/sapphire_poincare_optics.gif" alt="Hyperbolic Poincaré Lattice" width="100%"><br />
      <strong>Hyperbolic Poincaré Lattice</strong><br />
      <a href="crates/pm-mla-latent/Cargo.toml">pm-mla-latent</a> · <a href="packages/ui-cockpit/shaders/pass_07_hyperbolic_mesh_10k.wgsl">pass_07_hyperbolic_mesh_10k.wgsl</a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center" valign="top">
      <img src="assets/media/silicon_latticefold_wafer.gif" alt="LatticeFold+ and SumCheck" width="100%"><br />
      <strong>LatticeFold+ and SumCheck</strong><br />
      <a href="crates/pm-zk-sumcheck/Cargo.toml">pm-zk-sumcheck</a> · <a href="crates/pm-lattice-pcd/Cargo.toml">pm-lattice-pcd</a> · <a href="crates/pm-pcd-hypernova/Cargo.toml">pm-pcd-hypernova</a>
    </td>
    <td width="50%" align="center" valign="top">
      <img src="assets/media/hbm_interposer_sab.gif" alt="SharedArrayBuffer Engine" width="100%"><br />
      <strong>SharedArrayBuffer Engine</strong><br />
      <a href="crates/pm-abi/Cargo.toml">pm-abi</a> · <a href="crates/pm-telemetry-lockfree/Cargo.toml">pm-telemetry-lockfree</a>
    </td>
  </tr>
</table>

<a id="system-blueprint"></a>

## 03 · SYSTEM BLUEPRINT

```text
══════════════════════════════════════════════════════════════════════════════════
FIG 01 · SYSTEM PIPELINE & SERPENTINE PROTOCOL BUS           32 CRATES · 29 NO_STD
──────────────────────────────────────────────────────────────────────────────────
┌──────────────────┐          ┌────────────────────┐          ┌──────────────────┐
│ [01 ADMISSION]   │          │ [02 PQ TRANSPORT]  │          │ [03 INFERENCE]   │
├──────────────────┤          ├────────────────────┤          ├──────────────────┤
│ pm-rln-dht       │ 1,152 B  │ crypto-zig PQC     │ 1,088 B  │ pm-mla-latent    │
│ pm-scheduler     ├─────────►│ FIPS 203/204/205   ├─────────►│ 28.44x Q2 latent │
│ ZK-RLN rate gate │   MTU    │ X25519+ML-KEM-768  │   cell   │ 1-bit E8P quant  │
│ Tit-for-Tat      │          │ 3-hop Sphinx onion │          │ pm-eagle-disagg  │
│ FedNova weights  │          │ GF(256) RLNC FEC   │          │ 5.63x · DPF LoRA │
└──────────────────┘          └────────────────────┘          └────────┬─────────┘
                                                                       │
          ┌─────────────◄─── 144 B/tok · MLA Q2 + EAGLE-3 ─────────────┘
          ▼
┌─────────┴────────┐          ┌────────────────────┐          ┌──────────────────┐
│ [04 COMPUTE]     │          │ [05 PROOFS]        │          │ [06 BROWSER SAB] │
├──────────────────┤          ├────────────────────┤          ├──────────────────┤
│ pm-gir-mlir      │ Fp61Ext2 │ pm-webgpu-prover   │  folded  │ pm-abi (0 deps)  │
│ 5->1 fusion      ├─────────►│ SumCheck prover    ├─────────►│ 5,115,904 B SAB  │
│ 46 WGSL shaders  │  limbs   │ pm-lattice-pcd     │  commit  │ 32 × 128 B CL    │
│ <= 300 us frame  │          │ 16-ary · d = 5     │          │ 67 C-ABI exports │
│ N-2 GPU governor │          │ q=3329 · |c|<=1664 │          │ 0 B headless UI  │
└──────────────────┘          └────────────────────┘          └────────┬─────────┘
                                                                       │
          ◄─────── FNV-1a torn-frame guard · zero-heap hot path ───────┘
══════════════════════════════════════════════════════════════════════════════════
```

```text
══════════════════════════════════════════════════════════════════════════════════
FIG 02 · SHAREDARRAYBUFFER REGISTER MAP       0x000000..0x4E1000 · 1,249 × 4,096 B
──────────────────────────────────────────────────────────────────────────────────
0x000000 0x001000  0x021000        0x121000      0x261000      0x3A1000   0x4E1000
│          │           │               │             │             │             │
┌──────────┬───────────┬───────────────┬─────────────┬─────────────┬─────────────┐
│ CTRL 4K  │ SPSC 128K │ FLIGHT REC 1M │   PLANE 0   │   PLANE 1   │   PLANE 2   │
│ 4,096 B  │ 131,072 B │  1,048,576 B  │ 1,310,720 B │ 1,310,720 B │ 1,310,720 B │
│ 32×128 B │ lock-free │  16,384×64 B  │  triple-buf │  triple-buf │  triple-buf │
├──────────┼───────────┴───────────────┴─────────────┴─────────────┴─────────────┘
│          │
│          └────► ZOOM: CTRL 0x0000..0x0FFF (32 × 128 B CL · 0 false sharing) ───┐
▼                                                                                ▼
┌───────────────────────────┬──────────────┬─────────────────────┬───────────────┐
│     CL0..CL12 (13 CL)     │  CL13..CL16  │  CL17..CL24 (8 CL)  │   CL25..CL31  │
│          1,664 B          │ 4 CL · 512 B │   1,024 B · FNV-1a  │  7 CL · 896 B │
│   core / planes / sched   │     ext      │      PMML..PMLP     │      free     │
└───────────────────────────┴──────────────┴─────────────────────┴───────────────┘
│                           │              │                     │               │
0x000                     0x680          0x880                 0xC80        0x1000
──────────────────────────────────────────────────────────────────────────────────
SUM: 4,096 + 131,072 + 1,048,576 + 3 × 1,310,720 = 5,115,904 B · 0 B overlap
══════════════════════════════════════════════════════════════════════════════════
```

Every inference epoch traverses the six-stage pipeline above: RLN admission and PQ-Onion framing feed systematic `GF(256)` transport, deterministic fixed-point inference executes across fused WebGPU megakernels, and `Fp61Ext2` SumCheck plus `LatticeFold+` commitments seal verifiable state inside the lock-free `SharedArrayBuffer`. The partition across `0x000000..0x4E1000` closes with zero byte overlap: `4,096 + 131,072 + 1,048,576 + 3 x 1,310,720 = 5,115,904` B (`1,249` pages of `4,096` B). Detailed bounds and live Brotli-11 budgets are archived under [06 · Reference Ledgers](#reference-ledgers).

<a id="try-it-locally"></a>

## 04 · TRY IT LOCALLY

Building from source requires Rust pinned via [`rust-toolchain.toml`](rust-toolchain.toml) (`nightly-2026-10-01`) with the `wasm32-unknown-unknown` target, Node `22+`, `pnpm 10+`, and Python `3.12+`. Optional tooling includes `zig 0.15.2` (for Zig-linked PQC archives), `naga 31.0.1` (WGSL validation), `brotli`, `cc`, Nix via [`flake.nix`](flake.nix), Playwright (browser matrix), and the seven formal provers.

```bash
pnpm install --no-frozen-lockfile --lockfile=false
pnpm -r build
pnpm run build:wasm
bash scripts/serve_coop_coep_dev.sh
```

Open `http://127.0.0.1:4173` in a Chromium or Firefox tab supporting `SharedArrayBuffer` and WebGPU (or software fallback). [`serve_coop_coep_dev.sh`](scripts/serve_coop_coep_dev.sh) sets `Cross-Origin-Opener-Policy: same-origin`, `Cross-Origin-Embedder-Policy: require-corp`, and `Cross-Origin-Resource-Policy: same-origin` so `SharedArrayBuffer` activates cleanly. Without Zig on `PATH`, the stripped pure-Rust `wasm-release` build outputs `95,274` B raw (`30,503` B Brotli-11). The Zig `0.15.2`-linked ThinLTO bundle `planetarymesh_runtime.wasm` built via [`build_thinlto_wasm_bundle.sh`](scripts/build_thinlto_wasm_bundle.sh) measures `131,940` B raw (`38,782` B Brotli-11) on the current tree.

On desktop (`1440x900`), the studio cockpit fits inside a single `100vh` frame comprising a `46px` topbar, the full-bleed optical stage, a `360px` tabbed right inspector dock, and a docked `68px` Time-Travel Flight Recorder. Three subtle live status indicators confirm `COOP/COEP`, `SAB 5.1 MiB`, and `WASM 67 fn`. Use keys <kbd>1</kbd>–<kbd>5</kbd> to switch between Poincaré, Earth, LatticeFold+, SAB Bus, and Chaos lenses; press <kbd>A</kbd> to cycle `OPT`, `ASCII`, and `SPLIT` viewport modes; and press <kbd>T</kbd> to cycle `Studio Dark`, `Studio Light`, and `Gruvbox` (warm charcoal) themes. The inspector dock separates `Core` (`CL0..CL12`), `Protocol` (`CL13..CL24` with live `FNV OK` / `TORN` badges), `WASM`, and `Safety`. Pressing <kbd>V</kbd> switches to the `WASM` tab and executes live Rust C-ABI invariants (Ajtai Norm, LoRA Clip, DPF Share, Tit-for-Tat, and `CL17..CL24` SAB probing) with microsecond latencies and numeric return witnesses. Press <kbd>F</kbd> to inject a real-WASM-contained fault and inspect the persistent `FNV64=` digest and `Export JSON` control in the Flight Recorder, or press <kbd>K</kbd> to toggle the stage command drawer.

<p align="center">
  <img src="assets/media/studio_cockpit_live.gif" alt="PlanetaryMesh studio cockpit running at 127.0.0.1:4173" width="100%">
</p>

<p align="center">
  <img src="assets/media/arch_live_audit.gif" alt="Terminal execution of PlanetaryMesh static and build audit scripts" width="100%">
</p>

To execute the full local verification suite:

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
zig build test
pnpm --dir sim-chaos-fmea/browser-matrix test
bash scripts/run_full_audit.sh
```

<a id="verification-ledger"></a>
<a id="132-formal-proofs"></a>

## 05 · VERIFICATION & HARDWARE TESTBED

```text
══════════════════════════════════════════════════════════════════════════════════
FIG 03 · FORMAL VERIFICATION LEDGER · 7 PROVERS         132/132 · 0 SORRY / ASSUME
──────────────────────────────────────────────────────────────────────────────────
PROVER & VERSION    0    5   10   15   20   25   30   35  VERIFIED RECEIPT
────────────────────┼────┴────┴────┴────┴────┴────┴────┴──────────────────────────
Lean 4 4.20.0       │███████████████████████████████░░░░  [31/31] 0 sorry
Kani+CBMC 0.68/6.11 │███████████████████████░░░░░░░░░░░░  [23/23 · 98h · 0 assume]
Verus+Z3 4.16.0     │█████████████████████░░░░░░░░░░░░░░  [21/21 · 441 items]
Coq 8.16.1          │███████████████░░░░░░░░░░░░░░░░░░░░  [15/15] 0 Admitted
ProVerif 2.05       │███████████████░░░░░░░░░░░░░░░░░░░░  [15/15] 0 falsified
TLA+ TLC2           │███████████████░░░░░░░░░░░░░░░░░░░░  [15/15] 0 deadlocks
Quint 0.35.0        │████████████░░░░░░░░░░░░░░░░░░░░░░░  [12/12 · invAll]
────────────────────┴─────────────────────────────────────────────────────────────
SCALE: 1 █ = 1 proof file (0..35 axis)                  TOTAL: 132/132 · 7 provers
──────────────────────────────────────────────────────────────────────────────────
DEFERRED SCOPE (excluded from 132-file machine-checked ledger):
  EasyCrypt         [177L structural · opam pending]  (DualLpnPcgAndDpfInd.ec)
  Physical Silicon  [Dudect 1M · 4-GPU · 2-VPS pending]
══════════════════════════════════════════════════════════════════════════════════
```

Seven distinct formal verification tools cover `132/132` machine-checked units spanning Coq (`15` field, CRT, and protocol lemmas), Lean 4 (`31` Mathlib-free theorems), ProVerif (`15` Dolev-Yao secrecy and Sphinx unlinkability queries), TLA+ (`15` DAG-BFT and bisection models), Quint (`12` state-machine invariants), Verus+Z3 (`21` Rust proof files covering `441` verified items), and Kani+CBMC (`23` proof files across `17` crates with `98` harnesses and `0` `assume` calls), complemented by `1` structurally audited EasyCrypt game ([`DualLpnPcgAndDpfInd.ec`](specs/easycrypt/DualLpnPcgAndDpfInd.ec)).

> [!NOTE]
> **Public-CRT `@mod` and Constant-Time Hygiene**
>
> [`verify_llvm_ct_secret_taint.py`](scripts/verify_llvm_ct_secret_taint.py) scans all `26` files under `crypto-zig/src/**/*.zig` (including binary `/` and `%` operators) with `0` violations and `39` audited public-only allowlist hits. Exactly two field helpers invoke `@mod` strictly on publicly known compile-time CRT moduli or shift indices rather than secret key material or witness values: [`dyadic_phi_rotate61.zig`](crypto-zig/src/fields/dyadic_phi_rotate61.zig#L29) (line `29`) and [`garner_mrc_signed.zig`](crypto-zig/src/fields/garner_mrc_signed.zig#L65) (line `65`). ML-KEM-768, ML-DSA-65, and SLH-DSA-128s use freestanding volatile `defer` secret zeroization. Confirm locally via [`verify_llvm_ct_secret_taint.py`](scripts/verify_llvm_ct_secret_taint.py) and [`check_constant_time_dudect_llvm.sh`](scripts/check_constant_time_dudect_llvm.sh).

<a id="hardware-testbed"></a>

### 05.1 · Hardware Testbed Contributions

Contributors with physical hardware can close the remaining four unfunded verification gates directly. First, compile and run [`dudect_baremetal_1m.c`](bench/dudect_baremetal_1m.c) on an isolated bare-metal CPU core (turbo disabled, pinned affinity, no hypervisor noise) to evaluate `|t| < 4.5` across `1,000,000` traces. Second, execute [`playwright.config.ts`](sim-chaos-fmea/browser-matrix/playwright.config.ts) against non-headless Chromium, Firefox, Safari, and mobile WebGPU GPUs, recording frame pacing from [`timestamp_governor.ts`](packages/ui-cockpit/src/timestamp_governor.ts). Third, deploy [`Caddyfile`](deploy/2vps-multi-asn/Caddyfile) and [`edge-rendezvous.service`](deploy/2vps-multi-asn/edge-rendezvous.service) across two distinct ASNs to measure NAT traversal, RLNC recovery, and Sphinx hop latency over live internet paths. Fourth, on an OCaml/opam host with `easycrypt` and all seven provers installed, run:

```bash
easycrypt specs/easycrypt/DualLpnPcgAndDpfInd.ec
PM_STRICT_PROVERS=1 bash scripts/run_full_audit.sh
```

When submitting telemetry reports, include the CPU microarchitecture, OS kernel, compiler versions (`rustc -V`, `zig version`, `naga --version`), GPU vendor/driver and browser build string (for WebGPU runs), peak Dudect `|t|` score and sample count (`N >= 1,000,000`), commit SHA under test, and SHA-256 digest of raw JSON/CSV logs.

<a id="reference-ledgers"></a>

## 06 · REFERENCE LEDGERS

<details>
<summary><strong>06.1 · Cryptographic Soundness, Inference, and Wire Bounds</strong></summary>

| Subsystem | Exact Bound | Source Module |
| :--- | :--- | :--- |
| Fixed-point field | `FP61` (`2^61 - 1`), `RNS4`/`RNS5` + signed Garner CRT | [`pm-numerics`](crates/pm-numerics/Cargo.toml) |
| Post-quantum suite | FIPS 203 (ML-KEM), 204 (ML-DSA), 205 (SLH-DSA) | [`crypto-zig/`](crypto-zig/) |
| Mixnet & Sphinx | 3-hop Sphinx, `1,088` B Loopix frame | [`pm-pq-onion`](crates/pm-pq-onion/Cargo.toml), [`pm-pq-sig-mixnet`](crates/pm-pq-sig-mixnet/Cargo.toml) |
| Transport framing | `1,152` B wire cap (`< 1,280` B IPv6 MTU), `GF(256)` RLNC | [`pm-fec-transport`](crates/pm-fec-transport/Cargo.toml) |
| Inference & draft | `MLA+Q2` `28.44x`, `E8P` sub-1-bit, `EAGLE-3 Q24` `5.63x` | [`pm-mla-latent`](crates/pm-mla-latent/Cargo.toml), [`pm-eagle-disagg`](crates/pm-eagle-disagg/Cargo.toml) |
| Recursive folding | 16-Ary `LatticeFold+`, `d = 5`, `q = 3329`, `\|c\| <= 1664` | [`pm-lattice-pcd`](crates/pm-lattice-pcd/Cargo.toml) |
| Storage durability | OPFS Merkle DAG, `280` KiB dual align, LRC `(8,4,2)` | [`pm-opfs-dag`](crates/pm-opfs-dag/Cargo.toml) |
| VRAM isolation | TLSF 4-tier watermarks, `12.5%` CoW ceiling | [`pm-tlsf-vram`](crates/pm-tlsf-vram/Cargo.toml) |
| Byzantine safety | 2-level bisection (`<= 6` rounds), `25%` cohort cap | [`pm-verify-adversarial`](crates/pm-verify-adversarial/Cargo.toml) |

</details>

<details>
<summary><strong>06.2 · Live Measured Brotli-11 and Runtime Budgets</strong></summary>

Measured locally with `brotli -q 11` on fresh builds from the current tree (`67` C-ABI fn exports on both WASM targets).

| Artifact | Raw | Brotli-11 | Ceiling | Share | Notes |
| :--- | ---: | ---: | ---: | ---: | :--- |
| `pm_wasm_entry.wasm` (`wasm-release`) | `95,274` B | `30,503` B | `352,256` B | `8.66%` | Pure-Rust, `67` fn exports |
| `planetarymesh_runtime.wasm` (`ThinLTO Zig` `0.15.2`) | `131,940` B | `38,782` B | `352,256` B | `11.01%` | Live build, `67` fn exports |
| `@planetarymesh/browser-shim` | `74,791` B | `13,189` B | `18,432` B | `71.55%` | `21` `.js`, `0` UI imports |
| **Core Combined** (`wasm-release`) | `170,065` B | **`43,692` B** | `370,688` B | **`11.79%`** | Headless runtime floor |
| **Core Combined** (`ThinLTO Zig`) | `206,731` B | **`51,971` B** | `370,688` B | **`14.02%`** | Live Zig-linked floor |
| `@planetarymesh/ui-cockpit` | `170,901` B | **`46,164` B** | `49,152` B | `93.92%` | `17` `.js` + `1` `.css` + `7` `.wgsl` (`<= 46,500` B) |
| `SharedArrayBuffer` arena | `5,115,904` B | — | `5,115,904` B | `100.00%` | `1,249 x 4,096` B, `CL0..CL31` |

</details>

<details>
<summary><strong>06.3 · Master Verification Matrix</strong></summary>

| Suite / Gate | Result | Scope |
| :--- | :--- | :--- |
| **Coq** | `15 / 15` | Field, CRT, and protocol lemmas (`QED`) |
| **Lean 4** | `31 / 31` | Mathlib-free theorems and translation checks |
| **ProVerif** | `15 / 15` | Dolev-Yao secrecy and Sphinx unlinkability |
| **TLA+ (TLC)** | `15 / 15` | Safety, agreement, and liveness models |
| **Quint** | `12 / 12` | State-machine invariants (`MoE`, `VRAM`, `LRC`) |
| **Verus + Z3** | `21 / 21` | `441` verified items across core Rust modules |
| **Kani + CBMC** | `23 / 23` | `17` crates, `98` harnesses, `0` `assume` |
| **Clippy & Rust Tests** | `426 / 426` | `106` suites (`76` non-zero, `0` failed, `0` ignored; `3x` debug + `--release`; `10` fixes + boundary/release tests across `14` modules; `0` code warnings, manifest unused-dep warnings only) |
| **Chaos FMEA** | `46 / 46` | Deterministic fault-injection scenarios (`F01..F46`, `--release`) |
| **WGSL Shaders** | `46 / 46` | Static audit verified locally (`naga` absent in VM; Naga CI gate) |
| **Zig Crypto Tests** | `34 / 34` | Zig `0.15.2` FIPS 203/204/205; LLVM Dudect `\|t\| = 0.270 < 4.500` |
| **C11 Dudect** | Verified | [`dudect_baremetal_1m.c`](bench/dudect_baremetal_1m.c): `-O2 -Wall -Wextra -Werror -Wpedantic` `abs_t = 0.8183`, exit `0`; `-fsanitize=undefined -fno-sanitize-recover=undefined` `abs_t = 0.5135`, `0` UB traps, exit `0` |
| **Playwright Matrix** | `4 / 4` | `--retries=0`: `chromium-dawn`, `firefox-wgpu`, `mobile-tbdr`, `webkit-metal`; `0` console/page/HTTP>=400 errors; `30/30` layout checks (`1440x900`, `1280x720`, `390x844`) |
| **LLVM CT Taint** | Verified | `26` Zig files (`0` violations, `39` audited public-only allowlist hits) |
| **Aeneas Manifest** | Verified | `7` crates / `28` refinement-tracked files |
| **Differential Oracle** | Verified | Cross-implementation Rust vs Zig (`zig=zig_live_pass`) |
| **Hygiene / DAG / Docs** | `19 / 19` | Acyclic DAG, source policy, `67` fn exports, `19/19` canonical docs |
| **EasyCrypt** | Structural | [`DualLpnPcgAndDpfInd.ec`](specs/easycrypt/DualLpnPcgAndDpfInd.ec) — solver host pending |
| **Physical Hardware** | Pending | Bare-metal Dudect `1M`, 4-browser GPU silicon, 2-ASN WAN |

</details>

<details>
<summary><strong>06.4 · Clickable Formal Proof Index (specs/ and crates/*/proofs/)</strong></summary>

| Prover | Artifact | Property |
| :--- | :--- | :--- |
| `Coq` | [ReplicatedSecretSharingMpc.v](specs/coq/ReplicatedSecretSharingMpc.v) | Field arithmetic and modular soundness |
| `Coq` | [MlKem768NttCorrectness.v](specs/coq/MlKem768NttCorrectness.v) | Post-quantum routing and handshake lemma |
| `Lean 4` | [GlobalAbiAndBudgetInvariants.lean](specs/lean4/PlanetaryMesh/Verify/GlobalAbiAndBudgetInvariants.lean) | SAB layout and lock-free invariant |
| `Lean 4` | [GarnerMixedRadixSignTest.lean](specs/lean4/PlanetaryMesh/Numerics/GarnerMixedRadixSignTest.lean) | Exact fixed-point reconstruction bound |
| `ProVerif` | [loopix_gpa_timing_unlinkability.pv](specs/proverif/loopix_gpa_timing_unlinkability.pv) | Dolev-Yao Sphinx unlinkability and secrecy |
| `ProVerif` | [hybrid_x25519_mlkem768_handshake.pv](specs/proverif/hybrid_x25519_mlkem768_handshake.pv) | Session key forward secrecy query |
| `TLA+` | [DagBftControlPlane.tla](specs/tla/DagBftControlPlane.tla) | DAG-BFT quorum safety and agreement |
| `TLA+` | [LazyTwoLevelBisectionGame.tla](specs/tla/LazyTwoLevelBisectionGame.tla) | Bisection dispute liveness bound |
| `Quint` | [cow_vram_12_5_bound.qnt](specs/quint/cow_vram_12_5_bound.qnt) | VRAM copy-on-write `12.5%` ceiling |
| `Quint` | [lrc_8_4_2_opfs_repair.qnt](specs/quint/lrc_8_4_2_opfs_repair.qnt) | OPFS LRC `(8,4,2)` repair invariant |
| `Verus+Z3` | [verus_sab_race_freedom.rs](crates/pm-abi/proofs/verus_sab_race_freedom.rs) | SAB cacheline race-freedom proof |
| `Verus+Z3` | [verus_fp61_u32_limb_mul.rs](crates/pm-webgpu-prover/proofs/verus_fp61_u32_limb_mul.rs) | `FP61` `u32`-limb multiplication safety |
| `Kani+CBMC` | [kani_wire_header_roundtrip.rs](crates/pm-abi/proofs/kani_wire_header_roundtrip.rs) | Wire header encode/decode roundtrip |
| `EasyCrypt` | [DualLpnPcgAndDpfInd.ec](specs/easycrypt/DualLpnPcgAndDpfInd.ec) | Structural audit only (OCaml pending) |

</details>

<details>
<summary><strong>06.5 · 32-Crate Acyclic Kahn DAG Directory Map</strong></summary>

Computed topologically from workspace `Cargo.toml` manifests (`15` crates `#![forbid(unsafe_code)]`, `29` `#![no_std]` + `alloc`, max DAG depth `L9`).

| Layer | Crate | Unsafe | Deps | Summary |
| :--- | :--- | :--- | ---: | :--- |
| L0 | [`pm-abi`](crates/pm-abi/Cargo.toml) | `scoped` | 0 | Frozen `5,115,904` B SAB map, `CL0..CL31` cachelines, wire headers |
| L1 | [`pm-numerics`](crates/pm-numerics/Cargo.toml) | `scoped` | 1 | `RNS4`/`RNS5`, Garner signed CRT, Minami-Ozaki, `E8` lattice math |
| L1 | [`pm-opfs-dag`](crates/pm-opfs-dag/Cargo.toml) | `scoped` | 1 | OPFS Merkle DAG, `280` KiB alignment, LRC `(8,4,2)` repair |
| L1 | [`pm-telemetry-lockfree`](crates/pm-telemetry-lockfree/Cargo.toml) | `scoped` | 1 | Lock-free SPSC ring, `16,384 x 64` B flight recorder |
| L2 | [`pm-fec-transport`](crates/pm-fec-transport/Cargo.toml) | `scoped` | 2 | Banded RLNC, coupled OLIA congestion, `1,152` B MTU framing |
| L2 | [`pm-profiler`](crates/pm-profiler/Cargo.toml) | `scoped` | 2 | Deterministic cycle, roofline, and phase profiler |
| L2 | [`pm-zk-sumcheck`](crates/pm-zk-sumcheck/Cargo.toml) | `scoped` | 2 | Multilinear SumCheck prover and verifier kernels |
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
| L5 | [`pm-mla-latent`](crates/pm-mla-latent/Cargo.toml) | `forbid` | 3 | Multi-head latent attention compression and `E8P` quant |
| L5 | [`pm-pq-sig-mixnet`](crates/pm-pq-sig-mixnet/Cargo.toml) | `forbid` | 3 | ML-DSA-65, SLH-DSA-128s, `1,088` B Loopix mixnet |
| L5 | [`pm-recursive-ivc`](crates/pm-recursive-ivc/Cargo.toml) | `forbid` | 3 | Epoch IVC folding and NTT utilities |
| L5 | [`pm-scheduler`](crates/pm-scheduler/Cargo.toml) | `scoped` | 7 | FedNova weighting, tit-for-tat credits, disaggregated routing |
| L6 | [`pm-eagle-disagg`](crates/pm-eagle-disagg/Cargo.toml) | `forbid` | 4 | `EAGLE-3 Q24` speculative verifier and KV router |
| L6 | [`pm-moe-router`](crates/pm-moe-router/Cargo.toml) | `forbid` | 4 | Sparse MoE expert routing and capacity control |
| L6 | [`pm-pcd-hypernova`](crates/pm-pcd-hypernova/Cargo.toml) | `forbid` | 4 | CCS folding and wire serialization for recursive proofs |
| L6 | [`pm-rln-dht`](crates/pm-rln-dht/Cargo.toml) | `forbid` | 3 | RLN rate limiting and PQ Kademlia DHT Sybil guard |
| L6 | [`pm-verify-adversarial`](crates/pm-verify-adversarial/Cargo.toml) | `scoped` | 4 | 2-level bisection game and `25%` sleeper cohort cap |
| L7 | [`bench`](bench/Cargo.toml) | `scoped` | 5 | Freivalds, `GF(256)`, SAB, and C11 Dudect suite |
| L7 | [`pm-webgpu-prover`](crates/pm-webgpu-prover/Cargo.toml) | `forbid` | 3 | `FP61` `u32`-limb multiply and WebGPU prover dispatch |
| L8 | [`pm-lattice-pcd`](crates/pm-lattice-pcd/Cargo.toml) | `forbid` | 3 | Lattice-based proof-carrying data accumulator bounds |
| L9 | [`pm-wasm-entry`](crates/pm-wasm-entry/Cargo.toml) | `scoped` | 28 | CDylib WASM entrypoint (`67` fn exports, `env.memory`) |
| L9 | [`sim-chaos-fmea`](sim-chaos-fmea/Cargo.toml) | `scoped` | 28 | `46`-scenario deterministic fault-injection simulator |

</details>

<details>
<summary><strong>06.6 · Frozen 5,115,904-Byte SharedArrayBuffer Register Map (CL0..CL31)</strong></summary>

Source of truth: [`sab_memory_map.rs`](crates/pm-abi/src/sab_memory_map.rs), [`sab_ext_cl17_cl24.rs`](crates/pm-abi/src/sab_ext_cl17_cl24.rs), and [`sab_cl17_cl24_reader.ts`](packages/ui-cockpit/src/sab_cl17_cl24_reader.ts).

| Region | Cachelines / Count | Offset (Hex / B) | Size (B) | Role |
| :--- | :--- | ---: | ---: | :--- |
| Control & telemetry | `CL0..CL12` (`13 x 128`) | `0x000000` (`0`) | `1,664` | Atomics, flags, epoch |
| SPSC control ext | `CL13..CL16` (`4 x 128`) | `0x000680` (`1,664`) | `512` | Head/tail cacheline split |
| Plane control ext | `CL17..CL24` (`8 x 128`) | `0x000880` (`2,176`) | `1,024` | Active plane & FNV-1a |
| Reserved headroom | `CL25..CL31` (`7 x 128`) | `0x000C80` (`3,200`) | `896` | Free aligned expansion |
| SPSC Ring | `128` KiB lock-free | `0x001000` (`4,096`) | `131,072` | Worker-to-UI commands |
| Flight Recorder | `16,384 x 64` B | `0x021000` (`135,168`) | `1,048,576` | Circular event trace |
| Plane 0 | Triple-buffer slot `0` | `0x121000` (`1,183,744`) | `1,310,720` | Writer / reader snap |
| Plane 1 | Triple-buffer slot `1` | `0x261000` (`2,494,464`) | `1,310,720` | Writer / reader snap |
| Plane 2 | Triple-buffer slot `2` | `0x3A1000` (`3,805,184`) | `1,310,720` | Writer / reader snap |

Partition closure (`0x000000..0x4E1000`): `4,096 + 131,072 + 1,048,576 + 3 x 1,310,720 = 5,115,904` B (`1,249` pages of `4,096` B, `0` B overlap). Readers verify the FNV-1a checksum across plane header and sequence number to drop torn frames without locks.

</details>

<details>
<summary><strong>06.7 · Per-Crate Kani Ledger (17 Crates, 23 Files, 98 Harnesses)</strong></summary>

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
<summary><strong>06.8 · 46-Scenario Chaos FMEA Fault Catalog (F01..F46)</strong></summary>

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
<summary><strong>06.9 · Release v1.0.0 Cryptographic Verification Certificate (6097605)</strong></summary>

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
<summary><strong>06.10 · Canonical Engineering Documentation Index (19/19 Docs)</strong></summary>

| Group | Document | Title |
| :--- | :--- | :--- |
| `about` | [purpose-and-authorship.md](docs/about/purpose-and-authorship.md) | Purpose and Anonymous Authorship |
| `engineering` | [01_SYSTEM_ARCHITECTURE_AND_FROZEN_ABI.md](docs/engineering/01_SYSTEM_ARCHITECTURE_AND_FROZEN_ABI.md) | System Architecture and Frozen Binary ABI |
| `engineering` | [02_POST_QUANTUM_CRYPTO_AND_MPC_PROTOCOL.md](docs/engineering/02_POST_QUANTUM_CRYPTO_AND_MPC_PROTOCOL.md) | Post-Quantum Cryptography, MPC, Signatures, and Mixnet Protocols |
| `engineering` | [03_WEBGPU_MLIR_MEGAKERNEL_AND_PROVER.md](docs/engineering/03_WEBGPU_MLIR_MEGAKERNEL_AND_PROVER.md) | WebGPU Compute, MLIR Compiler, Megakernel, and GPU Prover |
| `engineering` | [04_FORMAL_VERIFICATION_MATRIX_132_PROVERS.md](docs/engineering/04_FORMAL_VERIFICATION_MATRIX_132_PROVERS.md) | Formal Verification Matrix for 132 Prover Artifacts and EasyCrypt |
| `engineering` | [05_CHAOS_FMEA_46_AND_SECURITY_THREAT_MODEL.md](docs/engineering/05_CHAOS_FMEA_46_AND_SECURITY_THREAT_MODEL.md) | Chaos FMEA 46 Scenarios and Security Threat Model |
| `engineering` | [06_REPRODUCIBILITY_CI_AND_EPISTEMIC_LEDGER.md](docs/engineering/06_REPRODUCIBILITY_CI_AND_EPISTEMIC_LEDGER.md) | Reproducibility, CI Gates, and Epistemic Verification Ledger |
| `engineering` | [architecture-overview.md](docs/engineering/architecture-overview.md) | PlanetaryMesh System Architecture Overview |
| `engineering` | [binary-abi-and-wire.md](docs/engineering/binary-abi-and-wire.md) | Frozen Binary SAB ABI and Wire Framing Specification |
| `engineering` | [consensus-transport-and-storage.md](docs/engineering/consensus-transport-and-storage.md) | Consensus, Ring Attention Scheduling, Multi-Path FEC Transport, and Storage |
| `engineering` | [cryptography-and-mpc.md](docs/engineering/cryptography-and-mpc.md) | Cryptography, MPC Protocols, Post-Quantum PCD, and Onion Transport |
| `engineering` | [formal-verification-and-fmea.md](docs/engineering/formal-verification-and-fmea.md) | Formal Verification Matrix, 132 Provers, and 46 Chaos FMEA Scenarios |
| `engineering` | [numerics-and-compiler.md](docs/engineering/numerics-and-compiler.md) | Deterministic Numerics, Ternary LUT, PagedKV, and Compiler Pipeline |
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

---

<p align="center">
  <code>PLANETARYMESH(7)</code> · Authored by Anonymous Author (Independent Systems Contributor).<br />
  Dual-licensed under Apache-2.0 OR MIT (<a href="LICENSE">LICENSE</a>). Security disclosures: <a href="SECURITY.md">SECURITY.md</a>.<br />
  Orbital imagery and Earth textures: NASA Expedition 30 and NASA Visible Earth (Public Domain).
</p>
