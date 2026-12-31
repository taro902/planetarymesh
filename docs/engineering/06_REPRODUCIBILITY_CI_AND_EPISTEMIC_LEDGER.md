# Reproducibility, CI Gates, and Epistemic Verification Ledger

Author: Anonymous Author (Independent Systems Contributor).

This document records the exact verification categories for PlanetaryMesh v1.2.0 across local developer environments, CI runners, deterministic offline release attestation bundles, and external hardware or multi-ASN deployments. Zero claims are upgraded beyond executed evidence.

## Verification Categories

1. `Machine-Checked`: formal proofs and model checks (`140/140` core prover files, all passing strict CI under `PM_STRICT_PROVERS=1 bash scripts/run_full_audit.sh` and `.github/workflows/formal-proofs-tla-lean-coq-verus.yml`):
   - `16/16` Coq `.v` files (`specs/coq/`, `+DpfDcfAndDualLpnAlgebra.v`, `ExtractionToLlvmIr.v` last, `0` `Admitted.`).
   - `33/33` Lean 4 core-only `.lean` files (`specs/lean4/PlanetaryMesh/`, excluding `lakefile.lean`, `+ZkSumcheckAndLatticeNorm.lean`, `+QuantizationAndRooflineBounds.lean`, `0` `sorry`).
   - `16/16` ProVerif `.pv` files (`specs/proverif/`, `+pq_epoch_ratchet_pcs.pv`, `0` false queries).
   - `16/16` TLA+ TLC2 `.tla` models with `.cfg` configs (`specs/tla/`, `+RlnSlashingAndQueueLiveness.tla`).
   - `13/13` Quint `0.35.0` `.qnt` specs (`specs/quint/`, `--invariant=invAll`, `+rln_slashing_and_fec_bounds.qnt`).
   - `23/23` Verus+Z3 `verus_*.rs` files (`crates/*/proofs/`, `496` verified items, `0` errors, `+verus_zk_lattice_norm_bounds.rs`, `+verus_roofline_tile_selector.rs`).
   - `23/23` Kani+CBMC `kani_*.rs` files (`104/104` harnesses across `17/17` crates, `0` `kani::assume`).
   - `47/47` WGSL shaders validated with `naga 31.0.1` (including `compiler/uber-kernels/zk_sumcheck_fp61e2_fold.wgsl`).
   - `42/42` Zig `0.15.2` tests (`3x` Dudect `< 4.500`, `zig_live_pass`, `4/4` Fiat-Crypto `.ll`).
   - `559/559` Rust tests (debug plus `--release`, `0` clippy/wasm32 code warnings), `54/54` Chaos FMEA scenarios (`F01..F54`, `--release`), `5/5` dual-mode Playwright checks (`--retries=0`), and `10/10` GitHub Actions CI checks.
