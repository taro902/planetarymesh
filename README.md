<p align="center"><img src="assets/media/hero_orbital.jpg" alt="PlanetaryMesh" width="100%"></p>

<div align="center">
  <p>
    <img src="https://img.shields.io/badge/release-v1.0.0-EA580C?style=flat-square&amp;labelColor=18181B" alt="v1.0.0" />
    <img src="https://img.shields.io/badge/crates-32%20zero--dep-D97706?style=flat-square&amp;labelColor=18181B" alt="32 Crates" />
    <img src="https://img.shields.io/badge/wasm-34.9%20KB%20br11-2563EB?style=flat-square&amp;labelColor=18181B" alt="34.9 KB WASM" />
    <img src="https://img.shields.io/badge/wgsl-46%20shaders-7C3AED?style=flat-square&amp;labelColor=18181B" alt="46 WGSL Shaders" />
    <img src="https://img.shields.io/badge/proofs-132%2F132-059669?style=flat-square&amp;labelColor=18181B" alt="132/132 Proofs" />
    <img src="https://img.shields.io/badge/fmea-46%2F46-059669?style=flat-square&amp;labelColor=18181B" alt="46/46 FMEA" />
  </p>

  <p>
    <a href="#what-this-is">What This Is</a>
    &nbsp;&middot;&nbsp;
    <a href="#live-audit">Live Audit</a>
    &nbsp;&middot;&nbsp;
    <a href="#architecture-and-dataflow">Architecture</a>
    &nbsp;&middot;&nbsp;
    <a href="#math-and-geometry">Geometry</a>
    &nbsp;&middot;&nbsp;
    <a href="#verification-evidence">Verification</a>
    &nbsp;&middot;&nbsp;
    <a href="#engineering-dossiers">Dossiers</a>
    &nbsp;&middot;&nbsp;
    <a href="#documentation">Docs</a>
  </p>
</div>

> [!WARNING]
> **Experimental research/reference implementation. Not validated on physical hardware yet.**
>
> Apologies up front to anyone hoping to drop this into production tonight: PlanetaryMesh `v1.0.0` has not been battle-tested on real bare-metal infrastructure. The Rust/Zig/TypeScript/C code, WASM size gates, WGSL shader validation, `46/46` release Chaos FMEA simulations, and `132/132` core formal proofs have been run in Linux VM and CI environments with reproducible receipts below, but **physical hardware validation has not happened yet**.
>
> This project is built independently with no outside funding, so there is currently no budget to rent bare-metal multi-ASN VPS clusters, isolate non-VM CPUs for 1M-sample Dudect timing runs, or run a physical 4-browser WebGPU hardware matrix. CI currently executes WebGPU tests under ANGLE/SwiftShader, and [`specs/easycrypt/DualLpnPcgAndDpfInd.ec`](specs/easycrypt/DualLpnPcgAndDpfInd.ec) has a structural audit only pending a provisioned OCaml/opam host.
>
> Real bare-metal timing, physical GPU profiling, and multi-ASN internet measurements will be executed, published, and iterated on as hardware access and funding become available. If you have spare bare-metal machines, real consumer GPUs across vendors, or two VPS nodes on distinct ASNs, the harnesses are already sitting in [`bench/dudect_baremetal_1m.c`](bench/dudect_baremetal_1m.c), [`deploy/2vps-multi-asn/`](deploy/2vps-multi-asn/), and [`sim-chaos-fmea/browser-matrix/`](sim-chaos-fmea/browser-matrix/): run them and open an issue or PR with raw numbers.

## What This Is

Most distributed-AI repos ship a bloated Python wrapper, slap an opaque cloud API behind a neat diagram, and cross their fingers that nobody reads the arithmetic. PlanetaryMesh takes the opposite bet: a browser-native, peer-to-peer WebGPU inference runtime written in Rust, freestanding Zig, WGSL, and an MLIR dialect, with fixed-point deterministic math, post-quantum cryptography, and verifiable execution built straight into the core so untrusted consumer browsers can cooperate without handing every token and weight shard to a rented data center.

