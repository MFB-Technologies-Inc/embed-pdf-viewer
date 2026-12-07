#!/usr/bin/env bash
# CU-C3 (2026-11-30), new. i18n-strings.sh <checkout>: per language, the keys of
# CU-C3 (2026-12-01): copied from 2026-11-30 scripts/cu-c3/i18n-strings.sh.
# CU-C3 (2026-12-07): copied from 2026-12-01 scripts/cu-c3/i18n-strings.sh.
# packages/plugin/i18n/src/strings/<code>.ts (printed as JSON under tsx) against
# crates/plugins/i18n/src/strings/<code>.json, flattened to dotted paths: how many the Rust JSON
# lacks, has extra, or holds with another text. Lists the missing keys of `en`.
set -uo pipefail
W=$1; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
cd "$W/tooling/plugin-conformance" || exit 2
for c in en de es fr ja nl sv zh-cn; do
  node --import=tsx -e "import('../../packages/plugin/i18n/src/strings/$c.ts').then(m=>{const o=Object.values(m).find(v=>v&&typeof v==='object');process.stdout.write(JSON.stringify(o))})" > "$T/$c.json"
  python3 - "$c" "$T/$c.json" "$W/crates/plugins/i18n/src/strings/$c.json" <<'PY'
import json, sys
code, ts, rs = sys.argv[1:]
def flat(d, p=''):
    r = {}
    for k, v in d.items(): r.update(flat(v, p + k + '.') if isinstance(v, dict) else {p + k: v})
    return r
a, b = flat(json.load(open(ts))), flat(json.load(open(rs)))
print(f'{code}: ts {len(a)} rust {len(b)} missing {len(set(a) - set(b))} extra {len(set(b) - set(a))} changed {sum(1 for k in set(a) & set(b) if a[k] != b[k])}')
if code == 'en': print('  missing in Rust:', ' '.join(sorted(set(a) - set(b))))
PY
done
