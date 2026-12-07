# CU-C3 (2026-11-30), new.
# CU-C3 (2026-12-01): copied from 2026-11-30 scripts/cu-c3/capability-gaps.py, BASE moved to 2011f746d.
# CU-C3 (2026-12-07): copied from 2026-12-01 scripts/cu-c3/capability-gaps.py, range moved to 7b7201308..00d5eaf190.
# capability-gaps.py [root]: for every plugin crate whose harness lists its capability members
# (crates/plugins/<id>/src/harness{.rs,/mod.rs}, `const MEMBERS`), the members of the TypeScript
# `*Capability` interfaces in packages/plugin/<id>/src/{contract,host-contract}.ts that the Rust list lacks.
# Listed one by one only when cda9e82a4's contract.ts did not have it (new upstream), with the
# files under packages/framework and packages/viewer that call it (`.name(`) at HEAD; members
# missing already at cda9e82a4 are only counted (other harness lists, nested capabilities).
import os, re, subprocess, sys
root = sys.argv[1] if len(sys.argv) > 1 else '/workspaces/wt/CU-C2'
BASE = '7b7201308'
def ts_members(text):
    out = set()
    for m in re.finditer(r'^export interface (\w*Capability)\b[^{]*\{(.*?)^\}', text, re.M | re.S):
        for mm in re.finditer(r'^  (?:readonly )?([a-zA-Z_]\w*)\??\s*(?:\(|:|<)', m.group(2), re.M):
            out.add(mm.group(1))
    return out
def git_show(rev, path):
    try: return subprocess.check_output(['git', '-C', root, 'show', f'{rev}:{path}'], stderr=subprocess.DEVNULL).decode()
    except subprocess.CalledProcessError: return ''
callers_cache = {}
def callers(name):
    if name not in callers_cache:
        r = subprocess.run(['git', '-C', root, 'grep', '-l', '-E', rf'\.{name}\(', '--', 'packages/framework', 'packages/viewer'], capture_output=True, text=True)
        callers_cache[name] = [l for l in r.stdout.split() if '/test/' not in l and not l.endswith('.test.ts')]
    return callers_cache[name]
for crate in sorted(os.listdir(f'{root}/crates/plugins')):
    hs = [p for p in (f'{root}/crates/plugins/{crate}/src/harness/mod.rs', f'{root}/crates/plugins/{crate}/src/harness.rs') if os.path.exists(p)]
    contracts = [f'packages/plugin/{crate}/src/{n}.ts' for n in ('contract', 'host-contract')]
    if not hs or not os.path.exists(f'{root}/{contracts[0]}'): continue
    m = re.search(r'const MEMBERS: &\[&str\] = &\[(.*?)\];', open(hs[0]).read(), re.S)
    if not m: continue
    rust = set(re.findall(r'"([^"]+)"', m.group(1)))
    now = set().union(*(ts_members(open(f'{root}/{c}').read()) for c in contracts if os.path.exists(f'{root}/{c}')))
    old = set().union(*(ts_members(git_show(BASE, c)) for c in contracts))
    missing = sorted(now - rust); new = [n for n in missing if n not in old]
    print(f'## {crate}: TS {len(now)} members, Rust {len(rust)}; missing in Rust: {len(new)} new, {len(missing) - len(new)} already missing at {BASE}')
    for n in new:
        c = callers(n)
        print(f'- {n}' + (f' (called by {", ".join(c)})' if c else ''))
