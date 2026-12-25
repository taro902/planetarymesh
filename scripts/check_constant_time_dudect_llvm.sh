#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FIAT_DIR="${ROOT_DIR}/crypto-zig/src/fiat_generated"

for ll_file in \
  "${FIAT_DIR}/fiat_mersenne61.ll" \
  "${FIAT_DIR}/fiat_mersenne61_ext2.ll" \
  "${FIAT_DIR}/fiat_gf256.ll" \
  "${FIAT_DIR}/fiat_curve25519.ll"; do
  if grep -E '^[[:space:]]*(br |switch |select )' "${ll_file}" >/dev/null 2>&1; then
    echo "CONSTANT-TIME VIOLATION: branch/select found in ${ll_file}" >&2
    exit 1
  fi
  if command -v llvm-as >/dev/null 2>&1; then
    llvm-as "${ll_file}" -o /dev/null
  fi
done

pushd "${ROOT_DIR}/crypto-zig" >/dev/null
zig build -Doptimize=ReleaseFast
zig build test --summary all
popd >/dev/null

TMP_SO="${TMPDIR:-/tmp}/pm_dudect_ct.so"
gcc -shared -o "${TMP_SO}" -Wl,--whole-archive "${ROOT_DIR}/crypto-zig/zig-out/lib/libpm_crypto.a" -Wl,--no-whole-archive

PM_DUDECT_SO="${TMP_SO}" python3 - <<'PY'
import ctypes, math, os, statistics, time

lib = ctypes.CDLL(os.environ["PM_DUDECT_SO"])
lib.pm_m61_mul.argtypes = [ctypes.c_uint64, ctypes.c_uint64]
lib.pm_m61_mul.restype = ctypes.c_uint64

for _ in range(200):
    lib.pm_m61_mul(0x1FFFFFFFFFFFFFFE, 0x123456789ABCDEF1)

samples_a = []
samples_b = []
for i in range(400):
    x = 0x1FFFFFFFFFFFFFFE if (i & 1) == 0 else 0x0000000000000003
    y = 0x15A5A5A5A5A5A5A5
    t0 = time.perf_counter_ns()
    acc = x
    for _ in range(200):
        acc = lib.pm_m61_mul(acc, y)
    t1 = time.perf_counter_ns()
    if (i & 1) == 0:
        samples_a.append(float(t1 - t0))
    else:
        samples_b.append(float(t1 - t0))

samples_a.sort()
samples_b.sort()
trim = len(samples_a) // 10
sa = samples_a[trim:-trim]
sb = samples_b[trim:-trim]
ma, mb = statistics.mean(sa), statistics.mean(sb)
va = statistics.variance(sa) + 1e-9
vb = statistics.variance(sb) + 1e-9
t_stat = abs(ma - mb) / math.sqrt(va / len(sa) + vb / len(sb))
print(f"dudect_welch_t={t_stat:.3f} limit=4.500")
if t_stat >= 4.5:
    raise SystemExit(1)
PY
rm -f "${TMP_SO}"
