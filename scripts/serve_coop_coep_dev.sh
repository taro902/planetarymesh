#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PORT="${PM_DEV_PORT:-4173}"
HOST="${PM_DEV_HOST:-127.0.0.1}"

if [[ ! -f "${ROOT_DIR}/packages/browser-shim/dist/index.js" ]]; then
  pnpm --dir "${ROOT_DIR}" --filter @planetarymesh/browser-shim run build
fi

if [[ ! -f "${ROOT_DIR}/packages/ui-cockpit/dist/index.js" ]]; then
  pnpm --dir "${ROOT_DIR}" --filter @planetarymesh/ui-cockpit run build
fi

if [[ "${PM_AUTOBUILD_WASM:-0}" == "1" ]] && [[ ! -f "${ROOT_DIR}/target/wasm32-unknown-unknown/wasm-release/pm_wasm_entry.wasm" ]]; then
  pnpm --dir "${ROOT_DIR}" run build:wasm
fi

exec python3 - "${ROOT_DIR}" "${HOST}" "${PORT}" <<'PY'
import http.server
import json
import mimetypes
import os
import sys
import urllib.parse

root_dir = os.path.realpath(sys.argv[1])
host = sys.argv[2]
port = int(sys.argv[3])

ui_dir = os.path.realpath(os.path.join(root_dir, "packages", "ui-cockpit"))
shim_dist = os.path.realpath(os.path.join(root_dir, "packages", "browser-shim", "dist"))

wasm_candidates = [
    os.path.join(root_dir, "target", "wasm32-unknown-unknown", "wasm-release", "pm_wasm_entry.wasm"),
    os.path.join(root_dir, "dist", "wasm", "planetarymesh_runtime.wasm"),
    os.path.join(root_dir, "target", "wasm32-unknown-unknown", "release", "pm_wasm_entry.wasm"),
]

MIME_OVERRIDES = {
    ".html": "text/html; charset=utf-8",
    ".js": "application/javascript; charset=utf-8",
    ".mjs": "application/javascript; charset=utf-8",
    ".css": "text/css; charset=utf-8",
    ".wgsl": "text/plain; charset=utf-8",
    ".wasm": "application/wasm",
    ".json": "application/json; charset=utf-8",
    ".svg": "image/svg+xml",
}

FAVICON_SVG = (
    "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'>"
    "<circle cx='12' cy='12' r='10' fill='rgb(245,243,238)' stroke='rgb(24,24,27)' stroke-width='2'/>"
    "<circle cx='12' cy='12' r='3.5' fill='rgb(217,72,15)'/>"
    "</svg>"
).encode("utf-8")

def find_wasm():
    for cand in wasm_candidates:
        if os.path.isfile(cand):
            return os.path.realpath(cand)
    return None

def resolve_asset(raw_path):
    path = urllib.parse.unquote(urllib.parse.urlsplit(raw_path).path)
    if path == "/" or path == "/index.html":
        return os.path.join(ui_dir, "index.html"), "text/html; charset=utf-8", None
    if path == "/favicon.ico":
        return None, "image/svg+xml", FAVICON_SVG
    if path == "/wasm/manifest.json":
        wp = find_wasm()
        payload = json.dumps({
            "available": wp is not None,
            "byteLength": os.path.getsize(wp) if wp is not None else 0,
            "url": "/wasm/pm_wasm_entry.wasm",
        }).encode("utf-8")
        return None, "application/json; charset=utf-8", payload
    if path == "/wasm/pm_wasm_entry.wasm":
        wp = find_wasm()
        if wp is not None:
            return wp, "application/wasm", None
        return None, None, None

    prefixes = [
        ("/styles/", os.path.join(ui_dir, "styles")),
        ("/shaders/", os.path.join(ui_dir, "shaders")),
        ("/dist/", os.path.join(ui_dir, "dist")),
        ("/browser-shim/", shim_dist),
    ]
    for prefix, base in prefixes:
        if path.startswith(prefix):
            rel = path[len(prefix):]
            target = os.path.realpath(os.path.join(base, rel))
            if target.startswith(base + os.sep) and os.path.isfile(target):
                ext = os.path.splitext(target)[1].lower()
                ctype = MIME_OVERRIDES.get(ext) or mimetypes.guess_type(target)[0] or "application/octet-stream"
                return target, ctype, None
            return None, None, None
    return None, None, None

class CoopCoepHandler(http.server.BaseHTTPRequestHandler):
    def log_message(self, format, *args):
        return

    def send_common_headers(self, content_type, length):
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(length))
        self.send_header("Cross-Origin-Opener-Policy", "same-origin")
        self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
        self.send_header("Cross-Origin-Resource-Policy", "same-origin")
        self.send_header("Cache-Control", "no-store")

    def serve(self, send_body):
        filepath, ctype, inline_bytes = resolve_asset(self.path)
        if inline_bytes is not None:
            self.send_response(200)
            self.send_common_headers(ctype, len(inline_bytes))
            self.end_headers()
            if send_body:
                self.wfile.write(inline_bytes)
            return
        if filepath is not None:
            with open(filepath, "rb") as fh:
                data = fh.read()
            self.send_response(200)
            self.send_common_headers(ctype, len(data))
            self.end_headers()
            if send_body:
                self.wfile.write(data)
            return
        msg = b"Not Found"
        self.send_response(404)
        self.send_common_headers("text/plain; charset=utf-8", len(msg))
        self.end_headers()
        if send_body:
            self.wfile.write(msg)

    def do_GET(self):
        self.serve(True)

    def do_HEAD(self):
        self.serve(False)

class ReuseThreadingServer(http.server.ThreadingHTTPServer):
    allow_reuse_address = True

server = ReuseThreadingServer((host, port), CoopCoepHandler)
print(f"Serving COOP/COEP dev server on http://{host}:{port}", flush=True)
server.serve_forever()
PY