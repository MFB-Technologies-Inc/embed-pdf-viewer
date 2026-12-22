#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/two-tab/two-tab.sh, unchanged but for this line.
# CU-C8 (2026-12-14), ruling R-2. usage: two-tab.sh <label>   in the dev container, on
# /workspaces/wt/CU-C8, after core-wasm's build:wasm. Copies sync-check.html into
# examples/rust-kernel-eval and sync-check.ts into packages/core-wasm/test, serves the app with
# `vite` (dev) on 5252, runs two-tab.mjs in headless Chromium, then stops the server and removes
# the copies. Results in /workspaces/logs/CU-C8/<label>/two-tab.json.
set -uo pipefail
W=/workspaces/wt/CU-C8; S=$(cd "$(dirname "$0")" && pwd); OUT=/workspaces/logs/CU-C8/$1; mkdir -p "$OUT"
E=$W/examples/rust-kernel-eval
export PATH="/workspaces/bin:/home/node/.cargo/bin:$PATH" CI=true NPM_TOKEN=""
sed "s#@@REPO@@#$W#" "$S/sync-check.html" > "$E/sync-check.html"; cp "$S/sync-check.ts" "$W/packages/core-wasm/test/sync-check.ts"
cleanup() { [[ -n ${SERVER:-} ]] && { pkill -P "$SERVER"; kill "$SERVER"; } 2>/dev/null; rm -f "$E/sync-check.html" "$W/packages/core-wasm/test/sync-check.ts"; }
trap cleanup EXIT
(cd "$E" && exec pnpm exec vite --host 127.0.0.1 --port 5252 --strictPort) > "$OUT/vite.log" 2>&1 &
SERVER=$!
for _ in $(seq 1 60); do curl -fs http://127.0.0.1:5252/sync-check.html > /dev/null && break; sleep 1; done
node "$S/two-tab.mjs" "$W" "$OUT" > "$OUT/two-tab.log" 2>&1; e=$?
echo "two-tab exit=$e"; cat "$OUT/two-tab.log"
exit $e
