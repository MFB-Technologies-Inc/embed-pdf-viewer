import json, subprocess, sys
root='/workspaces/embed-pdf-viewer'; snap='/workspaces/logs/CU-C2/cmp/1/'
files=[l[3:].strip() for l in open('/workspaces/logs/CU-C2/regen-1/status.txt')]
def load(data, zst):
    if zst: data=subprocess.run(['node','-e','process.stdout.write(require("zlib").zstdDecompressSync(require("fs").readFileSync(0)))'],input=data,capture_output=True,check=True).stdout
    return json.loads(data)
def cases(doc):
    if isinstance(doc,dict):
        for k in ('cases','vectors','traces','entries'):
            if isinstance(doc.get(k),list): return doc[k], k
    if isinstance(doc,list): return doc,''
    return None,''
def firstpath(a,b,p=''):
    if type(a)!=type(b): return p,a,b
    if isinstance(a,dict):
        for k in list(a)+[k for k in b if k not in a]:
            if a.get(k,'<absent>')!=b.get(k,'<absent>'): return firstpath(a.get(k,'<absent>'),b.get(k,'<absent>'),p+'.'+k)
    if isinstance(a,list):
        if len(a)!=len(b):
            for i in range(min(len(a),len(b))):
                if a[i]!=b[i]: return firstpath(a[i],b[i],f'{p}[{i}]')
            return p+f' (length {len(a)} -> {len(b)})',None,None
        for i in range(len(a)):
            if a[i]!=b[i]: return firstpath(a[i],b[i],f'{p}[{i}]')
    return p,a,b
def short(v): s=json.dumps(v); return s if len(s)<90 else s[:87]+'...'
for f in files:
    z=f.endswith('.zst')
    old=load(subprocess.run(['git','-C',root,'show','HEAD:'+f],capture_output=True,check=True).stdout,z)
    new=load(open(snap+f,'rb').read(),z)
    oc,k=cases(old); nc,_=cases(new)
    if oc is None:
        p,a,b=firstpath(old,new); print(f'{f}: {p}: {short(a)} -> {short(b)}'); continue
    on={c.get('name',c.get('id',i)) if isinstance(c,dict) else i:c for i,c in enumerate(oc)}
    nn={c.get('name',c.get('id',i)) if isinstance(c,dict) else i:c for i,c in enumerate(nc)}
    diff=[n for n in nn if on.get(n)!=nn[n]]+[n for n in on if n not in nn]
    added=[n for n in nn if n not in on]; removed=[n for n in on if n not in nn]
    if not diff:
        p,a,b=firstpath(old,new); print(f'{f}: cases equal; top {p}: {short(a)} -> {short(b)}'); continue
    n0=diff[0]
    if n0 in on and n0 in nn:
        p,a,b=firstpath(on[n0],nn[n0]); det=f'{p}: {short(a)} -> {short(b)}'
    else: det='added' if n0 in nn else 'removed'
    # classify: count diffs where the only change is policyVersion
    def norm(x):
        if isinstance(x,dict): return {k:(8 if k=='policyVersion' and v==6 else norm(v)) for k,v in x.items()}
        if isinstance(x,list): return [norm(v) for v in x]
        return x
    other=[n for n in diff if n in on and n in nn and norm(on[n])!=nn[n]]
    det2=''
    if other:
        p,a,b=firstpath(norm(on[other[0]]),nn[other[0]]); det2=f'; beyond policyVersion: {len(other)} cases, first {other[0]!r} {p}: {short(a)} -> {short(b)}'
    else: det2='; policyVersion 6->8 only' if not added and not removed else ''
    print(f'{f}: {len(diff)} of {len(nn)} cases differ (+{len(added)} -{len(removed)}); first {n0!r} {det}{det2}')
