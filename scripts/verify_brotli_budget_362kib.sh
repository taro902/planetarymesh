#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WASM_PATH="${1:-${ROOT_DIR}/dist/wasm/planetarymesh_runtime.wasm}"
SHIM_DIR="${2:-${ROOT_DIR}/dist/wasm/browser-shim}"

MAX_WASM_BYTES=352256
MAX_SHIM_BYTES=18432
MAX_TOTAL_BYTES=370688

if [[ ! -f "${WASM_PATH}" ]]; then
  echo "MISSING WASM ARTIFACT: ${WASM_PATH}" >&2
  exit 1
fi

if [[ ! -d "${SHIM_DIR}" ]]; then
  echo "MISSING SHIM DIRECTORY: ${SHIM_DIR}" >&2
  exit 1
fi

if ! command -v brotli >/dev/null 2>&1; then
  echo "MISSING REQUIRED TOOL: brotli" >&2
  exit 1
fi

WASM_BR_BYTES="$(brotli -q 11 -c "${WASM_PATH}" | wc -c | tr -d ' ')"
SHIM_CAT="$(mktemp)"
trap 'rm -f "${SHIM_CAT}"' EXIT
find "${SHIM_DIR}" -type f -name '*.js' | sort | xargs cat > "${SHIM_CAT}"
SHIM_BR_BYTES="$(brotli -q 11 -c "${SHIM_CAT}" | wc -c | tr -d ' ')"
TOTAL_BR_BYTES="$((WASM_BR_BYTES + SHIM_BR_BYTES))"

echo "brotli11_wasm_bytes=${WASM_BR_BYTES}/${MAX_WASM_BYTES}"
echo "brotli11_shim_bytes=${SHIM_BR_BYTES}/${MAX_SHIM_BYTES}"
echo "brotli11_total_bytes=${TOTAL_BR_BYTES}/${MAX_TOTAL_BYTES}"

if (( WASM_BR_BYTES > MAX_WASM_BYTES )); then
  echo "SIZE GATE FAILED: WASM exceeds 352,256 B (344 KiB)" >&2
  exit 1
fi
if (( SHIM_BR_BYTES > MAX_SHIM_BYTES )); then
  echo "SIZE GATE FAILED: TS Shim exceeds 18,432 B (18 KiB)" >&2
  exit 1
fi
if (( TOTAL_BR_BYTES > MAX_TOTAL_BYTES )); then
  echo "SIZE GATE FAILED: Total bundle exceeds 370,688 B (362 KiB)" >&2
  exit 1
fi

echo "Brotli-11 362 KiB budget gate PASSED."