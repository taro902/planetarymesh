# Reproducibility, CI Gates, and Epistemic Verification Ledger

Author: Anonymous Author (Independent Systems Contributor).

This document records the exact, honest verification categories for PlanetaryMesh v1.0.0 across local developer environments, CI runners, and external hardware or multi-ASN deployments. Zero claims are upgraded beyond executed evidence.

## Verification Categories

1. `Machine-Checked`: formal proofs and model checks (`132` core prover files plus `1` EasyCrypt specification) verified only when executed with `PM_STRICT_PROVERS=1 bash scripts/run_full_audit.sh` (requiring `skipped=0`) and `.github/workflows/formal-proofs-tla-lean-coq-verus.yml`:
   - `15` Coq `.v` files (`specs/coq/`), `31` Lean 4 `.lean` files (`specs/lean4/PlanetaryMesh/`, excluding `lakefile.lean`), `15` ProVerif `.pv` files (`specs/proverif/`), `15` TLA+ `.tla` models with `.cfg` configs (`specs/tla/`), `12` Quint `.qnt` specs (`specs/quint/`), `21` Verus `verus_*.rs` files (`crates/*/proofs/`), `23` Kani `kani_*.rs` files (`crates/*/proofs/`), and `1` EasyCrypt `.ec` specification (`specs/easycrypt/DualLpnPcgAndDpfInd.ec`).
   - Minimal developer sandboxes typically provide `python3`, `cargo`, `rustc`, `cc`, `node`, and `npx` without `naga`, `zig`, `coqc`, `lake`, `proverif`, `tlc`, `quint`, `verus`, `cargo-kani`, `easycrypt`, `tsc`, or `brotli`; prover discharge stays unexecuted in such sandboxes until run in a provisioned CI runner with `PM_STRICT_PROVERS=1`.
