#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
DOCS_DIR="${ROOT_DIR}/docs"

if [ ! -d "${DOCS_DIR}" ]; then
  exit 0
fi

is_canonical() {
  case "$1" in
    "about/purpose-and-authorship.md") return 0 ;;
    "guides/id/user-guide.md") return 0 ;;
    "guides/en/user-guide.md") return 0 ;;
    "guides/zh/user-guide.md") return 0 ;;
    "guides/ja/user-guide.md") return 0 ;;
    "guides/es/user-guide.md") return 0 ;;
    "guides/de/user-guide.md") return 0 ;;
    "engineering/architecture-overview.md") return 0 ;;
    "engineering/binary-abi-and-wire.md") return 0 ;;
    "engineering/numerics-and-compiler.md") return 0 ;;
    "engineering/cryptography-and-mpc.md") return 0 ;;
    "engineering/consensus-transport-and-storage.md") return 0 ;;
    "engineering/formal-verification-and-fmea.md") return 0 ;;
    "engineering/01_SYSTEM_ARCHITECTURE_AND_FROZEN_ABI.md") return 0 ;;
    "engineering/02_POST_QUANTUM_CRYPTO_AND_MPC_PROTOCOL.md") return 0 ;;
    "engineering/03_WEBGPU_MLIR_MEGAKERNEL_AND_PROVER.md") return 0 ;;
    "engineering/04_FORMAL_VERIFICATION_MATRIX_132_PROVERS.md") return 0 ;;
    "engineering/05_CHAOS_FMEA_46_AND_SECURITY_THREAT_MODEL.md") return 0 ;;
    "engineering/06_REPRODUCIBILITY_CI_AND_EPISTEMIC_LEDGER.md") return 0 ;;
    *) return 1 ;;
  esac
}

while IFS= read -r -d '' file_path; do
  rel_path="$(realpath --relative-to="${DOCS_DIR}" "${file_path}")"
  if ! is_canonical "${rel_path}"; then
    rm -f "${file_path}"
  fi
done < <(find "${DOCS_DIR}" -type f -print0)

find "${DOCS_DIR}" -type d -empty -delete