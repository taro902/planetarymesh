import re
import sys
from pathlib import Path

HASH_CHAR = chr(35)

ALLOWED_C_DIRECTIVES = (
    HASH_CHAR + "include",
    HASH_CHAR + "ifndef",
    HASH_CHAR + "ifdef",
    HASH_CHAR + "define",
    HASH_CHAR + "endif",
    HASH_CHAR + "pragma",
    HASH_CHAR + "if",
    HASH_CHAR + "elif",
    HASH_CHAR + "else",
)

FORBIDDEN_CODE_TOKENS = (
    "to" + "do!()",
    "unimple" + "mented!()",
    "unw" + "rap()",
    "exp" + "ect()",
    "pan" + "ic!()",
    "unreach" + "able!()",
    "sor" + "ry",
    "Admit" + "ted.",
    "adm" + "it(",
    "assu" + "me(",
    "Ax" + "iom",
    "native_" + "decide",
    "inner" + "HTML",
    "outer" + "HTML",
)

FORBIDDEN_RS_TOKENS = (
    "ass" + "ert!(false)",
    "ka" + "ni::assu" + "me(",
)

TS_FORBIDDEN_PATTERNS = (
    ("any", re.compile(r"\bany\b")),
    ("const enum", re.compile(r"\bconst\s+enum\b")),
    ("ev" + "al(", re.compile(r"\bev" + r"al\(")),
    ("new Function", re.compile(r"\bnew\s+Function\b")),
)

DOC_FORBIDDEN_SUBSTRINGS = ("===", "---", "___", "/" + "/")
DOC_BOX_CHARS = set("┌┐└┘├┤┬┴┼│─╔╗╚╝║═╠╣╦╩╬")
DOC_ASCII_BOX_RE = re.compile(r"\+[-=]{2,}\+")
DOC_SNAKE_HEADING_RE = re.compile(
    r"^" + HASH_CHAR + r"{1,6}\s+.*\b[a-z0-9]+_[a-z0-9_]+\b"
)
DOC_EMAIL_RE = re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}")
DOC_PROMO_RE = re.compile(
    r"\b(delve|revolutionary|game-changer|unleash|supercharge|cutting-edge|next-gen|skyrocket|seamlessly|tapestry|hyper|omega|nexus)\b",
    re.IGNORECASE,
)
FORBIDDEN_FILENAME_RE = re.compile(
    "("
    + "st"
    + "age"
    + r"\d+"
    + "|"
    + "wa"
    + "ve"
    + r"[_-]?v\d+"
    + "|"
    + "v0"
    + "_"
    + "v12"
    + "|"
    + "v1"
    + "[3-6]"
    + "|"
    + r"_p\d+_v\d+"
    + "|"
    + r"\.li"
    + r"a\.cache"
    + "|"
    + r"\.ni"
    + r"a\.cache"
    + ")",
    re.IGNORECASE,
)

SKIP_DIRS = {
    ".git",
    "target",
    "node_modules",
    "dist",
    "build",
    "zig-out",
    ".zig-cache",
    ".lake",
    "__pycache__",
}


def should_skip(path: Path) -> bool:
    return any(part in SKIP_DIRS for part in path.parts) or path.suffix == ".zip"


def has_emoji(text: str) -> bool:
    for ch in text:
        cp = ord(ch)
        if (0x1F300 <= cp <= 0x1FAFF) or (0x2600 <= cp <= 0x27BF):
            return True
    return False


