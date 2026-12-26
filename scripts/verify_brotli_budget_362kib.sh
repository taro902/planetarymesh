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

brotli_q11_bytes() {
  local target_file="$1"
  if command -v brotli >/dev/null 2>&1; then
    brotli -q 11 -c "${target_file}" | wc -c | tr -d ' '
  elif command -v node >/dev/null 2>&1; then
    node -e 'const fs=require("fs"),z=require("zlib");const b=z.brotliCompressSync(fs.readFileSync(process.argv[1]),{params:{[z.constants.BROTLI_PARAM_QUALITY]:11}});process.stdout.write(String(b.length));' "${target_file}"
  else
    echo "MISSING REQUIRED TOOL: brotli" >&2
    exit 1
  fi
}

WASM_BR_BYTES="$(brotli_q11_bytes "${WASM_PATH}")"
SHIM_CAT="$(mktemp)"
trap 'rm -f "${SHIM_CAT}"' EXIT
find "${SHIM_DIR}" -type f -name '*.js' | sort | xargs cat > "${SHIM_CAT}"
SHIM_BR_BYTES="$(brotli_q11_bytes "${SHIM_CAT}")"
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

if [[ -f "${WASM_PATH}" ]] && command -v node >/dev/null 2>&1; then
  node -e '
    const fs = require("fs");
    const raw = fs.readFileSync(process.argv[1]);
    const mod = new WebAssembly.Module(raw);
    const memImp = WebAssembly.Module.imports(mod).find((i) => i.kind === "memory");
    let mem = null;
    let inst = null;
    if (memImp) {
      const attempts = [[64, true], [128, true], [64, false], [128, false]];
      let lastErr = null;
      for (const [initial, shared] of attempts) {
        try {
          const cand = new WebAssembly.Memory({ initial, maximum: 32768, shared });
          inst = new WebAssembly.Instance(mod, { [memImp.module]: { [memImp.name]: cand } });
          mem = cand;
          break;
        } catch (e) {
          lastErr = e;
        }
      }
      if (!inst || !mem) {
        throw lastErr || new Error("failed to instantiate wasm with imported memory");
      }
    } else {
      inst = new WebAssembly.Instance(mod, {});
      if (inst.exports.memory instanceof WebAssembly.Memory) {
        mem = inst.exports.memory;
      }
    }
    const ex = inst.exports;
    const exportFnCount = Object.keys(ex).filter((k) => typeof ex[k] === "function").length;
    if (exportFnCount !== 73) {
      throw new Error("expected 73 exported functions, got " + exportFnCount);
    }
    if (!mem) {
      throw new Error("wasm memory unavailable");
    }
    const prev = mem.grow(1);
    if (prev < 0) {
      throw new Error("grow failed");
    }
    const ptr = prev * 65536;
    const zkBits = Number(ex.pm_wasm_zk_sumcheck_self_verify(20, 42n, ptr, 16));
    if (zkBits < 116 || new DataView(mem.buffer, ptr, 16).getUint32(0, true) !== zkBits) {
      throw new Error("zk_sumcheck failed: " + zkBits);
    }
    const lfNorm = Number(ex.pm_wasm_latticefold16_batch_verify(7n, ptr, 16));
    const lfView = new DataView(mem.buffer, ptr, 16);
    const lfLevels = lfView.getUint32(0, true);
    const lfRejected = lfView.getUint32(8, true);
    if (lfNorm < 0 || lfNorm > 8 || lfLevels !== 5 || lfRejected !== 1) {
      throw new Error("latticefold16 failed: " + lfNorm + "/" + lfLevels + "/" + lfRejected);
    }
    const pqClean = Number(ex.pm_wasm_pq_ratchet_step_verify(1n, 0, ptr, 32));
    const pqTamper = Number(ex.pm_wasm_pq_ratchet_step_verify(1n, 1, ptr + 64, 32));
    const hexAt = (off, len) => Array.from(new Uint8Array(mem.buffer, off, len), (b) => b.toString(16).padStart(2, "0")).join("");
    const hClean = hexAt(ptr, 32);
    const hTamper = hexAt(ptr + 64, 32);
    if (pqClean !== 1 || pqTamper !== 2 || hClean === hTamper) {
      throw new Error("pq_ratchet failed: " + pqClean + "/" + pqTamper);
    }
    const rlnLen = Number(ex.pm_wasm_rln_slash_extract_verify(42n, ptr, 128));
    const rlnMagic = String.fromCharCode(...new Uint8Array(mem.buffer, ptr, 4));
    if (rlnLen !== 128 || rlnMagic !== "PMSL") {
      throw new Error("rln_slash failed: " + rlnLen + ":" + rlnMagic);
    }
    const fecClean = Number(ex.pm_wasm_fec_ge_adapt_step(0, 5000));
    const fecBurst = Number(ex.pm_wasm_fec_ge_adapt_step(300, 700));
    if (fecClean !== 4 || fecBurst < 36 || fecBurst > 64) {
      throw new Error("fec_ge failed: " + fecClean + "/" + fecBurst);
    }
    const roof = BigInt(ex.pm_wasm_roofline_select_tile(16384, 256));
    const bm = Number((roof >> 48n) & 0xffffn);
    const bn = Number((roof >> 32n) & 0xffffn);
    const bk = Number((roof >> 24n) & 0xffn);
    const batches = Number((roof >> 16n) & 0xffn);
    const perUs = Number(roof & 0xffffn);
    if (roof === 0n || bm === 0 || bn === 0 || bk === 0 || batches === 0 || perUs > 300) {
      throw new Error("roofline failed: " + roof.toString(16));
    }
    console.log("wasm_live_smoke_ok exports=" + exportFnCount + " zksc=" + zkBits + " lf16_norm=" + lfNorm + " pqr=" + pqClean + "/" + pqTamper + " rln=" + rlnLen + ":" + rlnMagic + " fec=" + fecClean + "/" + fecBurst + " roof_us=" + perUs);
  ' "${WASM_PATH}"
fi

echo "Brotli-11 362 KiB budget gate PASSED."