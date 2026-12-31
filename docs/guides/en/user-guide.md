# PlanetaryMesh User Guide

## Purpose and Overview

PlanetaryMesh is a zero-install distributed compute runtime that executes directly inside consumer web browsers. It unites untrusted consumer devices over WebGPU, WebAssembly, WebRTC, WebTransport, and the Origin Private File System (OPFS) to perform verifiable numerical and neural workloads without relying on centralized cloud infrastructure or trusting remote peers.

All runtime components contain zero trackers, zero cookies, and are published by Anonymous Author (Independent Systems Contributor).

## Browser Requirements

- A current Chromium-based browser (Chrome, Edge, Brave), Firefox, or Safari with WebGPU, WebAssembly SIMD and Atomics, SharedArrayBuffer (under COOP/COEP/CORP cross-origin isolation), and OPFS enabled.
- Standard consumer residential or mobile connectivity (fiber, cable, Wi-Fi, or 5G) with no manual router port forwarding required.

## Zero-Install Quickstart

1. Open the PlanetaryMesh web application over HTTPS in a cross-origin isolated browser context.
2. During the initial 20.0 milliseconds, the runtime completes an automatic 5-epoch micro-calibration pass measuring timer granularity, memory throughput, and WebGPU dispatch readiness.
3. Once connected to the peer overlay, your browser receives verified micro-tasks matched to its calibrated profile and your configured hardware limits.
4. Headless worker mode incurs zero UI overhead (0 bytes loaded). Open the scientific WebGPU cockpit only when live instrumentation is desired.

## Navigating the Scientific WebGPU Cockpit

The cockpit is lazy-loaded under a 48 KiB Brotli-11 ceiling (46,292 bytes measured), caps GPU time at 300 microseconds per frame (1.80 percent at 60 Hz), and drops to 0 microseconds whenever the browser tab is hidden. Three topbar indicators confirm `COOP/COEP`, `SAB 5.1 MiB`, and `WASM 73 fn`.

- Keys 1 through 5: switch across the five studio lenses (Poincare, Earth, LatticeFold+, SAB Bus, and Chaos).
- Key A: cycle between `OPT`, `ASCII`, and `SPLIT` viewport modes.
- Key T: cycle between `Studio Dark`, `Studio Light`, and `Gruvbox` themes.
- Key V: open the `WASM` inspector tab and run the live `Verify Suite` backed by `73` WASM C-ABI exports (ZK-Sumcheck, LatticeFold16, PQ-Ratchet clean/tamper toggle, 128-byte RLN Slashing Receipt, Gilbert-Elliott FEC, and Roofline `<= 300 us` tile selection).
- Key F: inject a WASM-contained fault and inspect the persistent `FNV64=` digest and `Export JSON` control in the Flight Recorder.
- Key K: toggle the stage command drawer.
- Key P: smoothly morph between the Spherical Orbital Globe and the flat 2D Equal-Earth projection.
- Key R: reset camera orbit and zoom to default coordinates.
- Spacebar: immediately pause or resume all local compute work.
- Language selector in the top bar: live switching across Indonesian, English, Simplified Chinese, Japanese, Spanish, and German.

## Local Device Safety Controls

Use the Local Device Safety Caps panel in the right sidebar to enforce strict local hardware boundaries:

- GPU VRAM Cap (128 MiB to 4,096 MiB, default 512 MiB): hard ceiling enforced by the TLSF GPU arena allocator.
- Thermal and Duty Cycle Cap (20 percent to 85 percent, default 60 percent): throttles compute dispatch duty cycle to prevent laptop fan noise or mobile thermal throttling.
- Bandwidth Cap (1 Mbps to 100 Mbps, default 15 Mbps): bounds peer-to-peer WebRTC and WebTransport traffic.
- OPFS Disk Quota (64 MiB to 2,048 MiB, default 256 MiB): caps local LRC(8,4,2) shard persistence.
- Pause Compute switch: halts local GPU compute immediately to 0 percent utilization without closing the tab.

## Privacy and Cryptographic Integrity

- Confidential inference protects user prompts and model weights using 3-Party Replicated Secret Sharing (RSS), active SPDZ MAC authentication, and the constant-time Dual-PRF ML-KEM-768 epoch ratchet (1,120-byte payload with implicit rejection and post-compromise secrecy) so no single compromised browser learns raw prompt or weight data.
- Every returned compute slice is verified algebraically; double-signaling within an epoch produces a verifiable 128-byte RLN Slashing Receipt (`PMSL`) for automatic DAG quarantine.
- Release `v1.2.0` is backed by 140/140 Machine-Checked formal proof artifacts across seven provers (plus 1 structurally audited EasyCrypt specification), 54/54 Chaos FMEA scenarios, and a deterministic offline attestation bundle.
- Strict anonymous operation enforces zero accounts, zero analytics beacons, and zero personal telemetry.

## Troubleshooting

- WebGPU unavailable: verify hardware acceleration is enabled and update your browser. The cockpit automatically falls back to live SharedArrayBuffer numeric readouts.
- SharedArrayBuffer blocked: confirm the serving origin sends Cross-Origin-Opener-Policy same-origin and Cross-Origin-Embedder-Policy require-corp headers.
- Reputation ramp delay: new peers start at reputation 0.05 and cross the 0.70 trust threshold after exactly 77 honest epochs (6.42 hours).
- Automatic OPFS eviction in Safari: if the browser evicts cached storage pages, local LRC(8,4,2) repair automatically reconstructs lost shards from neighboring peers.