There are zero external crates.io dependencies anywhere in the workspace. All `32` Cargo crates form an acyclic DAG (`leaf=pm-abi`, `top=sim-chaos-fmea`) checked by Kahn topological sorting on every audit run. All `29` crates under [`crates/`](crates/) build `#![no_std]` with `alloc`, and `15` core protocol crates enforce `#![forbid(unsafe_code)]`. Every remaining `unsafe` block is isolated to the C-ABI boundary inside [`crates/pm-wasm-entry/`](crates/pm-wasm-entry/) and the pointer helper `control_page_from_ptr` in [`crates/pm-abi/src/sab_memory_map.rs`](crates/pm-abi/src/sab_memory_map.rs).

The repository rules are deliberately unforgiving: [`scripts/verify_source_hygiene.py`](scripts/verify_source_hygiene.py) fails CI on any `unwrap()`, `expect()`, `panic!()`, `sorry`, `Admitted.`, `kani::assume(`, `native_decide`, or stray source comment across Rust, Zig, WGSL, TypeScript, C, TableGen, Python, and formal specs. When consumer GPUs disagree on IEEE rounding, peers lie about matrix multiplies, or home routers drop 30% of UDP packets in a burst, deterministic integer arithmetic, machine-checked invariants, and fail-closed rejection beat floating-point drift and polite hand-waving every time.

## Live Audit

<p align="center"><img src="assets/media/live_terminal_audit.gif" alt="PlanetaryMesh live audit output" width="100%"></p>

Reproduce the same checks locally:

```bash
python3 scripts/verify_workspace_dag.py
python3 scripts/verify_source_hygiene.py && python3 scripts/verify_docs_style.py
python3 scripts/verify_llvm_ct_secret_taint.py && python3 scripts/verify_differential_oracle.py
cargo test --release -p sim-chaos-fmea --no-fail-fast
```

Note on local WASM builds: compiling [`crates/pm-wasm-entry/`](crates/pm-wasm-entry/) without `zig` installed omits the optional static `libpm_crypto.a` archive (`build.rs` guards it behind `pm_crypto_linked`), producing a smaller pure-Rust `92,289` B raw / `29,320` B Brotli-11 module with `67` function exports plus `memory`. CI links Zig `0.15.2` `libpm_crypto.a` for the `121,392` B raw / `34,920` B Brotli-11 receipt listed below.

## Architecture and Dataflow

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
    WGSL["46 WGSL Shaders: uber_23, uber_24, pass_07_hyperbolic_mesh_10k (<= 300 us)"]
  end

  subgraph L5["5. Cryptographic Proof and Folding"]
    PROVER["pm-webgpu-prover: Fp61Ext2 (p = 2^61 - 1) 31+30-bit Limb NTT / SumCheck"]
    FOLD["pm-lattice-pcd: 16-Ary LatticeFold+ (d=5, 1,048,576 leaves, q=3329, |c|<=1664)"]
    CHECK["Freivalds 2^-101.9972 + LogUp 2^-100.4262 + 4-Ary HyperNova/WHIR"]
  end

  subgraph L6["6. Lock-Free Browser Runtime"]
    ABI["pm-abi + pm-wasm-entry: 5,115,904 B 128B-Aligned SAB (CL0..CL31), 67 fn exports"]
    UI["browser-shim + ui-cockpit: 131 KB SPSC, 16,384x64 B 60 Hz Ring, 0 B headless UI"]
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

### Locked Runtime Budgets and Wire Constants

