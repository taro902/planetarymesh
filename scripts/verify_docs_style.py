import pathlib
import re
import sys

CANONICAL_DOCS = [
    "docs/about/purpose-and-authorship.md",
    "docs/guides/id/user-guide.md",
    "docs/guides/en/user-guide.md",
    "docs/guides/zh/user-guide.md",
    "docs/guides/ja/user-guide.md",
    "docs/guides/es/user-guide.md",
    "docs/guides/de/user-guide.md",
    "docs/engineering/architecture-overview.md",
    "docs/engineering/binary-abi-and-wire.md",
    "docs/engineering/numerics-and-compiler.md",
    "docs/engineering/cryptography-and-mpc.md",
    "docs/engineering/consensus-transport-and-storage.md",
    "docs/engineering/formal-verification-and-fmea.md",
    "docs/engineering/01_SYSTEM_ARCHITECTURE_AND_FROZEN_ABI.md",
    "docs/engineering/02_POST_QUANTUM_CRYPTO_AND_MPC_PROTOCOL.md",
    "docs/engineering/03_WEBGPU_MLIR_MEGAKERNEL_AND_PROVER.md",
    "docs/engineering/04_FORMAL_VERIFICATION_MATRIX_132_PROVERS.md",
    "docs/engineering/05_CHAOS_FMEA_46_AND_SECURITY_THREAT_MODEL.md",
    "docs/engineering/06_REPRODUCIBILITY_CI_AND_EPISTEMIC_LEDGER.md",
]

FORBIDDEN_SUBSTRINGS = ["===", "---", "___", "//"]
BOX_CHARS = set("┌┐└┘├┤┬┴┼│─╔╗╚╝║═╠╣╦╩╬")
ASCII_BOX_RE = re.compile(r"\+[-=]{2,}\+")
HASH_CHAR = chr(35)
SNAKE_HEADING_RE = re.compile(r"^" + HASH_CHAR + r"{1,6}\s+.*\b[a-z0-9]+_[a-z0-9_]+\b")
EMAIL_RE = re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}")
PROMO_TERM_RE = re.compile(
    r"\b(delve|revolutionary|game-changer|unleash|supercharge|cutting-edge|next-gen|skyrocket|seamlessly|tapestry|hyper|omega|nexus)\b",
    re.IGNORECASE,
)
PIPELINE_SLOP_RE = re.compile(
    "("
    + "St"
    + "age "
    + r"\d"
    + "|"
    + "Wa"
    + "ve V"
    + r"\d"
    + "|"
    + "V"
    + r"0\.\.V12"
    + "|"
    + "V"
    + "1[3-6]"
    + "|"
    + "Ne"
    + "on VM"
    + "|"
    + "Anti"
    + "gravity"
    + "|"
    + "PRO"
    + "MPT "
    + r"\d"
    + "|"
    + "STA"
    + "TUS_[A-Z]_VERIFIED"
    + "|"
    + "STA"
    + r"TUS_[BD]\b"
    + ")"
)


def has_emoji(text: str) -> bool:
    for ch in text:
        cp = ord(ch)
        if (0x1F300 <= cp <= 0x1FAFF) or (0x2600 <= cp <= 0x27BF):
            return True
    return False


def verify_file(root: pathlib.Path, rel_path: str) -> list[str]:
    errors: list[str] = []
    full = root / rel_path
    if not full.is_file():
        return [f"MISSING: {rel_path}"]
    text = full.read_text(encoding="utf-8")
    if len(text.strip()) < 400:
        errors.append(f"TOO_SHORT: {rel_path}")
    if rel_path.startswith("docs/engineering/") and not text.isascii():
        errors.append(f"NON_ASCII_ENGINEERING_DOC: {rel_path}")
    for tok in FORBIDDEN_SUBSTRINGS:
        if tok in text:
            errors.append(f"FORBIDDEN_TOKEN({tok}): {rel_path}")
    if any(c in BOX_CHARS for c in text) or ASCII_BOX_RE.search(text):
        errors.append(f"ASCII_BOX: {rel_path}")
    if has_emoji(text):
        errors.append(f"EMOJI: {rel_path}")
    if EMAIL_RE.search(text):
        errors.append(f"EMAIL_PII: {rel_path}")
    m_promo = PROMO_TERM_RE.search(text)
    if m_promo:
        errors.append(f"NON_TECHNICAL_TERM({m_promo.group(0)}): {rel_path}")
    m_slop = PIPELINE_SLOP_RE.search(text)
    if m_slop:
        errors.append(f"PIPELINE_SLOP({m_slop.group(0)}): {rel_path}")
    for line_no, line in enumerate(text.splitlines(), start=1):
        if SNAKE_HEADING_RE.match(line):
            errors.append(f"SNAKE_HEADING({line_no}): {rel_path}")
    if rel_path == "docs/about/purpose-and-authorship.md":
        if "Anonymous Author" not in text:
            errors.append(f"MISSING_ANONYMITY_DECLARATION: {rel_path}")
    return errors


def main() -> int:
    root = pathlib.Path(__file__).resolve().parent.parent
    docs_dir = root / "docs"
    errors: list[str] = []
    canonical_set = set(CANONICAL_DOCS)

    if docs_dir.is_dir():
        for path in sorted(docs_dir.rglob("*.md")):
            rel = path.relative_to(root).as_posix()
            if rel not in canonical_set:
                errors.append(f"NON_CANONICAL_DOC: {rel}")
                m_slop = PIPELINE_SLOP_RE.search(path.read_text(encoding="utf-8"))
                if m_slop:
                    errors.append(f"PIPELINE_SLOP({m_slop.group(0)}): {rel}")

    for rel in CANONICAL_DOCS:
        errors.extend(verify_file(root, rel))

    if errors:
        for err in errors:
            sys.stderr.write(err + "\n")
        return 1
    sys.stdout.write(f"OK: {len(CANONICAL_DOCS)} canonical docs verified with 0 violations\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())