#!/usr/bin/env bash
# CU-C0 (2026-12-29): runs every check of the catch-up and prints a pass/fail table.
#
# usage: rows.sh <label> [row...]     run all rows, or only the named ones (rows.sh --list)
#   W=<checkout>    default: the checkout this script is in
#   T=<target dir>  default: /workspaces/target (a parallel worktree uses /workspaces/target-<track>)
#   BASE=<label>    also list the failures that <label> doesn't have, and the ones that went away
#                   (only for the rows this run ran)
#   JOBS=<n>        cargo build jobs, default 6: more has run the linker out of memory
#
# In the arm64 dev container, after .devcontainer/setup.py. Logs in /workspaces/logs/<label>/:
#   <row>.log          raw output, with - for / and : in the row's name
#   results.tsv        row, PASS or FAIL, exit code, seconds, counts
#   failed.tsv         row, one line per failed test, type error or turbo task, by name
#   ts-packages.tsv    package, passed, failed, skipped (row packages-test)
#   head.txt           the commit, and what git status showed before and after
# A row named again replaces its lines in results.tsv and failed.tsv. Exits 1 if a row is red.
set -uo pipefail

ENGINE_PKG=@embedpdf/tooling-engine-conformance
PLUGIN_PKG=@embedpdf/tooling-plugin-conformance
W=${W:-$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)}
T=${T:-/workspaces/target}
cd "$W" || exit 2

mapfile -t ENGINE_CHECKS < <(jq -r '.scripts | keys[] | select(endswith(":check"))' tooling/engine-conformance/package.json)
ALL=(cargo-test cargo-fmt cargo-clippy plugin-conformance wire-contract
  vectors:check replay:check coverage:check rust-coverage:check audit:kernel test:harness plugin-typecheck)
for c in "${ENGINE_CHECKS[@]}"; do ALL+=("engine/$c"); done
ALL+=(engine-typecheck node-addon-build node-addon wasm-build core-wasm-test core-wasm-gc
  core-wasm-typecheck epdf-web packages-test packages-typecheck dotnet-parity)