| Surface | Measured / Locked | Hard Ceiling | Utilization and Notes |
| :--- | :--- | :--- | :--- |
| Core WASM (`planetarymesh_runtime.wasm`, with `libpm_crypto.a`) | `34,920` B (Brotli-11) | `352,256` B | `9.91%` of `344` KiB gate; `121,392` B raw; `67` fn exports (`68` total incl. `memory`) |
| Standalone Rust WASM (without Zig `libpm_crypto.a`) | `29,320` B (Brotli-11) | `352,256` B | `92,289` B raw; `67` fn exports + `memory`; compiled locally on this VM |
| TypeScript Core Shim (`@planetarymesh/browser-shim`) | `11,020` B (Brotli-11) | `18,432` B | `59.79%` of `18` KiB gate |
| Core Combined Bundle | `<= 48,919` B | `370,688` B | `362` KiB hard CI gate ([`scripts/verify_brotli_budget_362kib.sh`](scripts/verify_brotli_budget_362kib.sh)) |
| Lazy WebGPU Telemetry Cockpit | `26,507` B (Brotli-11) | `49,152` B | `53.93%` of `48` KiB gate; `0` B loaded in headless or worker mode |
| SharedArrayBuffer Layout | `5,115,904` B | `5,115,904` B | Frozen `1,249` pages (`4,096` B); `128` B aligned `CL0..CL31` |
| Authenticated Wire Packet | `<= 1,152` B | `< 1,280` B | `32` B big-endian header + `<= 1,120` B payload (`128` B under IPv6 Min MTU) |
| Loopix Mixnet Frame | `1,088` B fixed | `< 1,280` B | `32` B wire header + `32` B cell header + `1,024` B body |
| WebGPU Visualization Frame | `<= 300` us | `300` us | 6-pass N-2 `timestamp-query` PI governor (`18+34+68+74+58+48` us) |

## Math and Geometry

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

## Verification Evidence

Every claim is tagged by its exact epistemic class: `Machine-Checked` (discharged by compiler, solver, or proof assistant in CI or provisioned host), `Structural Audit` (checked statically by deterministic repository scripts without invoking external solvers), or `Hardware-Pending` (not yet executed on dedicated physical machines).

### Master Verification Matrix