2. `Structural Audit`: deterministic static checks and executable test suites verified directly via Python, Rust, and C tooling:
   - `scripts/verify_workspace_dag.py`: idempotent Kahn topological sort over `32` acyclic Rust crates (`0` external dependencies), TableGen `.td` double-newline EOF normalization, and exact count locks (`provers=132`, `easycrypt=1`, `wgsl=46`, `fmea=46`, `wasm_exports=67`, `docs=19`).
   - `scripts/verify_source_hygiene.py`: zero comments across source and proof files, zero forbidden code tokens, strict TypeScript bans, Rust `assert!(false)` and `kani::assume(` bans, EasyCrypt ASCII/comment/admit/axiom checks, pure ASCII engineering docs, and zero pipeline-numbered filenames.
   - `scripts/verify_docs_style.py`: verifies all `19` canonical docs with zero non-canonical markdown files, zero forbidden substrings, zero emoji, zero ASCII boxes, zero email PII, zero promotional terms, zero snake-case headings, and pure ASCII in `docs/engineering/`.
   - `scripts/verify_llvm_ct_secret_taint.py`: scans `4` Fiat-Crypto LLVM IR `.ll` files (`10` functions) and `23` constant-time `.zig` files with `violations_count = 0` (public-CRT modules `dyadic_phi_rotate61.zig:29` and `garner_mrc_signed.zig:65` are outside the CT key-handling scan list and use `@mod`).
   - `scripts/verify_aeneas_refinement_manifest.py`: verifies `7` core crates and `28` unique source/spec files (`manifest_sha256` = `4cb699fb57b960e5c0c84179d35727e64e8f27763c0af38adcb75ef3ef6c1148`, `0` missing files, `0` traversal violations).
   - `scripts/verify_differential_oracle.py`: verifies zero-bit parity across RNS-4/5/8, 5-trit/LUT-4, Q8.24 Sinkhorn and Tree SpecDec (`454` = `4.54x`), `Fp61Ext2` WHIR coset folding, and ML-KEM-768 Barrett/Montgomery/CT-compress (reports `zig=python_ref_only` when `zig` is absent).
   - Rust suite: `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `cargo test --release -p sim-chaos-fmea` (`46/46` scenarios).
3. `Analytic Bound`: closed-form mathematical bounds, field soundness margins (Freivalds `-101.9972` bits, LogUp `-100.4262` bits, Prange ISD `>= 192` bits, HyperNova `44/P61^2`, WHIR `2^100`/`2^104`, GF(256) `P_fail = 7.068e-7`), Ring Attention overlap inequalities, and Brotli-11 runtime ceilings:
   - Core WASM: `<= 352,256` bytes (`344` KiB).
   - TS Core Shim: `<= 18,432` bytes (`18` KiB).
   - Core Combined: `<= 370,688` bytes (`362` KiB).
   - Lazy WebGPU Telemetry Cockpit: `<= 49,152` bytes (`48` KiB; `0` bytes loaded in headless/worker mode).
4. `Hardware-Pending`: external physical CPU, browser GPU, and production network validation kits:
   - Bare-metal Dudect 1M timing harness: `bench/dudect_baremetal_1m.c` (`N = 1,000,000`, `|t| < 4.5`).
   - Physical four-browser GPU matrix: `sim-chaos-fmea/browser-matrix/` and `tests/playwright_webgpu_matrix.ts` (`CANONICAL_WEBGPU_MATRIX`).
   - Live multi-ASN VPS deployment: `deploy/2vps-multi-asn/Caddyfile` and `deploy/2vps-multi-asn/edge-rendezvous.service`.

## Locked Continuous Integration Workflows

Three workflow files under `.github/workflows/` remain locked with reproducible runner and toolchain pins:

1. `chaos-fmea-browser-matrix.yml`:
   - `rust-fmea-12-scenarios` (`runs-on: ubuntu-latest`, nightly Rust `nightly-2026-10-01`): executes `cargo test -p sim-chaos-fmea --release` (all `46` FMEA scenarios) and `cargo bench -p bench`. (Note: job and step display labels are preserved unchanged from baseline.)
   - `playwright-4browser-matrix` (`runs-on: ubuntu-24.04`, Node `22`, `pnpm@10.18.0`): typechecks `@planetarymesh/browser-shim`, `packages/ui-cockpit`, `tests/playwright_webgpu_matrix.ts`, and `sim-chaos-fmea/browser-matrix/*.spec.ts`; serves via `scripts/serve_coop_coep_dev.sh` on `127.0.0.1:4173`; verifies `Cross-Origin-Opener-Policy: same-origin`, `Cross-Origin-Embedder-Policy: require-corp`, and `Cross-Origin-Resource-Policy: same-origin`; and runs all four Playwright projects (`chromium-dawn`, `firefox-wgpu`, `mobile-tbdr`, `webkit-metal`).
2. `formal-proofs-tla-lean-coq-verus.yml` (`runs-on: ubuntu-latest`): runs `coq-fiat-extraction` (`scripts/extract_fiat_crypto_coq.sh`), `lean4-translation-validation` (`scripts/run_lean4_translation_validation.sh`), `tla-quint-proverif` (`scripts/run_tla_quint_proverif_ci.sh`), and `kani-and-verus-rust` (checks for forbidden tokens, then executes `cargo kani` and `verus` when installed).
3. `polyglot-thinlto-size-gate.yml` (`runs-on: ubuntu-latest`): pins Rust `nightly-2026-10-01` (`wasm32-unknown-unknown`), Zig `0.15.2` (SHA-256 `02aa270f183da276e5b5920b1dac44a63f1a49e55050ebde3aecc9eb82f93239`), Node `22`, `pnpm@10.18.0`, and `brotli`. Runs `cargo clippy`, `cargo test`, `scripts/check_constant_time_dudect_llvm.sh`, `zig test crypto-zig/src/kem/ml_kem_768_fips203.zig`, strict TypeScript typechecks, `scripts/build_thinlto_wasm_bundle.sh`, `scripts/verify_brotli_budget_362kib.sh` (`<= 352,256` B WASM, `<= 18,432` B shim, `<= 370,688` B total), and the UI Cockpit Brotli-11 gate (`<= 49,152` B across compiled JS, CSS, and WGSL).

## Deterministic Audit Execution Procedure

To reproduce PlanetaryMesh v1.0.0 end-to-end on a Linux CI runner provisioned with all compilers, solvers, and browsers:

1. Run strict audit mode so missing binaries fail rather than skip: `PM_STRICT_PROVERS=1 bash scripts/run_full_audit.sh`.
2. Confirm idempotent workspace wiring: `python3 scripts/verify_workspace_dag.py` runs twice; the second run must exit `0` and emit `WORKSPACE_DAG_OK crates=32 changes=0 td_normalized=0 provers=132 easycrypt=1 wgsl=46 fmea=46 wasm_exports=67 docs=19 leaf=pm-abi top=sim-chaos-fmea`.
3. Execute static hygiene, docs, CT taint, Aeneas manifest, and oracle checks:
   - `python3 scripts/verify_source_hygiene.py`
   - `python3 scripts/verify_docs_style.py`
   - `python3 scripts/verify_llvm_ct_secret_taint.py`
   - `python3 scripts/verify_aeneas_refinement_manifest.py`
   - `python3 scripts/verify_differential_oracle.py`
4. Execute Rust, WGSL, Zig, prover, TypeScript, and C verification gates:
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace`
   - `cargo test --release -p sim-chaos-fmea` (`46/46` scenarios)
   - `naga` across `46` WGSL shaders
   - `zig build test` in `crypto-zig/` plus `zig test crypto-zig/src/kem/ml_kem_768_fips203.zig`
   - `coqc -Q specs/coq PlanetaryMeshCrypto` across `15` `.v` files (`ExtractionToLlvmIr.v` last)
   - `lake build` and `lake env lean` across `31` `.lean` files (excluding `lakefile.lean`)
   - `proverif` across `15` `.pv` files (`RESULT` present, zero `is false.`)
   - `tlc -cleanup -deadlock` across `15` `.tla` files
   - `quint typecheck` and `quint run` across `12` `.qnt` files
   - `verus --crate-type=lib` across `21` `verus_*.rs` files
   - `cargo kani -p` across crates owning `23` `kani_*.rs` files
   - `easycrypt` across `1` `.ec` file
   - `tsc --noEmit` on `packages/browser-shim`, `packages/ui-cockpit`, and `tests/playwright_webgpu_matrix.ts`
   - `cc -O2 -std=c11 -Wall -Wextra -Werror bench/dudect_baremetal_1m.c -lm`
5. Cleanup stray prover outputs using `python3 scripts/cleanup_stray_proof_artifacts.py` before packaging release artifacts.
