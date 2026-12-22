import hashlib
import json
import sys
from pathlib import Path

CRATE_REFINEMENT_MAP: tuple[dict[str, object], ...] = (
    {
        "crate": "pm-abi",
        "rust_sources": (
            "crates/pm-abi/src/sab_memory_map.rs",
            "crates/pm-abi/src/sab_ext_cl17_cl24.rs",
        ),
        "specs": (
            "crates/pm-abi/proofs/verus_sab_race_freedom.rs",
            "crates/pm-abi/proofs/verus_sab_cl13_cl16_extension.rs",
            "crates/pm-abi/proofs/verus_sab_cl17_cl24_invariants.rs",
            "specs/lean4/PlanetaryMesh/Verify/GlobalAbiAndBudgetInvariants.lean",
        ),
    },
    {
        "crate": "pm-numerics",
        "rust_sources": ("crates/pm-numerics/src/lib.rs",),
        "specs": (
            "specs/coq/FieldMersenne61.v",
            "specs/coq/ZeroSpecGapRefinement.v",
            "specs/coq/ExtractionToLlvmIr.v",
            "specs/lean4/PlanetaryMesh/Numerics/RnsCrtEightPrimes.lean",
            "specs/lean4/PlanetaryMesh/Verify/ZeroSpecGapRefinement.lean",
        ),
    },
    {
        "crate": "pm-zk-sumcheck",
        "rust_sources": ("crates/pm-zk-sumcheck/src/lib.rs",),
        "specs": (
            "specs/coq/FieldMersenne61Ext2.v",
            "specs/coq/Fp61Limb32GpuNtt.v",
            "specs/lean4/PlanetaryMesh/Verify/MultilinearSumcheckSoundness.lean",
            "crates/pm-verify-adversarial/proofs/verus_zero_spec_gap_refinement.rs",
        ),
    },
    {
        "crate": "pm-mpc-fss",
        "rust_sources": ("crates/pm-mpc-fss/src/dcf_comparison_tree.rs",),
        "specs": (
            "specs/coq/FssDcfSplineCorrectness.v",
            "crates/pm-mpc-fss/proofs/verus_dcf_interval_sum.rs",
            "specs/coq/DualLpnPcgTriples.v",
        ),
    },
    {
        "crate": "pm-lattice-pcd",
        "rust_sources": ("crates/pm-lattice-pcd/src/latticefold_16ary.rs",),
        "specs": (
            "specs/coq/AjtaiModuleHomomorphism.v",
            "specs/lean4/PlanetaryMesh/Verify/LatticeFold16ArySoundness.lean",
        ),
    },
    {
        "crate": "pm-lora-pir-rag",
        "rust_sources": (
            "crates/pm-lora-pir-rag/src/lora_mpc_adapter.rs",
            "crates/pm-lora-pir-rag/src/opfs_dpf_pir_rag.rs",
        ),
        "specs": ("crates/pm-lora-pir-rag/proofs/verus_lora_rank_and_pir_bounds.rs",),
    },
    {
        "crate": "pm-scheduler",
        "rust_sources": ("crates/pm-scheduler/src/tit_for_tat_accounting.rs",),
        "specs": (
            "specs/lean4/PlanetaryMesh/Verify/GlobalAbiAndBudgetInvariants.lean",
            "crates/pm-verify-adversarial/proofs/verus_zero_spec_gap_refinement.rs",
        ),
    },
)


def classify_prover(rel_path: str) -> str:
    p = Path(rel_path)
    if p.suffix == ".v":
        return "coq"
    if p.suffix == ".lean":
        return "lean4"
    if p.suffix == ".rs" and p.name.startswith("verus_"):
        return "verus"
    return "unknown"


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        while True:
            chunk = handle.read(65536)
            if not chunk:
                break
            digest.update(chunk)
    return digest.hexdigest()


def is_safe_relative_path(repo_root: Path, rel_path: str) -> tuple[bool, Path | None]:
    p = Path(rel_path)
    if p.is_absolute() or ".." in p.parts:
        return (False, None)
    candidate = (repo_root / p).resolve()
    try:
        candidate.relative_to(repo_root)
    except ValueError:
        return (False, None)
    return (True, candidate)


def build_manifest(repo_root: Path) -> tuple[dict[str, object], int]:
    resolved_root = repo_root.resolve()
    entries: list[dict[str, object]] = []
    missing_paths: set[str] = set()
    traversal_violations: set[str] = set()
    unique_files: set[str] = set()
    present_unique_files: set[str] = set()

    ordered_defs = sorted(CRATE_REFINEMENT_MAP, key=lambda item: str(item["crate"]))
    for item in ordered_defs:
        crate_name = str(item["crate"])
        raw_sources = item["rust_sources"]
        raw_specs = item["specs"]
        rust_list: list[dict[str, object]] = []
        spec_list: list[dict[str, object]] = []

        if isinstance(raw_sources, tuple):
            for rel in sorted(str(s) for s in raw_sources):
                unique_files.add(rel)
                safe, full_path = is_safe_relative_path(resolved_root, rel)
                if not safe or full_path is None:
                    traversal_violations.add(rel)
                    missing_paths.add(rel)
                    rust_list.append({"exists": False, "path": rel, "sha256": None})
                    continue
                if full_path.is_file():
                    present_unique_files.add(rel)
                    rust_list.append(
                        {"exists": True, "path": rel, "sha256": sha256_file(full_path)}
                    )
                else:
                    missing_paths.add(rel)
                    rust_list.append({"exists": False, "path": rel, "sha256": None})

        if isinstance(raw_specs, tuple):
            for rel in sorted(str(s) for s in raw_specs):
                unique_files.add(rel)
                prover = classify_prover(rel)
                safe, full_path = is_safe_relative_path(resolved_root, rel)
                if not safe or full_path is None:
                    traversal_violations.add(rel)
                    missing_paths.add(rel)
                    spec_list.append(
                        {"exists": False, "path": rel, "prover": prover, "sha256": None}
                    )
                    continue
                if full_path.is_file():
                    present_unique_files.add(rel)
                    spec_list.append(
                        {
                            "exists": True,
                            "path": rel,
                            "prover": prover,
                            "sha256": sha256_file(full_path),
                        }
                    )
                else:
                    missing_paths.add(rel)
                    spec_list.append(
                        {"exists": False, "path": rel, "prover": prover, "sha256": None}
                    )

        entries.append(
            {
                "crate": crate_name,
                "rust_sources": rust_list,
                "specs": spec_list,
            }
        )

    canonical_entries = json.dumps(entries, sort_keys=True, separators=(",", ":")).encode(
        "utf-8"
    )
    manifest_sha256 = hashlib.sha256(canonical_entries).hexdigest()
    missing_sorted = sorted(missing_paths)
    traversal_sorted = sorted(traversal_violations)
    ok = len(missing_sorted) == 0 and len(traversal_sorted) == 0

    report = {
        "entries": entries,
        "manifest_sha256": manifest_sha256,
        "missing_count": len(missing_sorted),
        "missing_paths": missing_sorted,
        "status": "PASS" if ok else "FAIL",
        "total_crates": len(entries),
        "total_unique_files": len(unique_files),
        "traversal_violations": traversal_sorted,
        "verified_unique_files": len(present_unique_files),
    }
    return (report, 0 if ok else 1)


def main() -> int:
    repo_root = Path(__file__).resolve().parent.parent
    report, exit_code = build_manifest(repo_root)
    print(json.dumps(report, sort_keys=True, indent=2))
    return exit_code


if __name__ == "__main__":
    sys.exit(main())
