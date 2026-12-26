import argparse
import hashlib
import json
import sys
import zipfile
from pathlib import Path

FIXED_ZIP_DATE = (1980, 1, 1, 0, 0, 0)
FROZEN_CI_SHA256 = {
    "rust-toolchain.toml": "949e61c40ca6afad135644bbba4e0b66fa8abaf460369d4b14ff146c4f26492c",
    "sim-chaos-fmea/browser-matrix/playwright.config.ts": "ba4de0058553db229f972b891a055bd6c91b8e9dd63672d94ef5482b6d02a9a9",
    ".github/workflows/polyglot-thinlto-size-gate.yml": "26ed1cf08eac34465552a20c37dbf51cb32df4ef6cd639395f5f4f2217648e89",
    ".github/workflows/chaos-fmea-browser-matrix.yml": "1564034b85a6a401a10e675d9ded6b3a1c69f56bbfe9ddab83f7e491a9c9bfa4",
    ".github/workflows/formal-proofs-tla-lean-coq-verus.yml": "69f85b7a3cf35e48787da930259f51c58066d4c440d3ac6543e0b9b1bb4395f2",
}


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def merkle_root_sha256(entries: list[tuple[str, bytes]]) -> str:
    if not entries:
        return sha256_bytes(b"PM_EMPTY_V1")
    level = [
        hashlib.sha256(b"PM_LEAF_V1:" + rel.encode("utf-8") + b"\x00" + data).digest()
        for rel, data in sorted(entries, key=lambda item: item[0])
    ]
    while len(level) > 1:
        nxt: list[bytes] = []
        for idx in range(0, len(level), 2):
            left = level[idx]
            right = level[idx + 1] if idx + 1 < len(level) else left
            nxt.append(hashlib.sha256(left + right).digest())
        level = nxt
    return level[0].hex()


def parse_sums(sums_path: Path) -> dict[str, str]:
    parsed: dict[str, str] = {}
    for raw in sums_path.read_text(encoding="utf-8").splitlines():
        if not raw:
            continue
        if "  " not in raw:
            raise ValueError(f"Malformed SHA256SUMS line: {raw}")
        digest, name = raw.split("  ", 1)
        if len(digest) != 64 or "/" in name or "\\" in name or ".." in name:
            raise ValueError(f"Invalid SHA256SUMS entry: {raw}")
        parsed[name] = digest
    return parsed


def verify_bundle(bundle_dir: Path, version: str) -> list[str]:
    errs: list[str] = []
    zip_name = f"planetarymesh-{version}-repro.zip"
    att_name = f"planetarymesh-{version}-attestation.json"
    sums_path = bundle_dir / "SHA256SUMS.txt"
    zip_path = bundle_dir / zip_name
    att_path = bundle_dir / att_name

    for req in (sums_path, zip_path, att_path):
        if not req.is_file():
            errs.append(f"MISSING_FILE:{req.name}")
    if errs:
        return errs

    try:
        sums = parse_sums(sums_path)
    except ValueError as exc:
        return [str(exc)]

    for expected_name in (zip_name, att_name):
        if expected_name not in sums:
            errs.append(f"MISSING_CHECKSUM_ENTRY:{expected_name}")
            continue
        actual_sha = sha256_bytes((bundle_dir / expected_name).read_bytes())
        if actual_sha != sums[expected_name]:
            errs.append(f"SHA256_MISMATCH:{expected_name}")

    att_bytes = att_path.read_bytes()
    try:
        att_text = att_bytes.decode("utf-8")
        att = json.loads(att_text)
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        errs.append(f"INVALID_ATTESTATION_JSON:{exc}")
        return errs

    canonical = json.dumps(att, sort_keys=True, indent=2) + "\n"
    if att_text != canonical:
        errs.append("NON_CANONICAL_JSON_FORMATTING")

    if att.get("version") != version:
        errs.append("VERSION_MISMATCH")
    if att.get("repro_zip_name") != zip_name:
        errs.append("REPRO_ZIP_NAME_MISMATCH")

    zip_bytes = zip_path.read_bytes()
    if sha256_bytes(zip_bytes) != att.get("repro_zip_sha256"):
        errs.append("ATTESTATION_ZIP_SHA_MISMATCH")
    if len(zip_bytes) != att.get("repro_zip_bytes"):
        errs.append("ATTESTATION_ZIP_BYTES_MISMATCH")

    epistemic = att.get("epistemic_status")
    if not isinstance(epistemic, dict):
        errs.append("MISSING_EPISTEMIC_STATUS")
    else:
        for key in ("STATUS_A", "STATUS_B", "STATUS_C", "STATUS_D"):
            if key not in epistemic or not isinstance(epistemic[key], list):
                errs.append(f"MISSING_EPISTEMIC_KEY:{key}")

    leaf_items: list[tuple[str, bytes]] = []
    seen_names: set[str] = set()
    names_in_order: list[str] = []
    frozen_found: dict[str, str] = {}
    with zipfile.ZipFile(zip_path, mode="r") as zf:
        for info in zf.infolist():
            rel = info.filename
            if rel.startswith("/") or "\\" in rel or ".." in Path(rel).parts:
                errs.append(f"UNSAFE_ZIP_PATH:{rel}")
                continue
            if rel in seen_names:
                errs.append(f"DUPLICATE_ZIP_PATH:{rel}")
                continue
            seen_names.add(rel)
            names_in_order.append(rel)
            if info.date_time != FIXED_ZIP_DATE:
                errs.append(f"NON_DETERMINISTIC_MTIME:{rel}")
            data = zf.read(info)
            leaf_items.append((rel, data))
            if rel in FROZEN_CI_SHA256:
                frozen_found[rel] = sha256_bytes(data)

    if names_in_order != sorted(names_in_order):
        errs.append("ZIP_ENTRIES_NOT_SORTED")

    if len(leaf_items) != att.get("tracked_file_count"):
        errs.append("TRACKED_FILE_COUNT_MISMATCH")

    recomputed_merkle = merkle_root_sha256(leaf_items)
    if recomputed_merkle != att.get("merkle_root_sha256"):
        errs.append("MERKLE_ROOT_MISMATCH")

    frozen_checks = att.get("frozen_ci_checks")
    for rel, expected_sha in sorted(FROZEN_CI_SHA256.items()):
        got = frozen_found.get(rel)
        if got != expected_sha:
            errs.append(f"ZIP_FROZEN_CI_MISMATCH:{rel}")
        if not isinstance(frozen_checks, dict) or rel not in frozen_checks:
            errs.append(f"ATTESTATION_MISSING_FROZEN_CI:{rel}")
        elif frozen_checks[rel].get("actual_sha256") != expected_sha or not frozen_checks[rel].get("ok"):
            errs.append(f"ATTESTATION_FROZEN_CI_INVALID:{rel}")

    return errs


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--dir", required=True)
    parser.add_argument("--version", default="v1.2.0")
    args = parser.parse_args()

    errors = verify_bundle(Path(args.dir).resolve(), args.version)
    if errors:
        for err in errors:
            sys.stderr.write(err + "\n")
        return 1
    sys.stdout.write(f"ATTESTATION_OFFLINE_VERIFY_PASS version={args.version}\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