def check_zero_comments(path: Path, text: str) -> list[str]:
    errs: list[str] = []
    ext = path.suffix
    name = path.name
    slash_slash = "/" + "/"
    slash_star = "/" + "*"
    star_slash = "*" + "/"
    dash_dash = "-" + "-"
    coq_open = "(" + "*"
    coq_close = "*" + ")"
    tla_line = "\\" + "*"

    if ext == ".sh":
        lines = text.splitlines()
        if not lines or lines[0] != HASH_CHAR + "!/usr/bin/env bash":
            errs.append(f"{path}: missing canonical bash shebang on line 1")
        for idx, line in enumerate(lines[1:], start=2):
            if HASH_CHAR in line:
                errs.append(f"{path}:{idx}: forbidden hash character in shell script")
        return errs

    if ext in (".py", ".toml", ".yaml", ".yml") or name == "CMakeLists.txt":
        if HASH_CHAR in text:
            errs.append(f"{path}: forbidden hash comment")
        return errs

    if ext in (".rs", ".zig", ".wgsl", ".ts", ".css"):
        if slash_slash in text or slash_star in text or star_slash in text:
            errs.append(f"{path}: forbidden C-style comment")
        if ext == ".wgsl" and re.search(r"\bmeta\b", text):
            errs.append(f"{path}: reserved WGSL identifier meta")
        return errs

    if ext in (".c", ".h", ".cpp", ".td"):
        if slash_slash in text or slash_star in text or star_slash in text:
            errs.append(f"{path}: forbidden C/TableGen comment")
        for idx, raw in enumerate(text.splitlines(), start=1):
            s = raw.lstrip()
            if s.startswith(HASH_CHAR) and not s.startswith(ALLOWED_C_DIRECTIVES):
                errs.append(f"{path}:{idx}: non-preprocessor hash line")
        if ext == ".td" and not text.endswith("\n\n"):
            errs.append(f"{path}: TableGen .td must end with double newline")
        return errs

    if ext == ".lean":
        if dash_dash in text or ("/" + "-") in text or ("-" + "/") in text:
            errs.append(f"{path}: forbidden Lean 4 comment")
        return errs

    if ext in (".v", ".pv"):
        if coq_open in text or slash_slash in text:
            errs.append(f"{path}: forbidden Coq/ProVerif comment")
        return errs

    if ext == ".ec":
        if coq_open in text or coq_close in text or slash_slash in text:
            errs.append(f"{path}: forbidden EasyCrypt comment")
        if not text.isascii():
            errs.append(f"{path}: non-ASCII character in EasyCrypt spec")
        if re.search(r"\bad" + r"mit\b", text):
            errs.append(f"{path}: forbidden EasyCrypt ad" + "mit")
        if re.search(r"\b[Aa]x" + r"iom\b", text):
            errs.append(f"{path}: forbidden EasyCrypt ax" + "iom")
        return errs

    if ext == ".tla":
        if tla_line in text or coq_open in text:
            errs.append(f"{path}: forbidden TLA+ comment")
        return errs

    if ext == ".qnt":
        if slash_slash in text or slash_star in text:
            errs.append(f"{path}: forbidden Quint comment")
        return errs

    if ext == ".ll":
        for idx, raw in enumerate(text.splitlines(), start=1):
            if raw.lstrip().startswith(";"):
                errs.append(f"{path}:{idx}: forbidden LLVM IR comment")
        return errs

    return errs


def check_forbidden_tokens(path: Path, text: str) -> list[str]:
    errs: list[str] = []
    if path.name == "verify_source_hygiene.py":
        return errs
    for tok in FORBIDDEN_CODE_TOKENS:
        if tok in text:
            errs.append(f"{path}: forbidden token {tok}")
    if path.suffix == ".rs":
        for tok in FORBIDDEN_RS_TOKENS:
            if tok in text:
                errs.append(f"{path}: forbidden Rust token {tok}")
    if path.suffix == ".ts":
        for label, pat in TS_FORBIDDEN_PATTERNS:
            if pat.search(text):
                errs.append(f"{path}: forbidden TypeScript {label}")
    return errs


def check_engineering_doc(path: Path, text: str) -> list[str]:
    errs: list[str] = []
    if not text.isascii():
        errs.append(f"{path}: non-ASCII character in engineering doc")
    for tok in DOC_FORBIDDEN_SUBSTRINGS:
        if tok in text:
            errs.append(f"{path}: forbidden doc substring {tok}")
    if any(ch in DOC_BOX_CHARS for ch in text) or DOC_ASCII_BOX_RE.search(text):
        errs.append(f"{path}: forbidden ASCII box in engineering doc")
    if has_emoji(text):
        errs.append(f"{path}: forbidden emoji in engineering doc")
    if DOC_EMAIL_RE.search(text):
        errs.append(f"{path}: forbidden email PII in engineering doc")
    m_promo = DOC_PROMO_RE.search(text)
    if m_promo:
        errs.append(f"{path}: non-technical term {m_promo.group(0)} in engineering doc")
    for line_no, line in enumerate(text.splitlines(), start=1):
        if DOC_SNAKE_HEADING_RE.match(line):
            errs.append(f"{path}:{line_no}: snake_case identifier in markdown heading")
    return errs


