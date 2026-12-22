import json
import re
import sys
from pathlib import Path

REG_RE = re.compile(r'%(?:"[^"]+"|[A-Za-z0-9_.$-]+)')
DEFINE_RE = re.compile(r"^define\b")
FUNC_NAME_RE = re.compile(r'(@(?:"[^"]+"|[A-Za-z0-9_.$-]+))\s*\(')
ASSIGN_RE = re.compile(r'^(%(?:"[^"]+"|[A-Za-z0-9_.$-]+))\s*=\s*(.+)$')
BR_COND_RE = re.compile(r'^br\s+i1\s+(%(?:"[^"]+"|[A-Za-z0-9_.$-]+))(?![A-Za-z0-9_.$-])')
SWITCH_RE = re.compile(r"^switch\s+([^,]+)")
DIV_REM_RE = re.compile(r"^(?:sdiv|udiv|srem|urem)(?![A-Za-z0-9_])")
GEP_STMT_RE = re.compile(r"^getelementptr(?![A-Za-z0-9_])\s+(.+)$")
GEP_EXPR_RE = re.compile(r"\bgetelementptr(?![A-Za-z0-9_])\b")
GEP_MOD_RE = re.compile(r"^(?:inbounds|nuw|nusw|inrange\([^)]*\))\s+")
STORE_RE = re.compile(r"^store(?![A-Za-z0-9_])\s+(.+)$")
STORE_MOD_RE = re.compile(r"^(?:volatile|atomic)\s+")
ATTR_PARENS_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*\([^)]*\)")
ZIG_DIV_BUILTIN_RE = re.compile(r"@(divTrunc|divFloor|divExact|rem|mod)(?![A-Za-z0-9_])")

ZIG_EXPLICIT_FILES = (
    "crypto-zig/src/constant_time.zig",
    "crypto-zig/src/fields/mersenne61.zig",
    "crypto-zig/src/fields/mersenne61_ext2.zig",
    "crypto-zig/src/fields/gf256_simd128.zig",
)

ZIG_CT_DIRS = (
    "aead",
    "hash",
    "kem",
    "kex",
    "mac",
    "pow",
    "prng",
    "sign",
    "vrf",
)


def strip_ll_comment(line: str) -> str:
    in_quote = False
    escaped = False
    for idx, ch in enumerate(line):
        if escaped:
            escaped = False
            continue
        if in_quote:
            if ch == "\\":
                escaped = True
            elif ch == '"':
                in_quote = False
            continue
        if ch == '"':
            in_quote = True
        elif ch == ";":
            return line[:idx]
    return line


def split_top_level_commas(text: str) -> list[str]:
    parts: list[str] = []
    start = 0
    paren = 0
    angle = 0
    bracket = 0
    in_quote = False
    escaped = False
    for idx, ch in enumerate(text):
        if escaped:
            escaped = False
            continue
        if in_quote:
            if ch == "\\":
                escaped = True
            elif ch == '"':
                in_quote = False
            continue
        if ch == '"':
            in_quote = True
        elif ch == "(":
            paren += 1
        elif ch == ")" and paren > 0:
            paren -= 1
        elif ch == "<":
            angle += 1
        elif ch == ">" and angle > 0:
            angle -= 1
        elif ch == "[":
            bracket += 1
        elif ch == "]" and bracket > 0:
            bracket -= 1
        elif ch == "," and paren == 0 and angle == 0 and bracket == 0:
            parts.append(text[start:idx].strip())
            start = idx + 1
    tail = text[start:].strip()
    if tail:
        parts.append(tail)
    return parts


def find_matching_paren(text: str, open_idx: int) -> int:
    depth = 0
    in_quote = False
    escaped = False
    for idx in range(open_idx, len(text)):
        ch = text[idx]
        if escaped:
            escaped = False
            continue
        if in_quote:
            if ch == "\\":
                escaped = True
            elif ch == '"':
                in_quote = False
            continue
        if ch == '"':
            in_quote = True
        elif ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
            if depth == 0:
                return idx
    return -1


def parse_define_header(header: str) -> tuple[str, set[str]]:
    match = FUNC_NAME_RE.search(header)
    if match is None:
        return ("@unknown", set())
    fn_name = match.group(1)
    open_idx = match.end() - 1
    close_idx = find_matching_paren(header, open_idx)
    if close_idx == -1:
        return (fn_name, set())
    args_raw = header[open_idx + 1 : close_idx]
    tainted: set[str] = set()
    for arg in split_top_level_commas(args_raw):
        cleaned = ATTR_PARENS_RE.sub("", arg).strip()
        regs = REG_RE.findall(cleaned)
        if regs:
            tainted.add(regs[-1])
    return (fn_name, tainted)


