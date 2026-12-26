import re
import sys
from collections import deque
from pathlib import Path

HASH_CHAR = chr(35)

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

EXPECTED_INVENTORY = {
    "wgsl": 47,
    "coq": 16,
    "lean4": 33,
    "proverif": 16,
    "tla": 16,
    "quint": 13,
    "verus": 23,
    "kani": 23,
    "provers_total": 140,
    "easycrypt": 1,
    "wasm_exports": 73,
    "fmea": 54,
    "docs": 19,
}


def should_skip(path: Path) -> bool:
    return any(part in SKIP_DIRS for part in path.parts) or path.suffix == ".zip"


def ensure_pub_mod(lib_rs: Path, mod_name: str) -> bool:
    text = lib_rs.read_text(encoding="utf-8")
    decl = f"pub mod {mod_name};"
    if decl in text:
        return False
    lines = text.splitlines()
    insert_at = 0
    for idx, line in enumerate(lines):
        if line.strip().startswith("pub mod "):
            insert_at = idx + 1
    lines.insert(insert_at, decl)
    trailing = "\n" if text.endswith("\n") else ""
    lib_rs.write_text("\n".join(lines) + trailing, encoding="utf-8")
    return True


def ensure_kani_module(lib_rs: Path, rel_proof_path: str, mod_name: str) -> bool:
    text = lib_rs.read_text(encoding="utf-8")
    if rel_proof_path in text:
        return False
    snippet = (
        f"\n{HASH_CHAR}[allow(unexpected_cfgs)]\n"
        f"{HASH_CHAR}[cfg(kani)]\n"
        f'{HASH_CHAR}[path = "{rel_proof_path}"]\n'
        f"mod {mod_name};\n"
    )
    normalized = text.rstrip("\r\n") + "\n" + snippet
    lib_rs.write_text(normalized, encoding="utf-8")
    return True


def enforce_tablegen_double_newline(repo_root: Path) -> int:
    fixed = 0
    for td_path in sorted(repo_root.rglob("*.td")):
        if should_skip(td_path):
            continue
        raw = td_path.read_text(encoding="utf-8")
        normalized = raw.rstrip("\r\n") + "\n\n"
        if raw != normalized:
            td_path.write_text(normalized, encoding="utf-8")
            fixed += 1
    return fixed


def verify_32crate_kahn_dag(repo_root: Path) -> tuple[int, list[str]]:
    root_cargo = repo_root / "Cargo.toml"
    text = root_cargo.read_text(encoding="utf-8")
    m = re.search(r"members\s*=\s*\[([^\]]*)\]", text, re.DOTALL)
    if not m:
        raise RuntimeError("Missing workspace members array in root Cargo.toml")
    members = re.findall(r'"([^"]+)"', m.group(1))
    pkg_deps: dict[str, list[str]] = {}
    for mem in members:
        cpath = repo_root / mem / "Cargo.toml"
        if not cpath.exists():
            raise RuntimeError(f"Missing member Cargo.toml: {cpath}")
        ctext = cpath.read_text(encoding="utf-8")
        nm = re.search(r'(?m)^name\s*=\s*"([^"]+)"', ctext)
        if not nm:
            raise RuntimeError(f"Missing package name in {cpath}")
        pkg = nm.group(1)
        deps: list[str] = []
        in_deps = False
        for raw_line in ctext.splitlines():
            line = raw_line.strip()
            if not line or line.startswith(HASH_CHAR):
                continue
            if line.startswith("["):
                in_deps = line == "[dependencies]"
                continue
            if in_deps and "=" in line:
                dep_name, rhs = line.split("=", 1)
                dep_name = dep_name.strip()
                if "path" not in rhs:
                    raise RuntimeError(f"External dependency forbidden: {pkg} -> {dep_name}")
                deps.append(dep_name)
        pkg_deps[pkg] = deps

    if len(pkg_deps) != 32:
        raise RuntimeError(f"Expected 32 workspace crates, found {len(pkg_deps)}")

    indeg = {k: 0 for k in pkg_deps}
    adj: dict[str, list[str]] = {k: [] for k in pkg_deps}
    for pkg, deps in pkg_deps.items():
        for dep in deps:
            if dep not in pkg_deps:
                raise RuntimeError(f"Unknown internal dependency: {pkg} -> {dep}")
            adj[dep].append(pkg)
            indeg[pkg] += 1

    q = deque(sorted(k for k, v in indeg.items() if v == 0))
    order: list[str] = []
    while q:
        u = q.popleft()
        order.append(u)
        for v in sorted(adj[u]):
            indeg[v] -= 1
            if indeg[v] == 0:
                q.append(v)

    if len(order) != len(pkg_deps):
        raise RuntimeError("Cycle detected in Rust crate dependency DAG")
    return len(pkg_deps), order


