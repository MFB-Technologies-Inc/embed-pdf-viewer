#!/usr/bin/env bash
# CU-C3 (2026-12-14), new.
# usage: rust-homes.sh <checkout>  for each non-test, non-sync source file upstream's
# 00d5eaf190..5c27704b47 changed under packages/engine and packages/plugin, the Rust files under
# crates/ whose comments name it (by file name without extension), as "TS<TAB>Rust files".
W=$1
git -C $W diff --name-only 00d5eaf190..5c27704b47 -- packages/engine packages/plugin \
  | grep -vE '/test/|conformance/|/sync/|DocumentSync|\.test\.|runtime-src|generated|engine-runtime-build|index\.ts$|public\.ts$|shared\.ts$|runtime\.ts$' \
  | while read -r f; do
    b=$(basename "$f" .ts); d=$(basename "$(dirname "$f")")
    case $b in controller|contract|store|fields|sign|signatures|host-contract|validation-info) pat="$d/(src/)?([a-z-]+/)*$b\.ts|plugin/$(echo $f | cut -d/ -f3)/src/.*$b\.ts" ;; *) pat="\b$b(\.ts)?\b" ;; esac
    hits=$(grep -rlE "$pat" $W/crates --include=*.rs 2>/dev/null | sed "s|$W/||" | sort | head -6 | tr '\n' ' ')
    printf '%s\t%s\n' "$f" "${hits:-none}"
  done