def strip_gep_modifiers(text: str) -> str:
    cur = text.strip()
    while True:
        match = GEP_MOD_RE.match(cur)
        if match is None:
            break
        cur = cur[match.end() :].strip()
    return cur


def extract_gep_index_operands(gep_args_text: str) -> list[str]:
    parts = split_top_level_commas(gep_args_text)
    if len(parts) < 3:
        return []
    return parts[2:]


def find_nested_gep_index_regs(stmt: str) -> list[str]:
    regs: list[str] = []
    pos = 0
    while True:
        match = GEP_EXPR_RE.search(stmt, pos)
        if match is None:
            break
        tail = strip_gep_modifiers(stmt[match.end() :])
        if tail.startswith("("):
            close_idx = find_matching_paren(tail, 0)
            if close_idx != -1:
                inner = tail[1:close_idx]
                for operand in extract_gep_index_operands(inner):
                    regs.extend(REG_RE.findall(operand))
                pos = match.end() + close_idx
                continue
        pos = match.end()
    return regs


def parse_ll_functions(text: str) -> list[tuple[str, set[str], list[tuple[int, str]]]]:
    functions: list[tuple[str, set[str], list[tuple[int, str]]]] = []
    lines = text.splitlines()
    in_header = False
    header_parts: list[str] = []
    in_body = False
    brace_depth = 0
    cur_name = ""
    cur_params: set[str] = set()
    cur_insts: list[tuple[int, str]] = []

    for line_no, raw in enumerate(lines, start=1):
        code = strip_ll_comment(raw).strip()
        if not code:
            continue

        if not in_body and not in_header:
            if DEFINE_RE.match(code):
                in_header = True
                header_parts = [code]
                if "{" in code:
                    joined = " ".join(header_parts)
                    brace_pos = joined.index("{")
                    cur_name, cur_params = parse_define_header(joined[:brace_pos])
                    cur_insts = []
                    in_header = False
                    in_body = True
                    after = joined[brace_pos + 1 :]
                    brace_depth = 1 + after.count("{") - after.count("}")
                    remainder = after.strip()
                    if remainder and remainder != "}":
                        cur_insts.append((line_no, remainder.rstrip("}").strip()))
                    if brace_depth <= 0:
                        functions.append((cur_name, cur_params, cur_insts))
                        in_body = False
                        brace_depth = 0
            continue

        if in_header:
            header_parts.append(code)
            if "{" in code:
                joined = " ".join(header_parts)
                brace_pos = joined.index("{")
                cur_name, cur_params = parse_define_header(joined[:brace_pos])
                cur_insts = []
                in_header = False
                in_body = True
                after = joined[brace_pos + 1 :]
                brace_depth = 1 + after.count("{") - after.count("}")
                remainder = after.strip()
                if remainder and remainder != "}":
                    cur_insts.append((line_no, remainder.rstrip("}").strip()))
                if brace_depth <= 0:
                    functions.append((cur_name, cur_params, cur_insts))
                    in_body = False
                    brace_depth = 0
            continue

        if in_body:
            opens = code.count("{")
            closes = code.count("}")
            if code != "}":
                cleaned = code.rstrip("}").strip() if brace_depth + opens - closes <= 0 else code
                if cleaned:
                    cur_insts.append((line_no, cleaned))
            brace_depth += opens - closes
            if brace_depth <= 0:
                functions.append((cur_name, cur_params, cur_insts))
                in_body = False
                brace_depth = 0

    return functions


def propagate_taint(params: set[str], insts: list[tuple[int, str]]) -> set[str]:
    tainted = set(params)
    max_passes = len(insts) + 2
    for _ in range(max_passes):
        changed = False
        for _, stmt in insts:
            assign = ASSIGN_RE.match(stmt)
            if assign is not None:
                dst = assign.group(1)
                rhs = assign.group(2).strip()
                if dst not in tainted:
                    for reg in REG_RE.findall(rhs):
                        if reg in tainted:
                            tainted.add(dst)
                            changed = True
                            break
                continue
            store_m = STORE_RE.match(stmt)
            if store_m is not None:
                body = store_m.group(1).strip()
                while True:
                    mod_m = STORE_MOD_RE.match(body)
                    if mod_m is None:
                        break
                    body = body[mod_m.end() :].strip()
                parts = split_top_level_commas(body)
                if len(parts) >= 2:
                    val_regs = REG_RE.findall(parts[0])
                    if any(r in tainted for r in val_regs):
                        dst_regs = REG_RE.findall(parts[1])
                        if dst_regs and dst_regs[-1] not in tainted:
                            tainted.add(dst_regs[-1])
                            changed = True
        if not changed:
            break
    return tainted