def count_workspace_inventory(repo_root: Path) -> dict[str, int]:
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
    for path in sorted(repo_root.rglob("*")):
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


def verify_workspace_inventory(repo_root: Path) -> dict[str, int]:
    inv = count_workspace_inventory(repo_root)
    mismatches = []
    for key, exp_val in EXPECTED_INVENTORY.items():
        if inv[key] != exp_val:
            mismatches.append(f"{key}={inv[key]} (expected {exp_val})")
    if mismatches:
        raise RuntimeError("Inventory mismatch: " + ", ".join(mismatches))
    return inv


def main() -> int:
    repo_root = Path(__file__).resolve().parent.parent
    c_abi = ensure_pub_mod(
        repo_root / "crates" / "pm-abi" / "src" / "lib.rs",
        "sab_ext_cl17_cl24",
    )
    c_sched = ensure_pub_mod(
        repo_root / "crates" / "pm-scheduler" / "src" / "lib.rs",
        "tit_for_tat_accounting",
    )
    c_kani = ensure_kani_module(
        repo_root / "crates" / "pm-scheduler" / "src" / "lib.rs",
        "../proofs/kani_tit_for_tat_accounting.rs",
        "kani_tit_for_tat_accounting",
    )
    c_wasm_zk = ensure_pub_mod(
        repo_root / "crates" / "pm-wasm-entry" / "src" / "lib.rs",
        "zk_and_transport_exports",
    )
    c_wasm_mpc = ensure_pub_mod(
        repo_root / "crates" / "pm-wasm-entry" / "src" / "lib.rs",
        "mpc_and_routing_exports",
    )
    c_wasm_inf = ensure_pub_mod(
        repo_root / "crates" / "pm-wasm-entry" / "src" / "lib.rs",
        "inference_and_pcd_exports",
    )
    c_wasm_proto = ensure_pub_mod(
        repo_root / "crates" / "pm-wasm-entry" / "src" / "lib.rs",
        "protocol_and_accounting_exports",
    )
    c_fmea_inf = ensure_pub_mod(
        repo_root / "sim-chaos-fmea" / "src" / "lib.rs",
        "fmea_inference_and_privacy",
    )
    c_fmea_fold = ensure_pub_mod(
        repo_root / "sim-chaos-fmea" / "src" / "lib.rs",
        "fmea_folding_and_accounting",
    )
    td_fixed = enforce_tablegen_double_newline(repo_root)
    crate_count, topo_order = verify_32crate_kahn_dag(repo_root)
    inv = verify_workspace_inventory(repo_root)
    changes = (
        int(c_abi)
        + int(c_sched)
        + int(c_kani)
        + int(c_wasm_zk)
        + int(c_wasm_mpc)
        + int(c_wasm_inf)
        + int(c_wasm_proto)
        + int(c_fmea_inf)
        + int(c_fmea_fold)
        + td_fixed
    )
    print(
        f"WORKSPACE_DAG_OK crates={crate_count} changes={changes} td_normalized={td_fixed} "
        f"provers={inv['provers_total']} easycrypt={inv['easycrypt']} wgsl={inv['wgsl']} "
        f"fmea={inv['fmea']} wasm_exports={inv['wasm_exports']} docs={inv['docs']} "
        f"leaf={topo_order[0]} top={topo_order[-1]}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
