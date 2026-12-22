import subprocess,sys
def show(repo,rev,path):
    r=subprocess.run(['git','-C',repo,'show',f'{rev}:{path}'],capture_output=True,text=True)
    return r.stdout.splitlines() if r.returncode==0 else None
V='/workspaces/embed-pdf-viewer'; R='/workspaces/runtime'
checks=[
 ('map-core.md',V,'707d4d9c9c','HEAD','crates/epdf-engine/src/sync/answer.rs',79,90),
 ('map-core.md',V,'707d4d9c9c','HEAD','crates/epdf-engine/src/sync/codec.rs',243,248),
 ('map-core.md',V,'707d4d9c9c','HEAD','crates/epdf-engine/src/sync/plan.rs',129,131),
 ('map-core.md',V,'707d4d9c9c','HEAD','crates/epdf-engine/src/features/sync/write_plan.rs',387,419),
 ('map-core.md',V,'707d4d9c9c','HEAD','crates/epdf-engine/src/error.rs',241,246),
 ('map-wrappers.md',V,'707d4d9c9c','HEAD','docs/research/upstream-catchup-2026-12-14/scripts/cu-c8/wasm.sh',20,33),
 ('map-runtime.md',R,'97f36fbb2','e7735d392','scripts/embedpdf-runtime/apply-patches.sh',84,87),
 ('map-runtime.md',R,'97f36fbb2','e7735d392','scripts/embedpdf-runtime/target-args.sh',168,176),
]
for m,repo,base,head,path,a,b in checks:
    o=show(repo,base,path); n=show(repo,head,path)
    if o is None: print(m,path,'not at base');continue
    if n is None: print(m,path,'MISSING at head');continue
    ob=o[a-1:b]
    if ob==n[a-1:b]: st='holds'
    else:
        loc=next((i+1 for i in range(len(n)-len(ob)+1) if n[i:i+len(ob)]==ob),None)
        st=f'DRIFT, now at {loc}-{loc+len(ob)-1}' if loc else 'DRIFT, text changed'
    print(m,f'{path}:{a}-{b}',st,'[',(ob[0].strip()[:70] if ob else ''),']')
