#!/usr/bin/env bash
set -euo pipefail

ENGINE_JS="engine/stockfish-19-lite-single.js"
ENGINE_WASM="engine/stockfish-19-lite-single.wasm"

for asset in "$ENGINE_JS" "$ENGINE_WASM" "engine/package.json"; do
  if [[ ! -s "$asset" ]]; then
    echo "Missing original Stockfish asset: $asset" >&2
    exit 1
  fi
done

grep '  engine/stockfish-19-lite-single' SHA256SUMS | sha256sum --check
node --check api/engine.js
node --check website/public/app.js
printf 'Verified original Stockfish.js 19.0.1 Lite WASM assets (%s bytes).\n' "$(wc -c < "$ENGINE_WASM" | tr -d ' ')"