| Suite / Gate | Version | Observed Count | Scope Tag | Details |
| :--- | :--- | :--- | :--- | :--- |
| Coq | `8.16.1` | `15/15` | `Machine-Checked` | `specs/coq/*.v`, `0` `Admitted.`, `ExtractionToLlvmIr.v` compiled last |
| Lean 4 (core only) | `4.20.0` | `31/31` | `Machine-Checked` | `specs/lean4/PlanetaryMesh/**/*.lean` (excl. `lakefile.lean`), `0` `sorry`, no Mathlib |
| ProVerif | `2.05` | `15/15` | `Machine-Checked` | `specs/proverif/*.pv`, `RESULT` present, `0` falsified queries |
| TLA+ (`TLC2`) | `1.8.0` | `15/15` | `Machine-Checked` | `specs/tla/*.tla`, `0` deadlocks/invariant violations (`EndToEndMeshLiveness.tla`: `1,041` states / `306` distinct) |
| Quint | `0.35.0` | `12/12` | `Machine-Checked` | `specs/quint/*.qnt`, `typecheck` + `run --invariant=invAll` |
| Verus + Z3 | `0.2026.12.13` / `4.16.0` | `21/21` (`441` verified items) | `Machine-Checked` | `crates/*/proofs/verus_*.rs`, `0` errors |
| Kani + CBMC | `0.68.0` / `6.11.0` | `23/23` files (`17/17` crates, `98/98` harnesses) | `Machine-Checked` | `crates/*/proofs/kani_*.rs`, `0` `kani::assume` |
| Rust Clippy & Tests | `nightly-2026-10-01` | `0` warnings, `290/290` tests | `Machine-Checked` | `32/32` crates (`0` external deps), `-D warnings` |
| Chaos FMEA (`--release`) | `sim-chaos-fmea` | `46/46` | `Machine-Checked` | All `F01..F46` scenarios under `cargo test --release -p sim-chaos-fmea --no-fail-fast` |
| WGSL Shader Validation | `naga 31.0.1` | `46/46` | `Machine-Checked` | `39` uber-kernels + `7` cockpit shaders incl. `pass_07_hyperbolic_mesh_10k.wgsl` |
| Freestanding Zig Crypto | `0.15.2` | `31/31` | `Machine-Checked` | `27` `.zig` + `4` `.ll` under `crypto-zig/` (incl. FIPS 203 `2/2`, FIPS 205 `2/2`) |
| WASM32 Brotli-11 Budget | Node / `brotli` | `34,920 / 352,256` B (`9.91%`) | `Machine-Checked` | `67` fn exports (`68` total); Core Combined `<= 48,919 / 370,688` B; UI Cockpit `26,507 / 49,152` B (`53.93%`, `0` B headless) |
| LLVM IR CT Secret Taint | Python script | `4 .ll / 10 fns / 23 .zig / 0 violations` | `Structural Audit` | [`scripts/verify_llvm_ct_secret_taint.py`](scripts/verify_llvm_ct_secret_taint.py); public non-secret `@mod` noted in [`dyadic_phi_rotate61.zig`](crypto-zig/src/fields/dyadic_phi_rotate61.zig) and [`garner_mrc_signed.zig`](crypto-zig/src/fields/garner_mrc_signed.zig) |
| Aeneas Refinement Manifest | Python script | `7` crates / `28` unique files / `0` missing | `Structural Audit` | [`scripts/verify_aeneas_refinement_manifest.py`](scripts/verify_aeneas_refinement_manifest.py), SHA-256 `4cb699fb57b960e5c0c84179d35727e64e8f27763c0af38adcb75ef3ef6c1148` |
| Differential Oracle | Python / Zig | `0`-bit diff (`zig_live_pass` with Zig) | `Structural Audit` | [`scripts/verify_differential_oracle.py`](scripts/verify_differential_oracle.py); reports `zig=python_ref_only` if `zig` is absent |
| C11 Dudect Compilation | `cc -Werror` | Clean compile | `Structural Audit` | `cc -O2 -std=c11 -Wall -Wextra -Werror bench/dudect_baremetal_1m.c -lm` |
| Hygiene, DAG & Docs | Python scripts | `19/19` docs, `0` comments/tokens | `Structural Audit` | [`verify_workspace_dag.py`](scripts/verify_workspace_dag.py), [`verify_source_hygiene.py`](scripts/verify_source_hygiene.py), [`verify_docs_style.py`](scripts/verify_docs_style.py) |
| EasyCrypt Game-Hopping | `easycrypt` | `177` lines, `16` declarations, `0` `admit`/`abort` | `Structural Audit` | [`specs/easycrypt/DualLpnPcgAndDpfInd.ec`](specs/easycrypt/DualLpnPcgAndDpfInd.ec), SHA-256 `936e82731f8b4bc896cb34ecb2512bbf9a84890cbdd35c60cbce056e69932b98` (pending OCaml/opam host) |
| Physical Hardware Matrix | Bare metal / VPS / GPUs | Not run | `Hardware-Pending` | [`bench/dudect_baremetal_1m.c`](bench/dudect_baremetal_1m.c), physical 4-browser WebGPU, [`deploy/2vps-multi-asn/`](deploy/2vps-multi-asn/) |

Note on the two public-CRT Zig helpers excluded from the constant-time key-handling scan list: [`crypto-zig/src/fields/dyadic_phi_rotate61.zig`](crypto-zig/src/fields/dyadic_phi_rotate61.zig) line `29` and [`crypto-zig/src/fields/garner_mrc_signed.zig`](crypto-zig/src/fields/garner_mrc_signed.zig) line `65` use `@mod` on public moduli outside secret key material. They are listed explicitly instead of hidden.

### Clickable Proof Highlights

