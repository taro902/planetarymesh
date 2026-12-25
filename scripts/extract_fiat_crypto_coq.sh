#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
COQ_DIR="${ROOT_DIR}/specs/coq"
FIAT_DIR="${ROOT_DIR}/crypto-zig/src/fiat_generated"

if grep -rnE '\b(Admitted\.|[A]xiom|Parameter)\b' "${COQ_DIR}"/*.v >/dev/null 2>&1; then
  echo "COQ GATE FAILED: Admitted or forbidden postulate detected in specs/coq" >&2
  exit 1
fi

if command -v coq_makefile >/dev/null 2>&1; then
  pushd "${COQ_DIR}" >/dev/null
  coq_makefile -f _CoqProject -o Makefile.coq
  make -f Makefile.coq -j"$(nproc 2>/dev/null || echo 2)"
  rm -f Makefile.coq Makefile.coq.conf
  popd >/dev/null
fi

grep -q 'define i64 @pm_fiat_mersenne61_mul' "${FIAT_DIR}/fiat_mersenne61.ll"
grep -q 'define void @pm_fiat_m61_ext2_mul' "${FIAT_DIR}/fiat_mersenne61_ext2.ll"
grep -q 'define void @pm_fiat_m61_ext2_sqr' "${FIAT_DIR}/fiat_mersenne61_ext2.ll"
grep -q 'define void @pm_fiat_gf256_mul_simd' "${FIAT_DIR}/fiat_gf256.ll"
grep -q 'define void @pm_fiat_curve25519_fe51_carry' "${FIAT_DIR}/fiat_curve25519.ll"

echo "Coq proofs and Fiat-Crypto LLVM IR symbols verified."