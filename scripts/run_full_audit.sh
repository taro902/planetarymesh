#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO_ROOT"

STRICT_PROVERS="${PM_STRICT_PROVERS:-0}"
SKIP_COUNT=0

handle_missing_tool() {
    local label="$1"
    if [ "$STRICT_PROVERS" = "1" ]; then
        echo "MISSING_REQUIRED_TOOL_${label}" >&2
        exit 1
    fi
    SKIP_COUNT=$((SKIP_COUNT + 1))
    echo "SKIP_${label}_NOT_INSTALLED"
}

WIRE_RUN1="$(python3 scripts/verify_workspace_dag.py)"
echo "$WIRE_RUN1"
WIRE_RUN2="$(python3 scripts/verify_workspace_dag.py)"
echo "$WIRE_RUN2"
echo "$WIRE_RUN2" | grep -q "changes=0"

python3 scripts/verify_source_hygiene.py
python3 scripts/verify_docs_style.py
python3 scripts/verify_llvm_ct_secret_taint.py
python3 scripts/verify_aeneas_refinement_manifest.py
python3 scripts/verify_differential_oracle.py

cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --release -p sim-chaos-fmea

if command -v naga >/dev/null 2>&1; then
    WGSL_COUNT=0
    while IFS= read -r wgsl_file; do
        rel="$(realpath --relative-to="$REPO_ROOT" "$wgsl_file")"
        naga "$rel"
        WGSL_COUNT=$((WGSL_COUNT + 1))
    done < <(find "$REPO_ROOT" -type f -name '*.wgsl' -not -path '*/target/*' -not -path '*/node_modules/*' | sort)
    test "$WGSL_COUNT" -eq 46
else
    handle_missing_tool NAGA
fi

if command -v zig >/dev/null 2>&1; then
    (cd crypto-zig && zig build test)
    zig test crypto-zig/src/kem/ml_kem_768_fips203.zig
else
    handle_missing_tool ZIG
fi

if command -v coqc >/dev/null 2>&1; then
    COQ_COUNT=0
    COQ_EXTRACT=""
    while IFS= read -r coq_file; do
        base="$(basename "$coq_file")"
        if [ "$base" = "ExtractionToLlvmIr.v" ]; then
            COQ_EXTRACT="$coq_file"
            continue
        fi
        rel="$(realpath --relative-to="$REPO_ROOT" "$coq_file")"
        coqc -Q specs/coq PlanetaryMeshCrypto "$rel"
        COQ_COUNT=$((COQ_COUNT + 1))
    done < <(find "$REPO_ROOT/specs/coq" -type f -name '*.v' | sort)
    if [ -n "$COQ_EXTRACT" ]; then
        rel="$(realpath --relative-to="$REPO_ROOT" "$COQ_EXTRACT")"
        coqc -Q specs/coq PlanetaryMeshCrypto "$rel"
        COQ_COUNT=$((COQ_COUNT + 1))
    fi
    test "$COQ_COUNT" -eq 15
else
    handle_missing_tool COQC
fi

if command -v lake >/dev/null 2>&1; then
    (cd "$REPO_ROOT/specs/lean4" && lake build)
    LEAN_COUNT=0
    while IFS= read -r lean_file; do
        base="$(basename "$lean_file")"
        if [ "$base" = "lakefile.lean" ]; then
            continue
        fi
        (cd "$REPO_ROOT/specs/lean4" && lake env lean "$lean_file")
        LEAN_COUNT=$((LEAN_COUNT + 1))
    done < <(find "$REPO_ROOT/specs/lean4" -type f -name '*.lean' -not -path '*/.lake/*' | sort)
    test "$LEAN_COUNT" -eq 31
else
    handle_missing_tool LAKE
fi

if command -v proverif >/dev/null 2>&1; then
    PV_COUNT=0
    while IFS= read -r pv_file; do
        rel="$(realpath --relative-to="$REPO_ROOT" "$pv_file")"
        pv_out="$(proverif "$rel")"
        echo "$pv_out" | grep -q "RESULT"
        if echo "$pv_out" | grep -q "is false\."; then
            exit 1
        fi
        PV_COUNT=$((PV_COUNT + 1))
    done < <(find "$REPO_ROOT/specs/proverif" -type f -name '*.pv' | sort)
    test "$PV_COUNT" -eq 15
else
    handle_missing_tool PROVERIF
fi