| Prover | File | What It Establishes |
| :--- | :--- | :--- |
| Coq | [`specs/coq/AjtaiModuleHomomorphism.v`](specs/coq/AjtaiModuleHomomorphism.v) | Ajtai lattice module commitment homomorphism over `q = 3,329, n = 256` |
| Coq | [`specs/coq/ZeroSpecGapRefinement.v`](specs/coq/ZeroSpecGapRefinement.v) | Branchless `Fp61` addition, arithmetic `ct_select`, two-limb packing injectivity, transitive `Refines` |
| Coq | [`specs/coq/ExtractionToLlvmIr.v`](specs/coq/ExtractionToLlvmIr.v) | Fiat-Crypto extraction driver (compiled last in Coq ordering) |
| Lean 4 | [`specs/lean4/PlanetaryMesh/Verify/LatticeFold16ArySoundness.lean`](specs/lean4/PlanetaryMesh/Verify/LatticeFold16ArySoundness.lean) | 16-ary `LatticeFold+` soundness and Ajtai norm constraints |
| Lean 4 | [`specs/lean4/PlanetaryMesh/Verify/GlobalAbiAndBudgetInvariants.lean`](specs/lean4/PlanetaryMesh/Verify/GlobalAbiAndBudgetInvariants.lean) | `5,115,904` B SAB closure, `CL17..CL24` alignment/disjointness, IPv6 MTU bound, inventory closure |
| Lean 4 | [`specs/lean4/PlanetaryMesh/Verify/ZeroSpecGapRefinement.lean`](specs/lean4/PlanetaryMesh/Verify/ZeroSpecGapRefinement.lean) | Core-only proof of `ctSelectArith_eq_ctSelect`, `fp61AddBranchless_eq_mod`, carry-fold modulo `P61` |
| TLA+ | [`specs/tla/EndToEndMeshLiveness.tla`](specs/tla/EndToEndMeshLiveness.tla) | Pipeline ordering, no unproved SAB commit, forensic count bound, slashed-node exclusion |
| Quint | [`specs/quint/tit_for_tat_accounting.qnt`](specs/quint/tit_for_tat_accounting.qnt) | Integer credit conservation, debt cap, and throttling (`invAll`) |
| Verus | [`crates/pm-abi/proofs/verus_sab_cl17_cl24_invariants.rs`](crates/pm-abi/proofs/verus_sab_cl17_cl24_invariants.rs) | `36` region-pair + `28` `CL17..CL24`-pair disjointness checks and magic injectivity |
| Verus | [`crates/pm-verify-adversarial/proofs/verus_zero_spec_gap_refinement.rs`](crates/pm-verify-adversarial/proofs/verus_zero_spec_gap_refinement.rs) | Constant-time `exec_ct_select_u64` (`bit_vector`), `exec_fp61_add_canonical`, `exec_saturating_credit_add` |
| Kani | [`crates/pm-scheduler/proofs/kani_tit_for_tat_accounting.rs`](crates/pm-scheduler/proofs/kani_tit_for_tat_accounting.rs) | Conservation, `u64::MAX` overflow freedom, free-rider throttling, monotonic redemption (`unwind(66)`) |
| Kani / Verus | [`crates/pm-wgsl-jit/proofs/`](crates/pm-wgsl-jit/proofs/) | Runtime WGSL validation and specialization bounds safety |
| EasyCrypt | [`specs/easycrypt/DualLpnPcgAndDpfInd.ec`](specs/easycrypt/DualLpnPcgAndDpfInd.ec) | Two-party DPF share hiding and Dual-LPN PCG 3-game hop bound (`Structural Audit` pending opam host) |

## Engineering Dossiers

<details>
<summary><strong>1. All 32 Acyclic Zero-Dependency Crates</strong></summary>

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
<summary><strong>3. Per-Crate Kani Verification Breakdown (17/17 Crates, 98/98 Harnesses, 0 kani::assume)</strong></summary>

<br />

