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
ZIG_DIV_OP_RE = re.compile(r"(?<![/*])/(?![/*])|(?<![+\-*<])%")
ZIG_FN_DECL_RE = re.compile(r"\bfn\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(")
ZIG_CONST_BLK_RE = re.compile(r"\bconst\s+([A-Za-z_][A-Za-z0-9_]*)\s*:[^=]*=\s*[A-Za-z_][A-Za-z0-9_]*\s*:")

AUDITED_PUBLIC_ALLOWLIST: frozenset[tuple[str, str, str]] = frozenset(
    {
        ("crypto-zig/src/fields/dyadic_phi_rotate61.zig", "rotl61", "const s_mod: u6 = @intCast(@as(u8, shift) % 61);"),
        ("crypto-zig/src/fields/dyadic_phi_rotate61.zig", "rotr61", "const s_mod: u8 = @as(u8, shift) % 61;"),
        ("crypto-zig/src/fields/dyadic_phi_rotate61.zig", "rotr61", "const left_shift: u6 = @intCast((61 - s_mod) % 61);"),
        ("crypto-zig/src/fields/dyadic_phi_rotate61.zig", "mulPow2", "const rem: u6 = @intCast(@mod(@as(i64, exp2), 61));"),
        ("crypto-zig/src/fields/dyadic_phi_rotate61.zig", "liftF32BitsCt", "const rot_shift: u6 = @intCast((exp_bits + 33) % 61);"),
        ("crypto-zig/src/fields/dyadic_phi_rotate61.zig", "pm_dyadic_rotl61", "return rotl61(x, @intCast(shift % 61));"),
        ("crypto-zig/src/fields/garner_mrc_signed.zig", "decomposeSignedI64", "out[i] = @intCast(@mod(value, p));"),
        ("crypto-zig/src/fields/garner_mrc_signed.zig", "computeMixedRadixDigits", "v[0] = @as(u32, residues[0]) % PRIMES[0];"),
        ("crypto-zig/src/fields/garner_mrc_signed.zig", "computeMixedRadixDigits", "var t: u32 = @as(u32, residues[i]) % mi;"),
        ("crypto-zig/src/fields/garner_mrc_signed.zig", "computeMixedRadixDigits", "t = (diff * GARNER_INVERSES[i][j]) % mi;"),
        ("crypto-zig/src/kem/ml_kem_768_fips203.zig", "keccakF1600", "const t_val: u64 = bc[(col + 4) % 5] ^ rotl64(bc[(col + 1) % 5], 1);"),
        ("crypto-zig/src/kem/ml_kem_768_fips203.zig", "keccakF1600", "st[chi_row + lane] ^= (~bc[(lane + 1) % 5]) & bc[(lane + 2) % 5];"),
        ("crypto-zig/src/kem/ml_kem_768_fips203.zig", "keccakSponge", "while (w < rate / 8) : (w += 1) {"),
        ("crypto-zig/src/kem/ml_kem_768_fips203.zig", "keccakSponge", "while (lw < rate / 8) : (lw += 1) {"),
        ("crypto-zig/src/kem/ml_kem_768_fips203.zig", "keccakSponge", "while (sw < rate / 8) : (sw += 1) {"),
        ("crypto-zig/src/pow/argon2id_64mib_gate.zig", "mapRefIndex", "return @intCast((@as(u64, start_pos) + rel_pos) % @as(u64, lane_length));"),
        ("crypto-zig/src/pow/argon2id_64mib_gate.zig", "requiredBlocks", "const q: u32 = params.m_cost_kib - (params.m_cost_kib % (4 * params.lanes));"),
        ("crypto-zig/src/pow/argon2id_64mib_gate.zig", "hashWithWorkspace", "const lane_length: u32 = @intCast(total_blocks / @as(usize, lanes));"),
        ("crypto-zig/src/pow/argon2id_64mib_gate.zig", "hashWithWorkspace", "const segment_length: u32 = lane_length / SYNC_POINTS;"),
        ("crypto-zig/src/pow/argon2id_64mib_gate.zig", "hashWithWorkspace", "const addr_slot = index % BLOCK_QWORDS;"),
        ("crypto-zig/src/pow/argon2id_64mib_gate.zig", "hashWithWorkspace", "const ref_lane: u32 = if (pass == 0 and slice == 0) cur_lane else j2 % lanes;"),
        ("crypto-zig/src/pow/argon2id_64mib_gate.zig", "meetsLeadingZeroBits", "const full_bytes = required_bits / 8;"),
        ("crypto-zig/src/pow/argon2id_64mib_gate.zig", "meetsLeadingZeroBits", "const rem_bits: u3 = @intCast(required_bits % 8);"),
        ("crypto-zig/src/prng/philox4x32_10.zig", "uniformF32x4", "const scale: f32 = 1.0 / 16_777_216.0;"),
        ("crypto-zig/src/sign/ml_dsa_65_fips204.zig", "keccakF1600", "const xm1: usize = (x + 4) % 5;"),
        ("crypto-zig/src/sign/ml_dsa_65_fips204.zig", "keccakF1600", "const xp1: usize = (x + 1) % 5;"),
        ("crypto-zig/src/sign/ml_dsa_65_fips204.zig", "keccakF1600", "const ny: usize = (2 * x + 3 * y) % 5;"),
        ("crypto-zig/src/sign/ml_dsa_65_fips204.zig", "keccakF1600", "const idx1: usize = ((x + 1) % 5) + 5 * y;"),
        ("crypto-zig/src/sign/ml_dsa_65_fips204.zig", "keccakF1600", "const idx2: usize = ((x + 2) % 5) + 5 * y;"),
        ("crypto-zig/src/sign/ml_dsa_65_fips204.zig", "const:ZETAS_MONT", "const r_mod_q: u64 = (1 << 32) % q_u64;"),
        ("crypto-zig/src/sign/ml_dsa_65_fips204.zig", "const:ZETAS_MONT", "res = (res * base) % q_u64;"),
        ("crypto-zig/src/sign/ml_dsa_65_fips204.zig", "const:ZETAS_MONT", "base = (base * base) % q_u64;"),
        ("crypto-zig/src/sign/ml_dsa_65_fips204.zig", "const:ZETAS_MONT", "const val: u64 = (res * r_mod_q) % q_u64;"),
        ("crypto-zig/src/sign/ml_dsa_65_fips204.zig", "const:ZETAS_MONT", "if (val > (q_u64 - 1) / 2) {"),
        ("crypto-zig/src/sign/slh_dsa_128s_fips205.zig", "keccakF1600", "dvec[dx] = col[(dx + 4) % 5] ^ rotl64(col[(dx + 1) % 5], 1);"),
        ("crypto-zig/src/sign/slh_dsa_128s_fips205.zig", "keccakF1600", "const ny = (2 * rx + 3 * ry) % 5;"),
        ("crypto-zig/src/sign/slh_dsa_128s_fips205.zig", "keccakF1600", "st[row + cx] = bmat[row + cx] ^ ((~bmat[row + ((cx + 1) % 5)]) & bmat[row + ((cx + 2) % 5)]);"),
        ("crypto-zig/src/sign/slh_dsa_128s_fips205.zig", "absorbBlock", "for (0..(KECCAK_RATE / 8)) |lane_i| {"),
        ("crypto-zig/src/sign/slh_dsa_128s_fips205.zig", "finalizeSqueeze", "for (0..(KECCAK_RATE / 8)) |lane_i| {"),
    }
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
    slash_star = "/" + "*"
    star_slash = "*" + "/"
    backslash_backslash = "\\" + "\\"
    in_skip = False
    pending_test = False
    pending_comptime = False
    skip_depth = 0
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

        if text.startswith(slash_star, i):
            out.append("  ")
            i += 2
            while i < n and not text.startswith(star_slash, i):
                out.append("\n" if text[i] == "\n" else " ")
                i += 1
            if i < n:
                out.append("  ")
                i += 2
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

        if in_skip:
            if ch == "{":
                skip_depth += 1
            elif ch == "}":
                skip_depth -= 1
                if skip_depth == 0:
                    in_skip = False
            out.append("\n" if ch == "\n" else " ")
            i += 1
            prev_ident_char = False
            continue

        if pending_comptime:
            if ch == "{":
                pending_comptime = False
                in_skip = True
                skip_depth = 1
                out.append(" ")
                i += 1
                prev_ident_char = False
                continue
            if not ch.isspace():
                pending_comptime = False

        if pending_test:
            if ch == "{":
                pending_test = False
                in_skip = True
                skip_depth = 1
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

        if (
            not prev_ident_char
            and (i == 0 or text[i - 1] not in ("@", "."))
            and text.startswith("comptime", i)
            and (i + 8 >= n or not is_ident_char(text[i + 8]))
        ):
            pending_comptime = True
            out.append("comptime")
            i += 8
            prev_ident_char = True
            continue

        out.append(ch)
        i += 1
        prev_ident_char = is_ident_char(ch)

    return "".join(out)


def analyze_zig_text(rel_path: str, text: str) -> tuple[list[dict[str, object]], list[dict[str, object]]]:
    cleaned = strip_zig_tests_and_literals(text)
    orig_lines = text.splitlines()
    violations: list[dict[str, object]] = []
    allowlist_hits: list[dict[str, object]] = []

    brace_depth = 0
    scope_stack: list[tuple[int, str]] = []
    pending_scope: str | None = None

    for line_no, line in enumerate(cleaned.splitlines(), start=1):
        stripped_clean = line.strip()
        if pending_scope is None:
            fn_m = ZIG_FN_DECL_RE.search(stripped_clean)
            if fn_m is not None:
                pending_scope = fn_m.group(1)
            else:
                cb_m = ZIG_CONST_BLK_RE.search(stripped_clean)
                if cb_m is not None:
                    pending_scope = "const:" + cb_m.group(1)

        enclosing_fn = scope_stack[-1][1] if scope_stack else "module"
        if pending_scope is not None and "{" in stripped_clean and not scope_stack:
            enclosing_fn = pending_scope

        orig_stripped = orig_lines[line_no - 1].strip() if line_no <= len(orig_lines) else stripped_clean
        key = (rel_path, enclosing_fn, orig_stripped)

        builtin_match = ZIG_DIV_BUILTIN_RE.search(line)
        op_match = ZIG_DIV_OP_RE.search(line)
        if builtin_match is not None or op_match is not None:
            if key in AUDITED_PUBLIC_ALLOWLIST:
                allowlist_hits.append(
                    {
                        "file": rel_path,
                        "function": enclosing_fn,
                        "instruction": orig_stripped,
                        "line": line_no,
                    }
                )
            else:
                if builtin_match is not None:
                    builtin = "@" + builtin_match.group(1)
                    violations.append(
                        {
                            "detail": f"variable-time Zig builtin {builtin} outside audited public allowlist",
                            "file": rel_path,
                            "function": enclosing_fn,
                            "instruction": orig_stripped,
                            "line": line_no,
                            "rule": "zig_variable_time_div_rem",
                        }
                    )
                if op_match is not None:
                    op_sym = op_match.group(0)
                    violations.append(
                        {
                            "detail": f"variable-time Zig operator {op_sym} outside audited public allowlist",
                            "file": rel_path,
                            "function": enclosing_fn,
                            "instruction": orig_stripped,
                            "line": line_no,
                            "rule": "zig_variable_time_div_rem_op",
                        }
                    )

        for ch in line:
            if ch == "{":
                brace_depth += 1
                if pending_scope is not None:
                    scope_stack.append((brace_depth, pending_scope))
                    pending_scope = None
            elif ch == "}":
                while scope_stack and scope_stack[-1][0] >= brace_depth:
                    scope_stack.pop()
                if brace_depth > 0:
                    brace_depth -= 1
            elif ch == ";" and pending_scope is not None:
                pending_scope = None

    return (violations, allowlist_hits)


def discover_zig_files(repo_root: Path) -> tuple[list[Path], list[dict[str, object]]]:
    src_root = repo_root / "crypto-zig" / "src"
    if not src_root.is_dir():
        return (
            [],
            [
                {
                    "detail": "expected Zig source root missing: crypto-zig/src",
                    "file": "crypto-zig/src",
                    "function": "manifest",
                    "instruction": "",
                    "line": 0,
                    "rule": "missing_zig_root",
                }
            ],
        )
    paths = sorted(
        (p for p in src_root.rglob("*.zig") if p.is_file()),
        key=lambda p: p.relative_to(repo_root).as_posix(),
    )
    return (paths, [])


def main() -> int:
    repo_root = Path(__file__).resolve().parent.parent
    fiat_dir = repo_root / "crypto-zig" / "src" / "fiat_generated"
    ll_files = sorted(fiat_dir.glob("*.ll"), key=lambda p: p.relative_to(repo_root).as_posix()) if fiat_dir.is_dir() else []

    ll_functions_scanned = 0
    violations: list[dict[str, object]] = []
    allowlist_hits: list[dict[str, object]] = []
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
        file_violations, file_hits = analyze_zig_text(rel, zig_path.read_text(encoding="utf-8"))
        violations.extend(file_violations)
        allowlist_hits.extend(file_hits)

    violations.sort(
        key=lambda v: (
            str(v["file"]),
            int(str(v["line"])),
            str(v["rule"]),
            str(v["detail"]),
        )
    )
    allowlist_hits.sort(
        key=lambda h: (
            str(h["file"]),
            int(str(h["line"])),
            str(h["function"]),
        )
    )

    ok = len(violations) == 0 and len(ll_files) == 4
    report = {
        "audited_public_allowlist_hits": len(allowlist_hits),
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