2. `Structural Audit`: deterministic static checks and unexecuted solver specs verified directly via Python, Rust, and C tooling:
   - `specs/easycrypt/DualLpnPcgAndDpfInd.ec` (SHA-256 `936e82731f8b4bc896cb34ecb2512bbf9a84890cbdd35c60cbce056e69932b98`, `141` formal artifacts total): structural audit only pending an opam EasyCrypt solver host.
   - `scripts/verify_workspace_dag.py`: idempotent Kahn topological sort over `32` acyclic Rust crates (`0` external dependencies), TableGen `.td` double-newline EOF normalization (`7` `.td` files including `AffineDependenceValidator.td`), and exact count locks (`provers=140`, `easycrypt=1`, `wgsl=47`, `fmea=54`, `wasm_exports=73`, `docs=19`).
   - `scripts/verify_source_hygiene.py`: zero comments across source and proof files, zero forbidden code tokens, strict TypeScript bans, Rust `assert!(false)` and `kani::assume(` bans, EasyCrypt ASCII/comment/admit/axiom checks, pure ASCII engineering docs, and zero pipeline-numbered filenames.
   - `scripts/verify_docs_style.py`: verifies all `19` canonical docs with zero non-canonical markdown files, zero forbidden substrings, zero emoji, zero ASCII boxes, zero email PII, zero promotional terms, zero snake-case headings, and pure ASCII in `docs/engineering/`.
   - `scripts/verify_llvm_ct_secret_taint.py`: scans all `27` `.zig` source files under `crypto-zig/src/` plus all `4` Fiat-Crypto LLVM IR `.ll` files (`10` functions) with `violations_count = 0` and `39` audited public-allowlist hits (`dyadic_phi_rotate61.zig:29` and `garner_mrc_signed.zig:65` invoke `@mod` strictly on public compile-time CRT moduli or shift indices).
   - `scripts/verify_aeneas_refinement_manifest.py`: verifies `7` core crates and `28` unique source/spec files (`v1.2.0` `manifest_sha256` = `1f6afab95f26055640680872adb0a9c1621c090a51f84aec27a6c84498a27dea`, historical `v1.0.0` digest `4cb699fb57b960e5c0c84179d35727e64e8f27763c0af38adcb75ef3ef6c1148`, `0` missing files, `0` traversal violations).
   - `scripts/verify_differential_oracle.py`: verifies zero-bit parity across `rns=4/5/8`, `ternary=243+81`, `q824=454x`, `whir=exact`, `mlkem768=exact`, `zksc=v20`, `lf16=b16`, `ge_fec=exact`, `pq_ratchet=domain_sep`, and `zig=zig_live_pass` (reporting `zig=python_ref_only` on hosts lacking Zig `0.15.2`).
   - C11 Dudect compile/UB check: `bench/dudect_baremetal_1m.c` passes Clang `-O2` and GCC UBSan (`0` UB traps).
3. `Analytic Bound`: closed-form mathematical bounds, field soundness margins (Freivalds `-101.9972` bits, LogUp `-100.4262` bits, ZK-Sumcheck `< 2^-116.069` at `v = 20`, Prange ISD `>= 192` bits, HyperNova `44/P61^2`, WHIR `2^100`/`2^104`, GF(256) `P_fail = 7.068e-7`), Ring Attention overlap inequalities, and live measured ThinLTO Brotli-11 runtime sizes vs ceilings:
   - Core WASM (`planetarymesh_runtime.wasm`, `73` fn exports, importing shared `env.memory`): `152,204` B raw / `47,575` B Brotli-11 (ceiling `<= 352,256` B, `13.51%`).
   - TS Core Shim (`@planetarymesh/browser-shim`, `0` UI imports): `78,784` B raw / `13,955` B Brotli-11 (ceiling `<= 18,432` B, `75.71%`).
   - Core Combined: `230,988` B raw / `61,530` B Brotli-11 (ceiling `<= 370,688` B, `16.60%`).
   - Lazy WebGPU Telemetry Cockpit (`@planetarymesh/ui-cockpit`): `171,954` B raw / `46,292` B Brotli-11 (target `<= 48,128` B, hard cap `<= 49,152` B, `94.18%`; `0` B loaded in headless/worker mode).
4. `Hardware-Pending`: external physical CPU, browser GPU, opam solver, and production network validation kits:
   - Bare-metal Dudect 1M timing harness on an isolated physical CPU core: `bench/dudect_baremetal_1m.c` (`N = 1,000,000`, `|t| < 4.5`).
   - Physical four-browser GPU silicon matrix: `sim-chaos-fmea/browser-matrix/` and `tests/playwright_webgpu_matrix.ts` (`CANONICAL_WEBGPU_MATRIX`).
   - Live opam EasyCrypt solver run: `specs/easycrypt/DualLpnPcgAndDpfInd.ec`.
   - Live multi-ASN VPS deployment: `deploy/2vps-multi-asn/Caddyfile` and `deploy/2vps-multi-asn/edge-rendezvous.service`.

## Deterministic Offline Attestation and Release Archive Format