| Crate | Proof Directory | Harnesses | `kani::assume` |
| :--- | :--- | ---: | ---: |
| `pm-abi` | [`crates/pm-abi/proofs/`](crates/pm-abi/proofs/) | `7` | `0` |
| `pm-fec-transport` | [`crates/pm-fec-transport/proofs/`](crates/pm-fec-transport/proofs/) | `6` | `0` |
| `pm-lattice-pcd` | [`crates/pm-lattice-pcd/proofs/`](crates/pm-lattice-pcd/proofs/) | `5` | `0` |
| `pm-mla-latent` | [`crates/pm-mla-latent/proofs/`](crates/pm-mla-latent/proofs/) | `6` | `0` |
| `pm-mpc-fss` | [`crates/pm-mpc-fss/proofs/`](crates/pm-mpc-fss/proofs/) | `6` | `0` |
| `pm-mpc-pcg` | [`crates/pm-mpc-pcg/proofs/`](crates/pm-mpc-pcg/proofs/) | `3` | `0` |
| `pm-mpc-rss` | [`crates/pm-mpc-rss/proofs/`](crates/pm-mpc-rss/proofs/) | `5` | `0` |
| `pm-numerics` | [`crates/pm-numerics/proofs/`](crates/pm-numerics/proofs/) | `15` | `0` |
| `pm-opfs-dag` | [`crates/pm-opfs-dag/proofs/`](crates/pm-opfs-dag/proofs/) | `8` | `0` |
| `pm-pcd-hypernova` | [`crates/pm-pcd-hypernova/proofs/`](crates/pm-pcd-hypernova/proofs/) | `3` | `0` |
| `pm-rln-dht` | [`crates/pm-rln-dht/proofs/`](crates/pm-rln-dht/proofs/) | `6` | `0` |
| `pm-scheduler` | [`crates/pm-scheduler/proofs/`](crates/pm-scheduler/proofs/) | `8` | `0` |
| `pm-tlsf-vram` | [`crates/pm-tlsf-vram/proofs/`](crates/pm-tlsf-vram/proofs/) | `3` | `0` |
| `pm-verify-adversarial` | [`crates/pm-verify-adversarial/proofs/`](crates/pm-verify-adversarial/proofs/) | `3` | `0` |
| `pm-webgpu-prover` | [`crates/pm-webgpu-prover/proofs/`](crates/pm-webgpu-prover/proofs/) | `6` | `0` |
| `pm-wgsl-jit` | [`crates/pm-wgsl-jit/proofs/`](crates/pm-wgsl-jit/proofs/) | `3` | `0` |
| `pm-zk-sumcheck` | [`crates/pm-zk-sumcheck/proofs/`](crates/pm-zk-sumcheck/proofs/) | `5` | `0` |
| **Total (`23` files)** | `crates/*/proofs/kani_*.rs` | **`98`** | **`0`** |

</details>

<details>
<summary><strong>4. 46-Scenario Chaos FMEA Coverage and Hardware Testing Roadmap</strong></summary>

<br />

All `46` integration test binaries (`F01..F46`) under [`sim-chaos-fmea/scenarios/`](sim-chaos-fmea/scenarios/) pass deterministically in `--release` mode with zero panics and fail-closed rejection:

| Category | Count | Covered Faults |
| :--- | ---: | :--- |
| Numerics, GPU stability, and frame budget | `3` | RNS vs Minami-Ozaki outliers, TDR/jetsam bank conflicts, `300` us 4K DPI frame overrun |
| Partitions, clocks, FEC, and handoffs | `5` | 50% partition + 100K flash crowd, NTP/dcSCTP bloat, RLNC pollution, 0-RTT Wi-Fi/5G handoff, 30% burst-loss FEC |
| Memory, FedNova, thermal, MoE, and Ring | `6` | `12.5%` CoW OOM + multi-tab collision, heterogeneous FedNova steps, thermal hedge storms, indirect queue saturation, MoE hotspot churn, mid-prefix Ring Attention churn |
| Adversarial proofs, BFT, and Sybils | `6` | Freivalds collusion, 6-round bisection griefing, 500-node sleeper Sybil eclipse, BGP/RTT spoof, 33% DAG-BFT equivocation, 1-bit LogUp backdoor |
| Storage, MPC, PCD, and PQ privacy | `10` | OPFS triple erasure / Safari ITP, PoSt timeout LRC, RSS/PCG forgery, IVC/WHIR splice forgery, ternary bitflip / PagedKV isolation, `ML-KEM-768` downgrade, GPU governor overrun, Flight Recorder wraparound |
| Inference, folding, privacy, and accounting | `16` | MLA Q2 fault, E8P bitflip, WebGPU SumCheck forgery, EAGLE-3 rollback, disaggregated KV reroute, MPC-FSS DPF/DCF share corruption, Loopix replay drop, ZK-RLN double-signal slashing, megakernel shmem `> 16,384` B reject, `LatticeFold+` norm `> 1,664` reject, LoRA Byzantine L2 clip, PIR OOB privacy pad, CT taint lockdown, Tit-for-Tat `DebtCapExceeded`, `CL17..CL24` torn-write guard, multi-fault cascade forensic replay |

Physical hardware checks still awaiting funded machines (open to community PRs with raw output logs):

```bash
cc -O2 -std=c11 -Wall -Wextra -Werror bench/dudect_baremetal_1m.c -lm -o /tmp/dudect_1m
taskset -c 0 /tmp/dudect_1m

npx playwright test -c sim-chaos-fmea/browser-matrix/playwright.config.ts

ls -la deploy/2vps-multi-asn/
```

</details>

<details>
<summary><strong>5. Release v1.0.0 Cryptographic Verification Certificate and Reproducibility</strong></summary>

<br />

Tag `v1.0.0` remains pinned unmodified to the audited baseline commit below:

| Artifact | Verified Value |
| :--- | :--- |
| Tag `v1.0.0` Commit SHA | `609760510cc87cbd150d998dee696868d9e8482b` |
| Tag `v1.0.0` Tree SHA | `0ad33d426288ae3e0c77b95f217559fb25285a18` |
| Repository Merkle Root | `e6ad4100c8197f29b5ea5eabd490fb96c49e389683a1140dcb21b0682308f194` |
| Archive (`planetarymesh-v1.0.0-verified.zip`) | `699` files, `1,180,166` B, SHA-256 `6ddaa19367acd5d20824c250d92586f4894093c3fa74abd98fcfb21010a92318` |
| Aeneas Refinement Manifest (`7` crates / `28` files) | SHA-256 `4cb699fb57b960e5c0c84179d35727e64e8f27763c0af38adcb75ef3ef6c1148` |
| `rust-toolchain.toml` | SHA-256 `949e61c40ca6afad135644bbba4e0b66fa8abaf460369d4b14ff146c4f26492c` |
| `sim-chaos-fmea/browser-matrix/playwright.config.ts` | SHA-256 `ba4de0058553db229f972b891a055bd6c91b8e9dd63672d94ef5482b6d02a9a9` |
| `specs/easycrypt/DualLpnPcgAndDpfInd.ec` | SHA-256 `936e82731f8b4bc896cb34ecb2512bbf9a84890cbdd35c60cbce056e69932b98` |