def analyze_ll_text(rel_path: str, text: str) -> tuple[int, list[dict[str, object]]]:
    functions = parse_ll_functions(text)
    violations: list[dict[str, object]] = []
    for fn_name, params, insts in functions:
        tainted = propagate_taint(params, insts)
        for line_no, stmt in insts:
            br_m = BR_COND_RE.match(stmt)
            if br_m is not None:
                cond = br_m.group(1)
                if cond in tainted:
                    violations.append(
                        {
                            "detail": f"secret-tainted branch condition {cond}",
                            "file": rel_path,
                            "function": fn_name,
                            "instruction": stmt,
                            "line": line_no,
                            "rule": "tainted_branch",
                        }
                    )

            sw_m = SWITCH_RE.match(stmt)
            if sw_m is not None:
                sw_regs = REG_RE.findall(sw_m.group(1))
                for reg in sw_regs:
                    if reg in tainted:
                        violations.append(
                            {
                                "detail": f"secret-tainted switch value {reg}",
                                "file": rel_path,
                                "function": fn_name,
                                "instruction": stmt,
                                "line": line_no,
                                "rule": "tainted_switch",
                            }
                        )
                        break

            assign = ASSIGN_RE.match(stmt)
            op_text = assign.group(2).strip() if assign is not None else stmt
            if DIV_REM_RE.match(op_text) is not None:
                op_word = op_text.split()[0]
                violations.append(
                    {
                        "detail": f"variable-time LLVM instruction {op_word}",
                        "file": rel_path,
                        "function": fn_name,
                        "instruction": stmt,
                        "line": line_no,
                        "rule": "variable_time_div_rem",
                    }
                )

            gep_m = GEP_STMT_RE.match(op_text)
            if gep_m is not None:
                gep_body = strip_gep_modifiers(gep_m.group(1))
                idx_ops = extract_gep_index_operands(gep_body)
                for idx_op in idx_ops:
                    for reg in REG_RE.findall(idx_op):
                        if reg in tainted:
                            violations.append(
                                {
                                    "detail": f"secret-tainted GEP index {reg}",
                                    "file": rel_path,
                                    "function": fn_name,
                                    "instruction": stmt,
                                    "line": line_no,
                                    "rule": "tainted_gep_index",
                                }
                            )
                            break
            else:
                nested_regs = find_nested_gep_index_regs(op_text)
                for reg in nested_regs:
                    if reg in tainted:
                        violations.append(
                            {
                                "detail": f"secret-tainted nested GEP index {reg}",
                                "file": rel_path,
                                "function": fn_name,
                                "instruction": stmt,
                                "line": line_no,
                                "rule": "tainted_gep_index",
                            }
                        )
                        break

    return (len(functions), violations)


def strip_zig_tests_and_literals(text: str) -> str:
    n = len(text)
    out: list[str] = []
    i = 0
    slash_slash = "/" + "/"
    backslash_backslash = "\\" + "\\"
    in_test = False
    pending_test = False
    test_depth = 0
    prev_ident_char = False

    def is_ident_char(ch: str) -> bool:
        return ch.isalnum() or ch == "_"

    while i < n:
        ch = text[i]

        if ch == "\n":
            out.append("\n")
            i += 1
            prev_ident_char = False
            continue

        if text.startswith(slash_slash, i):
            while i < n and text[i] != "\n":
                out.append(" ")
                i += 1
            prev_ident_char = False
            continue

        if text.startswith(backslash_backslash, i):
            while i < n and text[i] != "\n":
                out.append(" ")
                i += 1
            prev_ident_char = False
            continue

        if ch == '"':
            out.append(" ")
            i += 1
            while i < n:
                c = text[i]
                if c == "\\":
                    if i + 1 < n and text[i + 1] == "\n":
                        out.append(" \n")
                        i += 2
                    else:
                        out.append("  " if i + 1 < n else " ")
                        i += 2
                    continue
                if c == '"':
                    out.append(" ")
                    i += 1
                    break
                out.append("\n" if c == "\n" else " ")
                i += 1
            prev_ident_char = False
            continue

        if ch == "'":
            out.append(" ")
            i += 1
            while i < n:
                c = text[i]
                if c == "\\":
                    out.append("  " if i + 1 < n else " ")
                    i += 2
                    continue
                if c == "'":
                    out.append(" ")
                    i += 1
                    break
                out.append("\n" if c == "\n" else " ")
                i += 1
            prev_ident_char = False
            continue

        if in_test:
            if ch == "{":
                test_depth += 1
            elif ch == "}":
                test_depth -= 1
                if test_depth == 0:
                    in_test = False
            out.append(" ")
            i += 1
            prev_ident_char = False
            continue

        if pending_test:
            if ch == "{":
                pending_test = False
                in_test = True
                test_depth = 1
                out.append(" ")
                i += 1
                prev_ident_char = False
                continue
            if ch in (";", ":", ",", ")", "="):
                pending_test = False
            elif not ch.isspace() and not is_ident_char(ch):
                pending_test = False
            out.append(ch)
            i += 1
            prev_ident_char = is_ident_char(ch)
            continue

        if (
            not prev_ident_char
            and (i == 0 or text[i - 1] not in ("@", "."))
            and text.startswith("test", i)
            and (i + 4 >= n or not is_ident_char(text[i + 4]))
        ):
            pending_test = True
            out.append("test")
            i += 4
            prev_ident_char = True
            continue

        out.append(ch)
        i += 1
        prev_ident_char = is_ident_char(ch)

    return "".join(out)