PlanetaryMesh v1.2.0 ships a deterministic offline verification bundle generated by `scripts/generate_release_attestation.py` and verified without network access by `scripts/verify_release_attestation.py`:

1. Bundle artifacts:
   - `planetarymesh-v1.2.0-repro.zip`: built strictly from `git ls-files -s -z` tracked entries sorted in POSIX lexical order, with zero wrapper directory, fixed modification timestamp `1980-01-01 00:00:00`, Unix file attributes (`0o100755` or `0o100644`, `create_system = 3`), and `ZIP_DEFLATED` compression level `9`.
   - `planetarymesh-v1.2.0-attestation.json`: canonical sorted-key JSON (2-space indent, trailing LF) recording `schema_version`, `version`, `git_commit`, `git_tree`, `tracked_file_count`, `repro_zip_bytes`, `repro_zip_sha256`, `merkle_root_sha256`, `inventory`, `brotli11_sizes`, `wasm_artifact`, `frozen_ci_checks` (`5` locked toolchain/workflow SHA-256 digests), and `epistemic_status` containing four epistemic tier arrays (A through D) documenting verified gates, absent optional host tools, structurally pending solver/CI items, and hardware-pending runs.
   - `SHA256SUMS.txt`: sorted two-space-delimited SHA-256 manifest covering `planetarymesh-v1.2.0-repro.zip` and `planetarymesh-v1.2.0-attestation.json`.
2. `PM_LEAF_V1` Merkle root: each tracked entry hashes as `SHA-256("PM_LEAF_V1:" || utf8(rel_path) || 0x00 || file_bytes)`; internal binary tree levels hash concatenated 32-byte child digests, duplicating an odd trailing leaf.
3. Comparison against GitHub auto-generated archives: GitHub `Source code (zip)` and `Source code (tar.gz)` wrap repository files under a `<repo>-<tag>/` top-level directory and do not guarantee identical header timestamps, POSIX mode normalization, or deflate/gzip compressor output across platform updates. Consequently, `planetarymesh-v1.2.0-repro.zip` is the canonical byte-reproducible release archive bound to `SHA256SUMS.txt` and `merkle_root_sha256`.
4. Offline verification (2 lines):

```bash
sha256sum -c SHA256SUMS.txt
python3 scripts/verify_release_attestation.py --dir <bundle_dir> --version v1.2.0
```

## Locked Continuous Integration Workflows

Three workflow files under `.github/workflows/` remain locked with reproducible runner and toolchain pins (`10/10` CI checks passing; frozen SHA-256 digests enforced by `generate_release_attestation.py` and `verify_release_attestation.py`):

1. `chaos-fmea-browser-matrix.yml`:
   - `rust-fmea-12-scenarios` (`runs-on: ubuntu-latest`, nightly Rust `nightly-2026-10-01`): executes `cargo test -p sim-chaos-fmea --release` (all `54` FMEA scenarios) and `cargo bench -p bench`. (Job and step display labels are preserved unchanged from baseline.)
   - `playwright-4browser-matrix` (`runs-on: ubuntu-24.04`, Node `22`, `pnpm@10.18.0`): typechecks `@planetarymesh/browser-shim`, `packages/ui-cockpit`, `tests/playwright_webgpu_matrix.ts`, and `sim-chaos-fmea/browser-matrix/*.spec.ts`; serves via `scripts/serve_coop_coep_dev.sh` on `127.0.0.1:4173`; verifies `Cross-Origin-Opener-Policy: same-origin`, `Cross-Origin-Embedder-Policy: require-corp`, and `Cross-Origin-Resource-Policy: same-origin`; and executes all Playwright projects (`5/5`, `--retries=0`).