Full local and strict-prover reproducibility commands:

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
bash scripts/run_full_audit.sh
PM_STRICT_PROVERS=1 bash scripts/run_full_audit.sh
```

</details>

## Documentation

All `19` canonical markdown docs under [`docs/`](docs/) plus root security and licensing files:

- Engineering dossiers:
  [`01_SYSTEM_ARCHITECTURE_AND_FROZEN_ABI.md`](docs/engineering/01_SYSTEM_ARCHITECTURE_AND_FROZEN_ABI.md) &middot;
  [`02_POST_QUANTUM_CRYPTO_AND_MPC_PROTOCOL.md`](docs/engineering/02_POST_QUANTUM_CRYPTO_AND_MPC_PROTOCOL.md) &middot;
  [`03_WEBGPU_MLIR_MEGAKERNEL_AND_PROVER.md`](docs/engineering/03_WEBGPU_MLIR_MEGAKERNEL_AND_PROVER.md) &middot;
  [`04_FORMAL_VERIFICATION_MATRIX_132_PROVERS.md`](docs/engineering/04_FORMAL_VERIFICATION_MATRIX_132_PROVERS.md) &middot;
  [`05_CHAOS_FMEA_46_AND_SECURITY_THREAT_MODEL.md`](docs/engineering/05_CHAOS_FMEA_46_AND_SECURITY_THREAT_MODEL.md) &middot;
  [`06_REPRODUCIBILITY_CI_AND_EPISTEMIC_LEDGER.md`](docs/engineering/06_REPRODUCIBILITY_CI_AND_EPISTEMIC_LEDGER.md)
- Reference guides:
  [`architecture-overview.md`](docs/engineering/architecture-overview.md) &middot;
  [`binary-abi-and-wire.md`](docs/engineering/binary-abi-and-wire.md) &middot;
  [`numerics-and-compiler.md`](docs/engineering/numerics-and-compiler.md) &middot;
  [`cryptography-and-mpc.md`](docs/engineering/cryptography-and-mpc.md) &middot;
  [`consensus-transport-and-storage.md`](docs/engineering/consensus-transport-and-storage.md) &middot;
  [`formal-verification-and-fmea.md`](docs/engineering/formal-verification-and-fmea.md)
- About and localized user guides:
  [`purpose-and-authorship.md`](docs/about/purpose-and-authorship.md) &middot;
  [`en`](docs/guides/en/user-guide.md) &middot;
  [`de`](docs/guides/de/user-guide.md) &middot;
  [`es`](docs/guides/es/user-guide.md) &middot;
  [`id`](docs/guides/id/user-guide.md) &middot;
  [`ja`](docs/guides/ja/user-guide.md) &middot;
  [`zh`](docs/guides/zh/user-guide.md)
- Security and license:
  [`SECURITY.md`](SECURITY.md) &middot; [`LICENSE`](LICENSE) &middot; [`Cargo.toml`](Cargo.toml)

## Media Credits

- `assets/media/hero_orbital.jpg`: *ISS-30 Night lights of the cities of Ireland and the United Kingdom*, NASA Johnson Space Center / [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:ISS-30_Night_lights_of_the_cities_of_Ireland_and_the_United_Kingdom.jpg), Public Domain.
- `assets/media/hyperbolic_honeycomb.gif`: *7-3-3 Hyperbolic Honeycomb Rotating* by Roice Nelson (`Roice3`), [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:7-3-3_Hyperbolic_Honeycomb_Rotating.gif), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).
- `assets/media/orbital_constellation.gif`: *Blue Marble Earth* (`SVS #2709`), [NASA GSFC Scientific Visualization Studio](https://svs.gsfc.nasa.gov/2709), Public Domain.
- `assets/media/hopf_fibration_3sphere.gif`: *Circles in the three sphere* by Brnbrnz, [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Circles_in_the_three_sphere.gif), [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).
- `assets/media/voronoi_mesh_partition.gif`: *Voronoi growth euclidean* by Jahobr, [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Voronoi_growth_euclidean.gif), [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
- `assets/media/live_terminal_audit.gif`: captured directly from live executions of this repository's Python verification scripts, release `sim-chaos-fmea` suite, and compiled WASM32 Brotli-11 export check against commit `6097605`.

---

Authored by `Anonymous Author (Independent Systems Contributor)`. Dual-licensed under `Apache-2.0 OR MIT` ([`LICENSE`](LICENSE)).
