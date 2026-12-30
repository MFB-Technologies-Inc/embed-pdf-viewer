#!/usr/bin/env bash
# CU-C0 (2026-12-29): runs every check of the catch-up and prints a pass/fail table.
#
# usage: rows.sh <label> [row...]     run all rows, or only the named ones (rows.sh --list)
#        rows.sh --compare <label>    run nothing: compare the rows <label> has with BASE's, all of them
#   W=<checkout>    default: the checkout this script is in
#   T=<target dir>  default: /workspaces/target in /workspaces/embed-pdf-viewer. Any other checkout has
#                   to give its own (/workspaces/target-<track>), except for --list and --compare
#   BASE=<label>    also list, for the rows this run ran: the failures <label> doesn't have and the
#                   ones that went away, and each row and package that passes fewer tests or skips
#                   more. A run of all rows, and --compare, list the rows only <label> has as well
#   JOBS=<n>        cargo build jobs, default 6: more has run the linker out of memory
#   CARGO_PROFILE_DEV_DEBUG=<level>  default 0: set what the target folder was built with, or cargo
#                   builds everything again
#
# In the arm64 dev container, after .devcontainer/setup.py. Logs in /workspaces/logs/<label>/:
#   <row>.log          raw output, with - for / and : in the row's name
#   results.tsv        row, PASS or FAIL, exit code, seconds, counts, commit
#   failed.tsv         row, one line per failed test, type error or turbo task, by name
#   ts-packages.tsv    package, passed, failed, skipped (row packages-test)
#   head.txt           the commit, and what git status showed before and after
# A row named again replaces its lines in results.tsv and failed.tsv. A row that runs tests is red
# when none passed, whatever its exit code. Exits 1 if a row is red, and 2 if it can't run or compare.
set -uo pipefail

ENGINE_PKG=@embedpdf/tooling-engine-conformance
PLUGIN_PKG=@embedpdf/tooling-plugin-conformance
W=${W:-$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)}
W=$(realpath "$W") || exit 2
[[ $W == /workspaces/embed-pdf-viewer ]] && T=${T:-/workspaces/target}
cd "$W" || exit 2

ENGINE_JSON=tooling/engine-conformance/package.json
checks=$(jq -r '.scripts | keys[] | select(endswith(":check"))' "$ENGINE_JSON") ||
  { echo "rows.sh: jq can't read $W/$ENGINE_JSON" >&2; exit 2; }
[[ -n "$checks" ]] || { echo "rows.sh: no :check script in $W/$ENGINE_JSON" >&2; exit 2; }
mapfile -t ENGINE_CHECKS <<< "$checks"
ALL=(cargo-test cargo-fmt cargo-clippy plugin-conformance wire-contract
  vectors:check replay:check coverage:check rust-coverage:check audit:kernel test:harness plugin-typecheck)
for c in "${ENGINE_CHECKS[@]}"; do ALL+=("engine/$c"); done
ALL+=(engine-typecheck node-addon-build node-addon wasm-build core-wasm-test core-wasm-gc
  core-wasm-typecheck epdf-web packages-test packages-typecheck dotnet-parity)

if [[ "${1:-}" == --list ]]; then printf '%s\n' "${ALL[@]}"; exit 0; fi
LOGS=/workspaces/logs
COMPARE=0; [[ "${1:-}" == --compare ]] && { COMPARE=1; shift; }
LABEL=${1:?usage: rows.sh <label> [row...]}; shift
OUT=$LOGS/$LABEL
if [[ -n "${BASE:-}" || $COMPARE == 1 ]]; then
  for f in results.tsv failed.tsv; do
    [[ -f $LOGS/${BASE:?--compare needs BASE}/$f ]] || { echo "rows.sh: no baseline $LOGS/$BASE/$f" >&2; exit 2; }
  done
fi
FULL=0; ROWS=("$@")
if ((COMPARE)); then
  [[ -s $OUT/results.tsv ]] || { echo "rows.sh: no results in $OUT" >&2; exit 2; }
  FULL=1; mapfile -t ROWS < <(cut -f1 "$OUT/results.tsv")
