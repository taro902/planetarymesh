# Security Policy

Maintainer: `Anonymous Author (Independent Systems Contributor)`.

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `1.0.x` | Yes |
| `< 1.0.0` | No |

## Threat Model Assumptions

PlanetaryMesh assumes zero institutional trust across participating consumer browsers and relay infrastructure:

- Dishonest-majority MPC collusion: up to `t = n - 1` of `n in [3, 16]` browsers may collude, alter shares, or replay proofs. Active Commit-then-Open SPDZ MACs over `Fp61Ext2` detect single-bit forgeries with probability `>= 1 - 2 / P61^2` and zeroize `Delta`.
- Sybil, Eclipse, and free-rider adversaries: mitigated by 256-bit ML-DSA-bound Kademlia IDs, Argon2id 64 MiB PoW gating, ZK-RLN epoch double-signaling secret recovery with DHT quarantine, a `25%` sleeper-cohort cap, and integer-only Tit-for-Tat debt caps (`TitForTatError::DebtCapExceeded`).
- Network surveillance and downgrade attacks: mitigated by hybrid ML-KEM-768 + X25519 key exchange, 3-hop Sphinx onion routing, fixed `1,088`-byte Loopix Poisson mixnet frames with cover traffic, and GF(256) `0x11D` Cauchy multipath FEC (`K = 64`, `N = 128`).
- Numerical poisoning and proof forgery: mitigated by deterministic RNS/Q8.24 execution, bilinear Freivalds (`-101.9972` bits), LogUp (`-100.4262` bits), 4-ary HyperNova + WHIR PCD (`<= 26,000` bytes), 16-ary LatticeFold+ Ajtai centered infinity-norm enforcement (`<= 1,664`), and two-level bisection dispute resolution.
- Browser isolation and software side channels: enforced by `COOP: same-origin`, `COEP: require-corp`, `CORP: same-origin`, HSTS, strict CSP (`script-src 'self' 'wasm-unsafe-eval'`), non-extractable WebCrypto handles, `128`-byte SAB cache-line alignment, FNV-1a torn-write guards across `CL17..CL24`, and systemd sandboxing in `deploy/2vps-multi-asn/edge-rendezvous.service`.

## Verified Invariants and Automated Checks

- Zero external Rust dependencies across all `32` workspace crates (`scripts/verify_workspace_dag.py`).
- `#![no_std]` across all `29` crates under `crates/`, `#![forbid(unsafe_code)]` on `15` core protocol crates, and scoped `unsafe` restricted to the C-ABI boundary in `crates/pm-wasm-entry/` and `control_page_from_ptr` in `crates/pm-abi/src/sab_memory_map.rs`.
- Constant-time SSA taint audit (`scripts/verify_llvm_ct_secret_taint.py`): `4` Fiat-Crypto `.ll` files (`10` LLVM functions) and `23` CT `.zig` files pass with `0` violations for secret-tainted branches, switches, GEP indices, and variable-time div/rem operations. Public-CRT helper modules `crypto-zig/src/fields/dyadic_phi_rotate61.zig` and `crypto-zig/src/fields/garner_mrc_signed.zig` are outside the CT key-handling scan list and use `@mod` on public moduli.
- Refinement SHA-256 manifest (`scripts/verify_aeneas_refinement_manifest.py`): tracks `7` core crates and `28` unique Rust source and formal specification files with deterministic digesting and path-traversal rejection.
- Differential 0-bit oracle (`scripts/verify_differential_oracle.py`): verifies RNS-4/5/8 CRT, 5-trit/LUT-4, Q8.24 Sinkhorn and Tree SpecDec (`454` = `4.54x`), `Fp61Ext2` WHIR coset folding, and ML-KEM-768 Barrett/Montgomery/CT-compress parity.
- Formal verification matrix: `132` core prover files (`15` Coq, `31` Lean 4 core-only excl. `lakefile.lean`, `15` ProVerif, `15` TLA+, `12` Quint, `21` Verus+Z3, `23` Kani+CBMC) plus `1` EasyCrypt game-hopping specification (`specs/easycrypt/DualLpnPcgAndDpfInd.ec`).
- Chaos FMEA suite: `46` adversarial fault-injection scenarios under `sim-chaos-fmea/scenarios/` covering forgery, collusion, downgrade, replay, OOB PIR, torn SAB writes, shmem overflow, debt-cap exhaustion, and cascade forensic replay.

## Non-Goals and Residual Risks

- Physical microarchitectural side channels (cache contention, speculative execution, power/EM leakage) beyond LLVM IR and Zig source SSA auditing remain outside software-only verification until bare-metal Dudect `N = 1,000,000` runs (`bench/dudect_baremetal_1m.c`, `|t| < 4.5`) are executed on target CPUs.
- Browser vendor WebGPU/WGSL compiler bugs and driver-level memory corruption across Chromium, Firefox, Safari, and mobile TBDR GPUs are outside the runtime's control; the physical 4-browser matrix under `sim-chaos-fmea/browser-matrix/` is hardware-pending.
- Live BGP hijacking, ISP-level throttling, and multi-ASN eclipse dynamics on real internet infrastructure are not guaranteed solved by simulation alone.
- Compromised endpoints with attacker-controlled OS kernels, root privileges, or browser debugging instrumentation are out of scope for confidentiality of local secrets held in that device's active execution context.
- This project carries no warranty or third-party cryptographic audit certification.

## Anonymous Vulnerability Reporting

This repository operates without personal maintainer identities, email addresses, or external bug-bounty domains. Do not post exploitable proofs-of-concept, unpatched forgery vectors, or personal metadata in public issues or pull requests.

To report a vulnerability privately:

1. Open a private security advisory using the repository host's built-in private advisory mechanism, if enabled.
2. If private advisories are unavailable on your mirror, withhold exploit details publicly and post a minimal notice requesting a private coordination channel without including personal names, email addresses, or external tracking links.

Include only technical information necessary to reproduce and verify the issue:

- Affected version, crate/package path, and exact file or line reference.
- Security invariant violated (for example: soundness, confidentiality, constant-time discipline, SAB isolation, wire bounds, memory safety, or DoS/liveness).
- Minimal deterministic reproducer (prefer a standalone unit test, FMEA scenario, or failing proof/audit command) and expected versus actual behavior.
- Optional minimal patch or mitigation description adhering to the repository's zero-comment, pure-ASCII, and anonymous-authorship conventions.

Allow reasonable time for triage, regression-test addition under `sim-chaos-fmea` or `specs/`, and fix verification before public disclosure. Avoid including personal identifiers in advisories, commit metadata, or patch headers.