def count_inventory(repo_root: Path) -> dict[str, int]:
    counts = {
        "coq": 0,
        "lean4": 0,
        "proverif": 0,
        "tla": 0,
        "quint": 0,
        "verus": 0,
        "kani": 0,
        "easycrypt": 0,
        "wgsl": 0,
        "fmea": 0,
        "wasm_exports": 0,
        "docs": 0,
    }
    for path in repo_root.rglob("*"):
        if not path.is_file() or should_skip(path):
            continue
        ext = path.suffix
        name = path.name
        if ext == ".v":
            counts["coq"] += 1
        elif ext == ".lean" and name != "lakefile.lean":
            counts["lean4"] += 1
        elif ext == ".pv":
            counts["proverif"] += 1
        elif ext == ".tla":
            counts["tla"] += 1
        elif ext == ".qnt":
            counts["quint"] += 1
        elif ext == ".rs" and name.startswith("verus_"):
            counts["verus"] += 1
        elif ext == ".rs" and name.startswith("kani_"):
            counts["kani"] += 1
        elif ext == ".ec":
            counts["easycrypt"] += 1
        elif ext == ".wgsl":
            counts["wgsl"] += 1
        if "sim-chaos-fmea" in path.parts and "scenarios" in path.parts and ext == ".rs":
            counts["fmea"] += 1
        if "pm-wasm-entry" in path.parts and "src" in path.parts and ext == ".rs":
            raw = path.read_text(encoding="utf-8")
            counts["wasm_exports"] += len(re.findall(r"no_mangle", raw))
        if "docs" in path.parts and ext == ".md":
            counts["docs"] += 1
    counts["provers_total"] = (
        counts["coq"]
        + counts["lean4"]
        + counts["proverif"]
        + counts["tla"]
        + counts["quint"]
        + counts["verus"]
        + counts["kani"]
    )
    return counts


def main() -> int:
    repo_root = Path(__file__).resolve().parent.parent
    errors: list[str] = []
    checked_ext = {
        ".rs",
        ".zig",
        ".wgsl",
        ".v",
        ".lean",
        ".pv",
        ".tla",
        ".qnt",
        ".ec",
        ".ts",
        ".css",
        ".toml",
        ".yaml",
        ".yml",
        ".py",
        ".ll",
        ".c",
        ".h",
        ".cpp",
        ".td",
        ".sh",
    }

    for path in sorted(repo_root.rglob("*")):
        if not path.is_file() or should_skip(path):
            continue
        rel = path.relative_to(repo_root).as_posix()
        m_fname = FORBIDDEN_FILENAME_RE.search(rel)
        if m_fname:
            errors.append(f"{path}: forbidden pipeline-numbered filename ({m_fname.group(0)})")
        if path.suffix in checked_ext or path.name == "CMakeLists.txt":
            text = path.read_text(encoding="utf-8")
            errors.extend(check_zero_comments(path, text))
            errors.extend(check_forbidden_tokens(path, text))
        elif (
            path.suffix == ".md"
            and "docs" in path.parts
            and "engineering" in path.parts
        ):
            text = path.read_text(encoding="utf-8")
            errors.extend(check_engineering_doc(path, text))

    inv = count_inventory(repo_root)
    expected = {
        "coq": 16,
        "lean4": 33,
        "proverif": 16,
        "tla": 16,
        "quint": 13,
        "verus": 23,
        "kani": 23,
        "provers_total": 140,
        "easycrypt": 1,
        "wgsl": 47,
        "fmea": 54,
        "wasm_exports": 73,
        "docs": 19,
    }
    for k, exp_v in expected.items():
        if inv[k] != exp_v:
            errors.append(f"inventory mismatch {k}: found {inv[k]}, expected {exp_v}")

    if errors:
        for e in errors:
            print(e, file=sys.stderr)
        return 1

    print(
        f"HYGIENE_PASS provers={inv['provers_total']}/140 easycrypt={inv['easycrypt']}/1 "
        f"wgsl={inv['wgsl']}/47 fmea={inv['fmea']}/54 wasm_exports={inv['wasm_exports']}/73 "
        f"docs={inv['docs']}/19"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())