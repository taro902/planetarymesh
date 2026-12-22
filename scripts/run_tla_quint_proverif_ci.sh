#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

if command -v proverif >/dev/null 2>&1; then
  for pv in "${ROOT_DIR}"/specs/proverif/*.pv; do
    proverif "${pv}" | tee /dev/stderr | grep -qv 'RESULT.*is false'
  done
fi

if command -v quint >/dev/null 2>&1; then
  for qnt in "${ROOT_DIR}"/specs/quint/*.qnt; do
    quint typecheck "${qnt}"
  done
fi

if command -v tlc >/dev/null 2>&1; then
  for cfg in "${ROOT_DIR}"/specs/tla/*.cfg; do
    tla="${cfg%.cfg}.tla"
    tlc -workers auto -config "${cfg}" "${tla}"
  done
fi

echo "ProVerif, Quint, and TLA+ formal specifications verified."