if [[ "${1:-}" == --list ]]; then printf '%s\n' "${ALL[@]}"; exit 0; fi
LABEL=${1:?usage: rows.sh <label> [row...]}; shift
ROWS=("$@"); ((${#ROWS[@]})) || ROWS=("${ALL[@]}")
for r in "${ROWS[@]}"; do
  printf '%s\n' "${ALL[@]}" | grep -qxF -- "$r" || { echo "rows.sh: no row named $r" >&2; exit 2; }
done

LOGS=/workspaces/logs
OUT=$LOGS/$LABEL
mkdir -p "$OUT" "$T"
touch "$OUT/results.tsv" "$OUT/failed.tsv"

# crates/epdf-web/scripts/build.sh reads <checkout>/target whatever CARGO_TARGET_DIR says.
if [[ -e target && ! -L target ]]; then echo "rows.sh: $W/target is a real folder, move it away" >&2; exit 2; fi
ln -sfn "$T" target

ARCH=linux-$(node -p process.arch)
export PATH="$HOME/.cargo/bin:$PATH" CI=true NPM_TOKEN="" TZ=UTC
export PDF_RUNTIME_LIB_DIR=$W/packages/engine/runtime/build/libpdfium
export LD_LIBRARY_PATH=$PDF_RUNTIME_LIB_DIR/$ARCH/lib
export CARGO_TARGET_DIR=$T CARGO_BUILD_JOBS=${JOBS:-6} CARGO_INCREMENTAL=0
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0

run_row() {
  case $1 in
    cargo-test) cargo test --workspace --no-fail-fast ;;
    cargo-fmt) cargo fmt --all --check ;;
    cargo-clippy) cargo clippy --workspace --all-targets -- -D warnings ;;
    plugin-conformance) cargo test -p plugin-conformance --no-fail-fast ;;
    wire-contract) cargo test -p epdf-engine --test wire_contract ;;
    vectors:check | replay:check | coverage:check | rust-coverage:check | audit:kernel | test:harness)
      pnpm --filter "$PLUGIN_PKG" run "$1" ;;
    plugin-typecheck) pnpm --filter "$PLUGIN_PKG" run typecheck ;;
    engine/*) pnpm --filter "$ENGINE_PKG" run "${1#engine/}" ;;
    engine-typecheck) pnpm --filter "$ENGINE_PKG" run typecheck ;;
    node-addon-build) cargo build -p epdf-node --release ;;
    node-addon) EPDF_NODE_ADDON=$T/release/libepdf_node.so node crates/epdf-node/tests/addon.mjs ;;
    wasm-build) pnpm --filter @embedpdf/core-wasm run build:wasm ;;
    # With EPDF_NODE_ADDON set, sync-mixed-peer.test.ts runs instead of skipping.
    # core-wasm-test and core-wasm-gc together are the package's test:wasm.
    core-wasm-test) EPDF_NODE_ADDON=$T/release/libepdf_node.so pnpm --filter @embedpdf/core-wasm exec vitest run ;;
    core-wasm-gc) pnpm --filter @embedpdf/core-wasm run test:gc ;;
    core-wasm-typecheck) pnpm --filter @embedpdf/core-wasm run typecheck ;;
    # --test '*': the lib target says "no tests to run!" and exits non-zero on every branch.
    epdf-web) CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner \
      cargo test -p epdf-web --target wasm32-unknown-unknown --no-fail-fast --test '*' ;;
    packages-test) pnpm exec turbo run test --force --continue --concurrency=6 --filter='./packages/**' ;;
    packages-typecheck) pnpm exec turbo run typecheck --continue --concurrency=6 --filter='./packages/**' ;;
    # --out: the default writes over the committed records.
    dotnet-parity) node tooling/dotnet-parity/run.mjs --manifest tooling/dotnet-parity/manifest.json \
      --out "$OUT/dotnet-parity-records" ;;
  esac
}

plain() { sed 's/\x1b\[[0-9;]*m//g' "$1"; }

# One line of counts from a row's log: cargo's, vitest's or node:test's totals.
counts() {
  plain "$1" | awk '
    /^test result:/ { bins++; p += $4; f += $6; s += $8 }
    /^([^ ]+:test: )? *Tests  / { suites++
      for (i = 2; i <= NF; i++) { if ($i ~ /^passed/) p += $(i-1); if ($i ~ /^failed/) f += $(i-1); if ($i ~ /^skipped/) s += $(i-1) } }
    /^(ℹ|#) pass [0-9]+$/ { suites++; p += $3 }
    /^(ℹ|#) fail [0-9]+$/ { f += $3 }
    /^(ℹ|#) skipped [0-9]+$/ { s += $3 }
    /^ *Tasks: / { sub(/^ */, ""); tasks = $0 }
    END { if (bins + suites) printf "%d passed, %d failed, %d skipped in %d %s", p, f, s, bins + suites, bins ? "binaries" : "suites"
          if (tasks != "") printf "%s%s", (bins + suites ? "; " : ""), tasks }'
}