elif ((${#ROWS[@]} == 0)); then
  FULL=1; ROWS=("${ALL[@]}")
fi

if ((!COMPARE)) && [[ -z "${T:-}" ]]; then
  echo "rows.sh: set T to the target folder of $W, for example /workspaces/target-<track>" >&2; exit 2
fi

run_row() {
  case $1 in
    cargo-test) cargo test --workspace --no-fail-fast ;;
    cargo-fmt) cargo fmt --all --check ;;
    cargo-clippy) cargo clippy --workspace --all-targets -- -D warnings ;;
    plugin-conformance) cargo test -p plugin-conformance --no-fail-fast ;;
    wire-contract) cargo test -p epdf-engine --test wire_contract ;;
    vectors:check | replay:check | coverage:check | rust-coverage:check | audit:kernel | test:harness)
      pnpm --fail-if-no-match --filter "$PLUGIN_PKG" run "$1" ;;
    plugin-typecheck) pnpm --fail-if-no-match --filter "$PLUGIN_PKG" run typecheck ;;
    engine/*) pnpm --fail-if-no-match --filter "$ENGINE_PKG" run "${1#engine/}" ;;
    engine-typecheck) pnpm --fail-if-no-match --filter "$ENGINE_PKG" run typecheck ;;
    node-addon-build) cargo build -p epdf-node --release ;;
    node-addon) EPDF_NODE_ADDON=$T/release/libepdf_node.so node crates/epdf-node/tests/addon.mjs ;;
    wasm-build) pnpm --fail-if-no-match --filter @embedpdf/core-wasm run build:wasm ;;
    # With EPDF_NODE_ADDON set, sync-mixed-peer.test.ts runs instead of skipping.
    # core-wasm-test and core-wasm-gc together are the package's test:wasm.
    core-wasm-test) EPDF_NODE_ADDON=$T/release/libepdf_node.so pnpm --fail-if-no-match --filter @embedpdf/core-wasm exec vitest run ;;
    core-wasm-gc) pnpm --fail-if-no-match --filter @embedpdf/core-wasm run test:gc ;;
    core-wasm-typecheck) pnpm --fail-if-no-match --filter @embedpdf/core-wasm run typecheck ;;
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
    /^([^ ]+:test: )? *Errors  +[0-9]+ error/ { gsub(/ +/, " "); sub(/^ /, ""); print }
    /^✖ / { n = $0; sub(/ \([0-9.]+ms\)$/, "", n); print n }
    /^ *Failed: +/ { sub(/^ *Failed: +/, ""); n = split($0, a, /, /); for (i = 1; i <= n; i++) print "task " a[i] }' | sort -u
}

# Rows that run tests: one that counts none passed is red.
TEST_ROWS=" cargo-test plugin-conformance wire-contract replay:check rust-coverage:check test:harness core-wasm-test core-wasm-gc epdf-web packages-test "

drop_row() { awk -F'\t' -v r="$2" '$1 != r' "$1" > "$1.new" && mv "$1.new" "$1"; }

run_rows() {
  local r log start e state found names n
  for r in "${ROWS[@]}"; do
    printf '%s\n' "${ALL[@]}" | grep -qxF -- "$r" || { echo "rows.sh: no row named $r" >&2; exit 2; }
  done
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
  export CARGO_PROFILE_DEV_DEBUG=${CARGO_PROFILE_DEV_DEBUG:-0}
  export CARGO_PROFILE_TEST_DEBUG=${CARGO_PROFILE_TEST_DEBUG:-$CARGO_PROFILE_DEV_DEBUG}

  { git rev-parse HEAD; date -u +%FT%TZ; echo "before:"; git status --short; } > "$OUT/head.txt"
  for r in "${ROWS[@]}"; do
    log=$OUT/${r//[\/:]/-}.log
    # Before the run, so that a run cut short leaves no old result behind.
    drop_row "$OUT/results.tsv" "$r"; drop_row "$OUT/failed.tsv" "$r"
    [[ $r == packages-test ]] && rm -f "$OUT/ts-packages.tsv"
    start=$SECONDS
    run_row "$r" > "$log" 2>&1; e=$?
    state=PASS; names=""; found=$(counts "$log")
    if ((e)); then
      state=FAIL
      names=$(failures "$log")
      # A script that stops on an error names no test: keep its first error line.
      [[ -n "$names" ]] || names=$(plain "$log" | grep -m1 -E '^ *([A-Za-z]*Error|error|fatal):? ' || echo "exit $e, no name in the log")
    fi
    if [[ "$TEST_ROWS" == *" $r "* && ! "$found" =~ ^[1-9][0-9]*\ passed ]]; then
      state=FAIL; names+=${names:+$'\n'}"no test passed"
    elif [[ $r == packages-typecheck && ! "$found" =~ \ [1-9][0-9]*\ total ]]; then
      state=FAIL; names+=${names:+$'\n'}"turbo ran no task"
    fi
    printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$r" $state $e $((SECONDS - start)) "$found" "$(git rev-parse --short=10 HEAD)" |
      tee -a "$OUT/results.tsv" >&2
    if [[ -n "$names" ]]; then
      while IFS= read -r n; do printf '%s\t%s\n' "$r" "$n"; done <<< "$names" >> "$OUT/failed.tsv"
    fi
    if [[ $r == packages-test ]]; then
      plain "$log" | awk '/^[^ ]+:test: +Tests  / { p = f = s = 0; n = $1; sub(/:test:$/, "", n)
        for (i = 2; i <= NF; i++) { if ($i ~ /^passed/) p = $(i-1); if ($i ~ /^failed/) f = $(i-1); if ($i ~ /^skipped/) s = $(i-1) }
        print n "\t" p "\t" f "\t" s }' | sort > "$OUT/ts-packages.tsv"
    fi
  done
  { echo "after:"; git status --short; } >> "$OUT/head.txt"
}

# name, passed, skipped of the rows this run ran that count tests, and of each package.
tallies() {
  only "$1/results.tsv" | awk -F'\t' '$5 ~ /^[0-9]+ passed/ { split($5, c, /[ ,]+/); print $1 "\t" c[1] "\t" c[5] }'
  printf '%s\n' "${ROWS[@]}" | grep -qx packages-test && [[ -f $1/ts-packages.tsv ]] &&
    awk -F'\t' '{ print "packages-test " $1 "\t" $2 "\t" $4 }' "$1/ts-packages.tsv"
}

# What ran in the baseline (first file) and runs less, or not at all, now (second file).
fewer() {
  awk -F'\t' 'side == "base" { p[$1] = $2; s[$1] = $3; order[++n] = $1; next }
    { seen[$1] = 1
      if ($1 in p && ($2 + 0 < p[$1] + 0 || $3 + 0 > s[$1] + 0))
        printf "%s: passed %d, was %d; skipped %d, was %d\n", $1, $2, p[$1], $3, s[$1] }
    END { for (i = 1; i <= n; i++) if (!(order[i] in seen)) printf "%s: no count, was %d passed\n", order[i], p[order[i]] }' \
    side=base <(tallies "$LOGS/$BASE") side=run <(tallies "$OUT")
}

((COMPARE)) || run_rows

echo; echo "== $LABEL at $(head -1 "$OUT/head.txt")"
{ printf 'ROW\tRESULT\tEXIT\tSECONDS\tCOUNTS\tCOMMIT\n'; for r in "${ROWS[@]}"; do awk -F'\t' -v r="$r" '$1 == r' "$OUT/results.tsv"; done; } | awk -F'\t' '{ printf "%-34s %-6s %4s %8s  %-10s  %s\n", $1, $2, $3, $4, $6, $5 }'
only() { for r in "${ROWS[@]}"; do awk -F'\t' -v r="$r" '$1 == r' "$1"; done | sort -u; }
if [[ -n "${BASE:-}" ]]; then
  echo; echo "== failures not in $BASE"; comm -23 <(only "$OUT/failed.tsv") <(only "$LOGS/$BASE/failed.tsv")
  echo "== failures of $BASE that are gone"; comm -13 <(only "$OUT/failed.tsv") <(only "$LOGS/$BASE/failed.tsv")
  echo "== fewer tests than $BASE"; fewer
  if ((FULL)); then
    echo "== rows only $BASE has"; comm -13 <(printf '%s\n' "${ROWS[@]}" | sort -u) <(cut -f1 "$LOGS/$BASE/results.tsv" | sort -u)
  fi
else
  echo; echo "== failures"; only "$OUT/failed.tsv"
fi
((COMPARE)) || { echo "== git status after the rows"; git status --short; }
# Not piped to grep -q: it stops reading at the first red row, and pipefail then hides that row.
red=$(only "$OUT/results.tsv" | awk -F'\t' '$2 == "FAIL"')
[[ -z "$red" ]]