def analyze_zig_text(rel_path: str, text: str) -> list[dict[str, object]]:
    cleaned = strip_zig_tests_and_literals(text)
    violations: list[dict[str, object]] = []
    for line_no, line in enumerate(cleaned.splitlines(), start=1):
        for match in ZIG_DIV_BUILTIN_RE.finditer(line):
            builtin = "@" + match.group(1)
            violations.append(
                {
                    "detail": f"variable-time Zig builtin {builtin} outside test block",
                    "file": rel_path,
                    "function": "module",
                    "instruction": text.splitlines()[line_no - 1].strip(),
                    "line": line_no,
                    "rule": "zig_variable_time_div_rem",
                }
            )
    return violations


def discover_zig_files(repo_root: Path) -> tuple[list[Path], list[dict[str, object]]]:
    paths: set[Path] = set()
    missing_violations: list[dict[str, object]] = []
    for rel in ZIG_EXPLICIT_FILES:
        full = repo_root / rel
        if full.is_file():
            paths.add(full)
        else:
            missing_violations.append(
                {
                    "detail": f"expected constant-time Zig file missing: {rel}",
                    "file": rel,
                    "function": "manifest",
                    "instruction": "",
                    "line": 0,
                    "rule": "missing_zig_file",
                }
            )
    for subdir in ZIG_CT_DIRS:
        dir_path = repo_root / "crypto-zig" / "src" / subdir
        if dir_path.is_dir():
            for zig_file in sorted(dir_path.rglob("*.zig")):
                if zig_file.is_file():
                    paths.add(zig_file)
    return (sorted(paths, key=lambda p: p.relative_to(repo_root).as_posix()), missing_violations)


def main() -> int:
    repo_root = Path(__file__).resolve().parent.parent
    fiat_dir = repo_root / "crypto-zig" / "src" / "fiat_generated"
    ll_files = sorted(fiat_dir.glob("*.ll"), key=lambda p: p.relative_to(repo_root).as_posix()) if fiat_dir.is_dir() else []

    ll_functions_scanned = 0
    violations: list[dict[str, object]] = []
    ll_rel_names: list[str] = []

    for ll_path in ll_files:
        rel = ll_path.relative_to(repo_root).as_posix()
        ll_rel_names.append(rel)
        fn_count, file_violations = analyze_ll_text(rel, ll_path.read_text(encoding="utf-8"))
        ll_functions_scanned += fn_count
        violations.extend(file_violations)

    zig_files, missing_zig_violations = discover_zig_files(repo_root)
    violations.extend(missing_zig_violations)
    zig_rel_names: list[str] = []

    for zig_path in zig_files:
        rel = zig_path.relative_to(repo_root).as_posix()
        zig_rel_names.append(rel)
        violations.extend(analyze_zig_text(rel, zig_path.read_text(encoding="utf-8")))

    violations.sort(
        key=lambda v: (
            str(v["file"]),
            int(str(v["line"])),
            str(v["rule"]),
            str(v["detail"]),
        )
    )

    ok = len(violations) == 0 and len(ll_files) == 4
    report = {
        "ll_files": ll_rel_names,
        "ll_files_scanned": len(ll_files),
        "ll_functions_scanned": ll_functions_scanned,
        "status": "PASS" if ok else "FAIL",
        "violations": violations,
        "violations_count": len(violations),
        "zig_files": zig_rel_names,
        "zig_files_scanned": len(zig_files),
    }
    print(json.dumps(report, sort_keys=True, indent=2))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