# The names of what failed, without times, build hashes or line numbers, so that two runs compare.
failures() {
  plain "$1" | awk '
    /^ +Running / { bin = $0; sub(/^ +Running /, "", bin); sub(/ \(.*/, "", bin); sub(/^unittests /, "", bin)
                    dep = $0; sub(/.*\/deps\//, "", dep); sub(/-[0-9a-f]+(\.wasm)?\)$/, "", dep); bin = dep " " bin }
    /^ +Doc-tests / { bin = "doc-tests " $2 }
    /^test .* (\.\.\.|\.\.\. )?(FAILED|FAIL)$/ { n = $0; sub(/^test /, "", n); sub(/ \.\.\. FAIL(ED)?$/, "", n); print bin " :: " n }
    /^error(\[E[0-9]+\])?: / { print }
    /(^|: +)FAIL +/ { sub(/ +FAIL +/, " FAIL "); print }
    /error TS[0-9]+:/ { sub(/\([0-9]+,[0-9]+\)/, ""); print }
    / is stale: / { print }
    /^✖ / { n = $0; sub(/ \([0-9.]+ms\)$/, "", n); print n }
    /^ *Failed: +/ { sub(/^ *Failed: +/, ""); n = split($0, a, /, /); for (i = 1; i <= n; i++) print "task " a[i] }' | sort -u
}

drop_row() { awk -F'\t' -v r="$2" '$1 != r' "$1" > "$1.new" && mv "$1.new" "$1"; }

{ git rev-parse HEAD; date -u +%FT%TZ; echo "before:"; git status --short; } > "$OUT/head.txt"
for r in "${ROWS[@]}"; do
  log=$OUT/${r//[\/:]/-}.log
  start=$SECONDS
  run_row "$r" > "$log" 2>&1; e=$?
  state=PASS; ((e)) && state=FAIL
  drop_row "$OUT/results.tsv" "$r"; drop_row "$OUT/failed.tsv" "$r"
  printf '%s\t%s\t%s\t%s\t%s\n' "$r" $state $e $((SECONDS - start)) "$(counts "$log")" | tee -a "$OUT/results.tsv" >&2
  if ((e)); then
    names=$(failures "$log")
    # A script that stops on an error names no test: keep its first error line.
    [[ -n "$names" ]] || names=$(plain "$log" | grep -m1 -E '^ *([A-Za-z]*Error|error|fatal):? ' || echo "exit $e, no name in the log")
    while IFS= read -r n; do printf '%s\t%s\n' "$r" "$n"; done <<< "$names" >> "$OUT/failed.tsv"
  fi
  if [[ $r == packages-test ]]; then
    plain "$log" | awk '/^[^ ]+:test: +Tests  / { p = f = s = 0; n = $1; sub(/:test:$/, "", n)
      for (i = 2; i <= NF; i++) { if ($i ~ /^passed/) p = $(i-1); if ($i ~ /^failed/) f = $(i-1); if ($i ~ /^skipped/) s = $(i-1) }
      print n "\t" p "\t" f "\t" s }' | sort > "$OUT/ts-packages.tsv"
  fi
done
{ echo "after:"; git status --short; } >> "$OUT/head.txt"

echo; echo "== $LABEL at $(head -1 "$OUT/head.txt")"
{ printf 'ROW\tRESULT\tEXIT\tSECONDS\tCOUNTS\n'; for r in "${ROWS[@]}"; do awk -F'\t' -v r="$r" '$1 == r' "$OUT/results.tsv"; done; } | awk -F'\t' '{ printf "%-34s %-6s %4s %8s  %s\n", $1, $2, $3, $4, $5 }'
only() { for r in "${ROWS[@]}"; do awk -F'\t' -v r="$r" '$1 == r' "$1"; done | sort -u; }
if [[ -n "${BASE:-}" ]]; then
  [[ -f $LOGS/$BASE/failed.tsv ]] || { echo "rows.sh: no baseline $LOGS/$BASE/failed.tsv" >&2; exit 2; }
  echo; echo "== failures not in $BASE"; comm -23 <(only "$OUT/failed.tsv") <(only "$LOGS/$BASE/failed.tsv")
  echo "== failures of $BASE that are gone"; comm -13 <(only "$OUT/failed.tsv") <(only "$LOGS/$BASE/failed.tsv")
else
  echo; echo "== failures"; only "$OUT/failed.tsv"
fi
echo "== git status after the rows"; git status --short
for r in "${ROWS[@]}"; do awk -F'\t' -v r="$r" '$1 == r && $2 == "FAIL"' "$OUT/results.tsv"; done | grep -q . && exit 1
exit 0
