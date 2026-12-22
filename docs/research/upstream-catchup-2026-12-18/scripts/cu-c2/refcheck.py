import re, subprocess, sys
maps = {
 'map-core.md': '707d4d9c9c', 'map-kernel.md': '707d4d9c9c', 'map-wrappers.md': '707d4d9c9c',
 'map-engine.md': '707d4d9c9c', 'map-runtime.md': '01b647558e',
 'map-signature-engine.md': '01b647558e', 'map-signature-plugins.md': '01b647558e',
}
D = 'docs/superpowers/plans/2026-12-18-upstream-catchup/'
pat = re.compile(r'(?:F:|W:)?((?:crates|platforms|packages/core-wasm|tooling|scripts|docs/conventions)/[A-Za-z0-9_./-]+\.[a-z]+):(\d+)(?:-(\d+))?')
def show(rev, path):
    r = subprocess.run(['git','show',f'{rev}:{path}'],capture_output=True,text=True)
    return r.stdout.splitlines() if r.returncode==0 else None
for m, base in maps.items():
    text = open(D+m).read()
    refs = []
    seen=set()
    for mm in pat.finditer(text):
        k=(mm.group(1),mm.group(2),mm.group(3))
        if k in seen: continue
        seen.add(k); refs.append(k)
    n=len(refs)
    pick=[refs[int(i*n/5)] for i in range(5)] if n>=5 else refs
    print(f'== {m} (base {base}, {n} fork refs with lines)')
    for path,a,b in pick:
        a=int(a); b=int(b) if b else a
        old=show(base,path); new=show('HEAD',path)
        if old is None: print(f'  {path}:{a}-{b}  not at base'); continue
        if new is None: print(f'  {path}:{a}-{b}  MISSING at HEAD'); continue
        o=old[a-1:b]; nw=new[a-1:b]
        if o==nw: st='holds'
        else:
            # find where the old block moved
            loc=None
            for i in range(len(new)-len(o)+1):
                if new[i:i+len(o)]==o: loc=i+1;break
            st=f'DRIFT, now at {loc}-{loc+len(o)-1}' if loc else 'DRIFT, text changed'
        print(f'  {path}:{a}' + (f'-{b}' if b!=a else '') + f'  {st}   [{(o[0].strip()[:70] if o else "")}]')
