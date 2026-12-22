import argparse
import json
import sys
from pathlib import Path

STRAY_EXACT_PATHS = (
    "crates/pm-ternary-kv/proofs/versus_paged_kv_tlsf_isolation.rs",
)

MPC_RSS_PROOFS_DIR = "crates/pm-mpc-rss/proofs"

STRAY_MPC_RSS_SUFFIXES = (
    ".rlib",
    ".kani-metadata.json",
    ".pretty_name_map.json",
    ".type_map.json",
)

EXPECTED_STRAY_ARTIFACT_COUNT = 13


def discover_stray_artifacts(repo_root: Path) -> list[Path]:
    root = repo_root.resolve()
    targets: list[Path] = []

    for rel in STRAY_EXACT_PATHS:
        candidate = (root / rel).resolve()
        candidate.relative_to(root)
        if candidate.is_file():
            targets.append(candidate)

    proofs_dir = (root / MPC_RSS_PROOFS_DIR).resolve()
    proofs_dir.relative_to(root)
    if proofs_dir.is_dir():
        for entry in sorted(proofs_dir.iterdir()):
            if not entry.is_file():
                continue
            name = entry.name
            if any(name.endswith(suffix) for suffix in STRAY_MPC_RSS_SUFFIXES):
                resolved = entry.resolve()
                resolved.relative_to(root)
                targets.append(resolved)

    return sorted(set(targets))


def run_cleanup(repo_root: Path, dry_run: bool) -> dict[str, object]:
    root = repo_root.resolve()
    candidates = discover_stray_artifacts(root)
    removed: list[str] = []

    for path in candidates:
        rel = path.relative_to(root).as_posix()
        if not dry_run:
            path.unlink(missing_ok=True)
        removed.append(rel)

    remaining = discover_stray_artifacts(root) if not dry_run else candidates
    return {
        "repo_root": root.as_posix(),
        "dry_run": dry_run,
        "expected_stray_artifact_count": EXPECTED_STRAY_ARTIFACT_COUNT,
        "matched_count": len(candidates),
        "removed_count": 0 if dry_run else len(removed),
        "remaining_stray_count": len(remaining),
        "idempotent_clean": len(remaining) == 0 if not dry_run else len(candidates) == 0,
        "paths": removed,
        "hash_marker": chr(35),
    }


def main(argv: list[str]) -> int:
    default_root = Path(__file__).resolve().parent.parent
    parser = argparse.ArgumentParser(
        description="Idempotent cleanup of stray proof and Kani build artifacts."
    )
    parser.add_argument("--repo-root", type=Path, default=default_root)
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args(argv)

    report = run_cleanup(args.repo_root, args.dry_run)
    sys.stdout.write(json.dumps(report, indent=2, sort_keys=True) + "\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
