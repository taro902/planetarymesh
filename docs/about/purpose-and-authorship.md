# Purpose and Anonymous Authorship

## Project Mission

PlanetaryMesh is an open, zero-install, Byzantine-fault-tolerant heterogeneous compute runtime designed to aggregate untrusted consumer web browsers across the public internet into a verifiable distributed execution fabric. By combining WebGPU compute pipelines, WebAssembly SIMD and atomics, WebRTC unreliable DataChannels, WebTransport over HTTP/3, and the Origin Private File System (OPFS), the runtime enables large-scale numerical and neural workloads without requiring native binary installation, kernel privileges, or centralized cloud ownership.

The engineering objective is strictly technical: eliminate trust assumptions on participating consumer devices while preserving deterministic numerical output, strict confidentiality of user prompts and model weights, and hard local resource safety limits on every participating browser.

## Core Design Principles

- Mathematical and cryptographic verifiability over institutional trust: every matrix multiplication, nonlinear layer, consensus round, epoch transition, and storage retention claim is backed by verifiable algebraic proofs, 140 Machine-Checked formal proof artifacts across seven independent provers (plus 1 structurally audited EasyCrypt specification), deterministic fixed-point arithmetic, and the v1.2.0 offline deterministic attestation bundle (`planetarymesh-v1.2.0-repro.zip`, `planetarymesh-v1.2.0-attestation.json`, and `SHA256SUMS.txt`).
- Strict device safety and user sovereignty: every browser enforces local caps on GPU VRAM allocation, thermal duty cycle, network bandwidth, and OPFS disk quota, with an immediate pause switch that drops compute and UI GPU work to zero.
- Zero telemetry and zero behavioral tracking: the runtime and its lazy-loaded scientific cockpit contain zero analytics scripts, zero tracking cookies, zero third-party CDNs, and zero persistent user identifiers.
- Minimal wire and binary footprint: the entire core runtime fits within a hard Brotli-11 ceiling of 370,688 bytes (362 KiB), and the optional scientific visualization cockpit is lazy-loaded within a separate 49,152-byte (48 KiB) ceiling with zero overhead in headless or worker mode.

## Anonymous Authorship Policy

Authorship of PlanetaryMesh is attributed exclusively to Anonymous Author (Independent Systems Contributor). No personal names, legal identities, corporate affiliations, institutional endorsements, email addresses, or biographical claims are attached to source files, formal proofs, documentation, or v1.2.0 release and offline attestation artifacts.

This policy exists for two structural reasons:

- Technical artifacts must be evaluated exclusively on deterministic reproducibility, formal proof verification, compiler diagnostics, constant-time timing tests, and chaos fault injection results rather than author reputation.
- Decentralized peer-to-peer infrastructure should have no single personal or corporate point of authority, coercion, or identity dependency.

## Privacy-Preserving Contribution Rules

All contributors proposing code, shaders, proofs, or documentation must adhere to the following rules:

- Do not embed personal names, real email addresses, physical locations, or employer identifiers in commit metadata, source headers, configuration files, or documentation prose.
- Use generic attribution labels such as Anonymous Author or Independent Systems Contributor whenever authorship metadata is required by tooling.
- Verify that every contribution passes all static lints, zero-comment source policies, formal verification gates, and the automated documentation linter before publication.