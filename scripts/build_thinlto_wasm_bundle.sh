#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_DIR="${ROOT_DIR}/dist/wasm"
mkdir -p "${DIST_DIR}"

WASM_FEATURES="+simd128,+atomics,+bulk-memory,+mutable-globals,+nontrapping-fptoint,+sign-ext,+tail-call"
RELAXED_FLAG=""
if [[ "${PM_RELAXED_SIMD:-0}" == "1" ]]; then
  WASM_FEATURES="${WASM_FEATURES},+relaxed-simd"
  RELAXED_FLAG="-Drelaxed-simd=true"
fi

pushd "${ROOT_DIR}/crypto-zig" >/dev/null
zig build \
  -Dtarget=wasm32-freestanding \
  -Doptimize=ReleaseSmall \
  ${RELAXED_FLAG}
popd >/dev/null

export PM_CRYPTO_LIB_DIR="${ROOT_DIR}/crypto-zig/zig-out/lib"
export RUSTFLAGS="-C target-feature=${WASM_FEATURES} -C link-arg=--shared-memory -C link-arg=--import-memory -C link-arg=--max-memory=2147483648 -C link-arg=--export-table -C link-arg=--no-entry -C lto=thin -C opt-level=z -C panic=abort -C codegen-units=1"

cargo +nightly-2026-10-01 build \
  --manifest-path "${ROOT_DIR}/Cargo.toml" \
  -p pm-wasm-entry \
  --target wasm32-unknown-unknown \
  --profile wasm-release \
  -Z build-std=core,alloc,panic_abort

RAW_WASM="${ROOT_DIR}/target/wasm32-unknown-unknown/wasm-release/pm_wasm_entry.wasm"
OUT_WASM="${DIST_DIR}/planetarymesh_runtime.wasm"

if command -v wasm-opt >/dev/null 2>&1; then
  WASM_OPT_RELAXED=()
  if [[ "${PM_RELAXED_SIMD:-0}" == "1" ]]; then
    WASM_OPT_RELAXED=(--enable-relaxed-simd)
  fi
  wasm-opt -Oz \
    --enable-simd \
    --enable-threads \
    --enable-bulk-memory \
    --enable-mutable-globals \
    --enable-nontrapping-float-to-int \
    --enable-sign-ext \
    --enable-tail-call \
    "${WASM_OPT_RELAXED[@]}" \
    --strip-debug \
    --strip-producers \
    "${RAW_WASM}" -o "${OUT_WASM}"
else
  cp "${RAW_WASM}" "${OUT_WASM}"
fi

pnpm --dir "${ROOT_DIR}" --filter @planetarymesh/browser-shim build
cp -r "${ROOT_DIR}/packages/browser-shim/dist" "${DIST_DIR}/browser-shim"

ls -lh "${OUT_WASM}"