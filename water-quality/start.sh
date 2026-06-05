#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

echo "=== Building CLI ==="
cargo build --release

echo ""
echo "=== Fetching data ==="
./target/release/wq --output-dir web

echo ""
echo "=== Building WASM ==="
wasm-pack build crates/wasm --target web --out-dir ../../web/pkg

echo ""
echo "=== Serving web/ on http://localhost:8080 ==="
cd web
python3 -m http.server 8080