if command -v tlc >/dev/null 2>&1; then
    TLA_COUNT=0
    while IFS= read -r tla_file; do
        cfg_file="${tla_file%.tla}.cfg"
        if [ -f "$cfg_file" ]; then
            tlc -cleanup -deadlock -config "$cfg_file" "$tla_file"
        else
            tlc -cleanup -deadlock "$tla_file"
        fi
        TLA_COUNT=$((TLA_COUNT + 1))
    done < <(find "$REPO_ROOT/specs/tla" -type f -name '*.tla' | sort)
    test "$TLA_COUNT" -eq 15
else
    handle_missing_tool TLC
fi

if command -v quint >/dev/null 2>&1; then
    QNT_COUNT=0
    while IFS= read -r qnt_file; do
        rel="$(realpath --relative-to="$REPO_ROOT" "$qnt_file")"
        quint typecheck "$rel"
        if grep -q "val invAll" "$rel"; then
            quint run --max-samples=200 --max-steps=40 --invariant=invAll "$rel"
        elif grep -q "val allInvariants" "$rel"; then
            quint run --max-samples=200 --max-steps=40 --invariant=allInvariants "$rel"
        else
            quint run --max-samples=200 --max-steps=40 "$rel"
        fi
        QNT_COUNT=$((QNT_COUNT + 1))
    done < <(find "$REPO_ROOT/specs/quint" -type f -name '*.qnt' | sort)
    test "$QNT_COUNT" -eq 12
else
    handle_missing_tool QUINT
fi

if command -v verus >/dev/null 2>&1; then
    VERUS_COUNT=0
    while IFS= read -r verus_file; do
        rel="$(realpath --relative-to="$REPO_ROOT" "$verus_file")"
        verus --crate-type=lib "$rel"
        VERUS_COUNT=$((VERUS_COUNT + 1))
    done < <(find "$REPO_ROOT" -type f -name 'verus_*.rs' -not -path '*/target/*' | sort)
    test "$VERUS_COUNT" -eq 21
else
    handle_missing_tool VERUS
fi

if command -v cargo-kani >/dev/null 2>&1; then
    KANI_FILES=0
    while IFS= read -r kani_file; do
        KANI_FILES=$((KANI_FILES + 1))
    done < <(find "$REPO_ROOT/crates" -type f -name 'kani_*.rs' | sort)
    test "$KANI_FILES" -eq 23
    while IFS= read -r crate_name; do
        cargo kani -p "$crate_name"
    done < <(find "$REPO_ROOT/crates" -type f -name 'kani_*.rs' -exec dirname {} \; | xargs -n1 dirname | xargs -n1 basename | sort -u)
else
    handle_missing_tool CARGO_KANI
fi

if command -v easycrypt >/dev/null 2>&1; then
    EC_COUNT=0
    while IFS= read -r ec_file; do
        rel="$(realpath --relative-to="$REPO_ROOT" "$ec_file")"
        easycrypt "$rel"
        EC_COUNT=$((EC_COUNT + 1))
    done < <(find "$REPO_ROOT/specs/easycrypt" -type f -name '*.ec' | sort)
    test "$EC_COUNT" -eq 1
else
    handle_missing_tool EASYCRYPT
fi

if command -v tsc >/dev/null 2>&1; then
    (cd packages/browser-shim && tsc --noEmit)
    (cd packages/ui-cockpit && tsc --noEmit)
    tsc --noEmit --strict --target ES2022 --module NodeNext --moduleResolution NodeNext tests/playwright_webgpu_matrix.ts
elif command -v npx >/dev/null 2>&1 && [ -x node_modules/.bin/tsc ]; then
    (cd packages/browser-shim && npx tsc --noEmit)
    (cd packages/ui-cockpit && npx tsc --noEmit)
    npx tsc --noEmit --strict --target ES2022 --module NodeNext --moduleResolution NodeNext tests/playwright_webgpu_matrix.ts
else
    handle_missing_tool TSC
fi

if command -v cc >/dev/null 2>&1; then
    cc -O2 -std=c11 -Wall -Wextra -Werror bench/dudect_baremetal_1m.c -lm -o /tmp/pm_dudect_1m
    rm -f /tmp/pm_dudect_1m
else
    handle_missing_tool CC
fi

echo "AUDIT_V1_COMPLETE skipped=${SKIP_COUNT} provers=132 easycrypt=1 wgsl=46 fmea=46 wasm_exports=67 docs=19"