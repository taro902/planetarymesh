#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PORT="${PM_DEV_PORT:-4173}"
HOST="${PM_DEV_HOST:-127.0.0.1}"

exec python3 - "${ROOT_DIR}" "${HOST}" "${PORT}" <<'PY'
import functools
import http.server
import os
import sys

root_dir = sys.argv[1]
host = sys.argv[2]
port = int(sys.argv[3])

class CoopCoepHandler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm",
        ".wgsl": "text/wgsl; charset=utf-8",
        ".mjs": "application/javascript; charset=utf-8",
        ".js": "application/javascript; charset=utf-8",
        ".ts": "text/plain; charset=utf-8",
    }

    def end_headers(self):
        self.send_header("Cross-Origin-Opener-Policy", "same-origin")
        self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
        self.send_header("Cross-Origin-Resource-Policy", "same-origin")
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def do_GET(self):
        if self.path == "/" or self.path == "/index.html":
            body = b"<!doctype html><html><head><meta charset=utf-8><title>PlanetaryMesh</title></head><body><canvas id=pm-canvas></canvas></body></html>"
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        super().do_GET()

handler = functools.partial(CoopCoepHandler, directory=root_dir)
server = http.server.ThreadingHTTPServer((host, port), handler)
print(f"Serving COOP/COEP dev server on http://{host}:{port}", flush=True)
server.serve_forever()
PY