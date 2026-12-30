#!/usr/bin/env bash
# CU-I (2026-12-29): upstream's viewer tests (packages/viewer/main/test), unchanged, against the
# viewer on the Rust kernel. In the dev container, on a tree whose core-wasm is built
# (`rows.sh <label> wasm-build`).
# usage: viewer-rust.sh <out-dir> [vitest arguments]
#   Builds the snippet door on the Rust kernel with the bundle's own Vite config, puts it in the
#   place of packages/viewer/main/dist, runs the tests and puts the TypeScript build back.
#   KEEP=1 keeps the Rust build in <out-dir>/dist-rust; a run that finds one there doesn't build.
set -uo pipefail
OUT=$1; shift
R=$(cd "$(dirname "$0")/../../../../.." && pwd)
B=$R/packages/rust-viewer-bundle; V=$R/packages/viewer/main; SAVED=$V/dist-typescript
export CI=true TZ=UTC PLAYWRIGHT_BROWSERS_PATH=${PLAYWRIGHT_BROWSERS_PATH:-/workspaces/ms-playwright}
mkdir -p "$OUT"
[[ -e $SAVED ]] && { echo "$SAVED exists: an interrupted run left it, put it back first"; exit 2; }
cleanup() {
  rm -f "$B/src/cu-i-entry.ts" "$B/src/cu-i-kernel.ts" "$B/cu-i.config.ts"
  if [[ -e $SAVED ]]; then rm -rf "$V/dist"; mv "$SAVED" "$V/dist"; fi
  [[ -n ${KEEP:-} ]] || rm -rf "$OUT/dist-rust"
}
trap cleanup EXIT
if [[ ! -e $OUT/dist-rust/embedpdf.js ]]; then
  # The kernel first, then the door: loading the door defines the element, and an
  # <embedpdf-viewer src> already in the page mounts at once. Both are dynamic imports, so that no
  # chunk they share is this entry, which waits for them. Not the bundle's `initKernel()`: it loads
  # the door too, so the import below would come after the element is defined, and the viewer could
  # be ready before the test page listens for it. The bundle's own order is in its `test:browser`.
  cat > "$B/src/cu-i-kernel.ts" <<'TS'
import { initWasm } from '@embedpdf/core-wasm/browser';
import { installHosts } from './hosts';

export const ready = initWasm().then(installHosts);
TS
  names=$(tr '\n' ' ' < "$V/dist/embedpdf.js" | grep -oE 'export ?\{[^}]*\}' | tail -1 | grep -oE '[A-Za-z_$][A-Za-z0-9_$]* ?[,}]' |
    tr -d ' ,}' | grep -v '^default$' | paste -sd,)
  [[ -n $names ]] || { echo "no named exports found in $V/dist/embedpdf.js"; exit 1; }
  cat > "$B/src/cu-i-entry.ts" <<TS
await (await import('./cu-i-kernel')).ready;
const door = await import('../../viewer/main/src/doors/snippet');

export default door.default;
export const { $names } = door;
TS
  cat > "$B/cu-i.config.ts" <<TS
import { defineConfig, mergeConfig } from 'vite';
import base from './vite.config';

export default mergeConfig(
  base,
  defineConfig({
    build: {
      outDir: '$OUT/dist-rust',
      emptyOutDir: true,
      lib: {
        entry: { embedpdf: 'src/cu-i-entry.ts' },
        formats: ['es'],
        fileName: (_format: string, entryName: string) => \`\${entryName}.js\`,
      },
    },
  }),
);
TS
  (cd "$B" && pnpm exec vite build -c cu-i.config.ts) > "$OUT/build.log" 2>&1
  e=$?; echo "build exit=$e"; [[ $e == 0 ]] || exit 1
fi
[[ -e $V/dist ]] && mv "$V/dist" "$SAVED"
cp -r "$OUT/dist-rust" "$V/dist"
(cd "$V" && pnpm exec vitest run --reporter=default --reporter=json --outputFile.json="$OUT/tests.json" "$@") > "$OUT/tests.log" 2>&1
e=$?; echo "tests exit=$e"
sed 's/\x1b\[[0-9;]*m//g' "$OUT/tests.log" | grep -E "Test Files|Tests  "
exit $e
