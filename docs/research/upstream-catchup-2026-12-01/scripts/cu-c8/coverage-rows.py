#!/usr/bin/env python3
"""CU-C8 (2026-12-01), from ../../../upstream-catchup-2026-11-30/scripts/cu-c9/coverage-rows.py.
Maps the four Swift coverage rows CU-C7 left pending CU-C8 (CU-C7-D6) to their
Swift symbols, by the row's export path and symbol. Edits the manifest in
place as text, so the rest of the file keeps its bytes, and prints each row it
maps. Exit 1 if a pending row has no Swift name here or a name here matches no
pending row.

    coverage-rows.py <swift-api-coverage.json>
"""
import json
import re
import sys

PLUGINS = 'platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins'
SWIFT = {
    ('crates/plugins/form/src/ffi.rs', 'repeat'): (f'{PLUGINS}/Form.swift', 'repeat'),
    ('crates/plugins/form/src/ffi.rs', 'can_repeat'): (f'{PLUGINS}/Form.swift', 'canRepeat'),
    ('crates/plugins/signature/src/ffi/mod.rs', 'finish'): (f'{PLUGINS}/Signature.swift', 'finish'),
    ('crates/plugins/signature/src/ffi/mod.rs', 'can_finish'): (f'{PLUGINS}/Signature.swift', 'canFinish'),
}
path = sys.argv[1]
text = open(path).read()
row = re.compile(
    r'("export": \{\n(\s*)"path": "([^"]+)",\n\s*"symbol": "([a-z_]+)"\n(\s*)\},\n)'
    r'(\s*)"pending": "CU-C8"\n')
seen = []

def mapped(m):
    export = (m.group(3), m.group(4))
    if export not in SWIFT:
        return m.group(0)
    seen.append(export)
    inner, outer = m.group(2), m.group(6)
    file, symbol = SWIFT[export]
    return (m.group(1) + f'{outer}"swift": {{\n{inner}"path": "{file}",\n{inner}"symbol": "{symbol}"\n{outer}}}\n')

text = row.sub(mapped, text)
json.loads(text)
open(path, 'w').write(text)
for export in seen:
    print(f'mapped {export[0]}::{export[1]} -> {SWIFT[export][1]}')
left = text.count('"pending": "CU-C8"')
print(f'{len(seen)} mapped, {left} still pending')
sys.exit(0 if left == 0 and sorted(seen) == sorted(SWIFT) else 1)
