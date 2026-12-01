#!/usr/bin/env python3
"""CU-C9 (2026-11-30): maps the Swift coverage rows CU-C8 left pending to
their Swift symbols in Form.swift, by the row's export symbol. Edits the
manifest in place as text, so the rest of the file keeps its bytes, and
prints each row it maps. Exit 1 if a pending row has no Swift name here or a
name here matches no pending row.

    coverage-rows.py <swift-api-coverage.json>
"""
import json
import re
import sys

SWIFT = {
    'validate_values': 'validateValues', 'is_designing': 'isDesigning', 'layer_mode': 'layerMode',
    'can_assign': 'canAssign', 'purposes': 'purposes', 'assign': 'assign',
    'design_assignment': 'designAssignment', 'set_design_assignment': 'setDesignAssignment',
    'set_field_image': 'setFieldImage', 'prefill': 'prefill',
}
PATH = 'platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/Form.swift'
path = sys.argv[1]
text = open(path).read()
row = re.compile(
    r'("export": \{\n(\s*)"path": "crates/plugins/form/src/ffi\.rs",\n\s*"symbol": "([a-z_]+)"\n(\s*)\},\n)'
    r'(\s*)"pending": "CU-C9"\n')
seen = []

def mapped(m):
    export = m.group(3)
    if export not in SWIFT:
        return m.group(0)
    seen.append(export)
    inner, outer = m.group(2), m.group(5)
    return (m.group(1) + f'{outer}"swift": {{\n{inner}"path": "{PATH}",\n{inner}"symbol": "{SWIFT[export]}"\n{outer}}}\n')

text = row.sub(mapped, text)
json.loads(text)
open(path, 'w').write(text)
for export in seen:
    print(f'mapped {export} -> {SWIFT[export]}')
left = text.count('"pending": "CU-C9"')
print(f'{len(seen)} mapped, {left} still pending')
sys.exit(0 if left == 0 and sorted(seen) == sorted(SWIFT) else 1)