2. `formal-proofs-tla-lean-coq-verus.yml` (`runs-on: ubuntu-latest`): runs `coq-fiat-extraction` (`scripts/extract_fiat_crypto_coq.sh`), `lean4-translation-validation` (`scripts/run_lean4_translation_validation.sh`), `tla-quint-proverif` (`scripts/run_tla_quint_proverif_ci.sh`), and `kani-and-verus-rust` (`cargo kani` across `23` files / `104` harnesses and `verus` across `23` files / `496` verified items).
3. `polyglot-thinlto-size-gate.yml` (`runs-on: ubuntu-latest`): pins Rust `nightly-2026-10-01` (`wasm32-unknown-unknown`), Zig `0.15.2` (SHA-256 `02aa270f183da276e5b5920b1dac44a63f1a49e55050ebde3aecc9eb82f93239`), Node `22`, `pnpm@10.18.0`, and `brotli`. Runs `cargo clippy`, `cargo test` (`559/559`), `scripts/check_constant_time_dudect_llvm.sh` (`42/42` Zig tests, `3x` Dudect `< 4.500`), strict TypeScript typechecks, `scripts/build_thinlto_wasm_bundle.sh` (`73` exports), `scripts/verify_brotli_budget_362kib.sh` (`<= 352,256` B WASM, `<= 18,432` B shim, `<= 370,688` B total), and the UI Cockpit Brotli-11 gate (`<= 49,152` B across compiled JS, CSS, and WGSL).

## Deterministic Audit Execution Procedure

To reproduce PlanetaryMesh v1.2.0 end-to-end on a Linux CI runner provisioned with all compilers, solvers, and browsers:

1. Run strict audit mode so missing binaries fail rather than skip: `PM_STRICT_PROVERS=1 bash scripts/run_full_audit.sh`.
2. Confirm idempotent workspace wiring: `python3 scripts/verify_workspace_dag.py` runs twice; the second run must exit `0` and emit `WORKSPACE_DAG_OK crates=32 changes=0 td_normalized=0 provers=140 easycrypt=1 wgsl=47 fmea=54 wasm_exports=73 docs=19 leaf=pm-abi top=sim-chaos-fmea`.
3. Execute static hygiene, docs, CT taint, Aeneas manifest, and oracle checks:
   - `python3 scripts/verify_source_hygiene.py`
   - `python3 scripts/verify_docs_style.py`
   - `python3 scripts/verify_llvm_ct_secret_taint.py`
   - `python3 scripts/verify_aeneas_refinement_manifest.py`
   - `python3 scripts/verify_differential_oracle.py` (`zig=zig_live_pass` when Zig `0.15.2` is installed)
4. Execute Rust, WGSL, Zig, prover, TypeScript, and C verification gates:
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace` (`559/559`)
   - `cargo test --release -p sim-chaos-fmea` (`54/54` scenarios)
   - `naga` across `47` WGSL shaders
   - `zig build test` in `crypto-zig/` (`42/42` tests, `3x` Dudect `< 4.500`, `4/4` Fiat `.ll`)
   - `coqc -Q specs/coq PlanetaryMeshCrypto` across `16` `.v` files (`ExtractionToLlvmIr.v` last)
   - `lake build` and `lake env lean` across `33` `.lean` files (excluding `lakefile.lean`)
   - `proverif` across `16` `.pv` files (`RESULT` present, zero `is false.`)
   - `tlc -cleanup -deadlock` across `16` `.tla` files
   - `quint typecheck` and `quint run --invariant=invAll` across `13` `.qnt` files
   - `verus --crate-type=lib` across `23` `verus_*.rs` files (`496` verified items)
   - `cargo kani -p` across `17` crates owning `23` `kani_*.rs` files (`104` harnesses)
   - `easycrypt` across `1` `.ec` file (when opam EasyCrypt solver host is available)
   - `tsc --noEmit` on `packages/browser-shim`, `packages/ui-cockpit`, and `tests/playwright_webgpu_matrix.ts`
   - `cc -O2 -std=c11 -Wall -Wextra -Werror bench/dudect_baremetal_1m.c -lm`
5. Generate and verify the deterministic offline release attestation bundle, and clear stray prover outputs via `python3 scripts/cleanup_stray_proof_artifacts.py`.
