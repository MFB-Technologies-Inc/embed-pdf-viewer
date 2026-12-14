# CU-C3 (2026-12-14), new.
# rust-pass.py <new-tests.tsv> [root]: for each row of new-tests.py's TSV, whether any Rust source
# under crates/ or any file under tooling/*/src and tooling/*/vectors names the test's own title
# (the part after the last " > ", `${...}` and `%s` parts cut out, longest literal piece searched).
# Prints the rows with a hit and a count line; a row without one has no Rust pass by name.
import os, re, sys
tsv, root = sys.argv[1], (sys.argv[2] if len(sys.argv) > 2 else '/workspaces/wt/CU-C2')
texts = []
for base in ['crates', 'tooling']:
    for d, dirs, fs in os.walk(os.path.join(root, base)):
        dirs[:] = [x for x in dirs if x not in ('node_modules', 'target', 'dist', '.git')]
        if base == 'tooling' and not re.search(r'tooling/[^/]+/(src|vectors)', d): continue
        for f in fs:
            if f.endswith(('.rs', '.ts', '.json')):
                try: texts.append(open(os.path.join(d, f), errors='replace').read())
                except OSError: pass
blob = '\n'.join(texts)
hits = 0; rows = 0
for line in open(tsv):
    if not line.strip(): continue
    rows += 1
    title = line.rstrip('\n').split('\t')[3].split(' > ')[-1]
    piece = max(re.split(r'\$\{[^}]*\}|%[sdj]', title), key=len).strip()
    if len(piece) >= 12 and piece in blob:
        hits += 1; print('HIT\t' + line.rstrip('\n'))
print(f'# {rows} rows, {hits} named in crates/ or tooling src/vectors')
