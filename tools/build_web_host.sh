#!/usr/bin/env bash
# Bundle the playground scripts and the Node.js execution host.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
esbuild="$root/npm/node_modules/.bin/esbuild"

if [ ! -x "$esbuild" ]; then
    echo "Run npm ci --prefix npm in $root first." >&2
    exit 1
fi

"$esbuild" "$root/npm/src/host.ts" --bundle --format=iife --target=es2020 \
    --global-name=CppBoltHost --footer:js='globalThis.createWasmHost = CppBoltHost.createWasmHost;' \
    --outfile="$root/web/host.js"
"$esbuild" "$root/npm/src/host.ts" --bundle --platform=node --target=node18 \
    --format=cjs --outfile="$root/web/host.cjs"
"$esbuild" "$root/web/playground-worker.ts" --bundle --format=iife --target=es2020 \
    --outfile="$root/web/playground-worker.bundle.js"
