set shell := ["bash", "-euo", "pipefail", "-c"]

export PM_BROTLI_BUDGET_BYTES := "370688"
export PM_WASM_BUDGET_BYTES := "352256"
export PM_SHIM_BUDGET_BYTES := "18432"

default:
    @just --list

bootstrap:
    pnpm install --frozen-lockfile || pnpm install
    cargo fetch --locked || cargo fetch

check-all:
    cargo check --workspace --exclude pm-wasm-entry
    pnpm run typecheck
    zig build host

test-rust:
    zig build host
    cargo test --workspace --exclude pm-wasm-entry

test-zig:
    zig build test

extract-coq:
    bash scripts/extract_fiat_crypto_coq.sh

verify-lean4:
    cd specs/lean4 && lake build
    bash scripts/run_lean4_translation_validation.sh

verify-protocols:
    bash scripts/run_tla_quint_proverif_ci.sh

verify-kani:
    cargo kani --workspace --exclude pm-wasm-entry

verify-verus:
    verus crates/pm-abi/proofs/verus_sab_race_freedom.rs
    verus crates/pm-tlsf-vram/proofs/verus_tlsf_no_overlap.rs
    verus crates/pm-overlay-p2p/proofs/verus_nat_fsm_no_deadlock.rs
    verus crates/pm-verify-adversarial/proofs/verus_bisection_termination.rs
    verus crates/pm-telemetry-lockfree/proofs/verus_spsc_shadow_ring.rs
    verus crates/pm-telemetry-lockfree/proofs/verus_waitfree_cas_swap.rs

build-mlir:
    cmake -S compiler/pm-gir-mlir -B compiler/pm-gir-mlir/build -G Ninja -DCMAKE_BUILD_TYPE=Release
    cmake --build compiler/pm-gir-mlir/build

validate-wgsl:
    for f in compiler/uber-kernels/*/*.wgsl; do naga "$f"; done

build-crypto-wasm:
    zig build wasm32
    zig build wasm64

build-wasm-thinlto: build-crypto-wasm
    bash scripts/build_thinlto_wasm_bundle.sh

build-browser-shim:
    pnpm run build:shim

verify-budget: build-wasm-thinlto build-browser-shim
    bash scripts/verify_brotli_budget_362kib.sh

check-constant-time:
    bash scripts/check_constant_time_dudect_llvm.sh

test-fmea-chaos:
    zig build host
    cargo test -p sim-chaos-fmea --release

test-browser-matrix: verify-budget
    pnpm run test:browser

bench-all:
    cargo bench -p bench
    pnpm run bench:webgpu

dev-serve:
    bash scripts/serve_coop_coep_dev.sh

ci-all: check-all test-zig test-rust validate-wgsl verify-protocols verify-lean4 verify-budget check-constant-time test-fmea-chaos