import re, os, subprocess, concurrent.futures as cf
from pathlib import Path
OBJ=Path('/home/ubuntu/k2c-build'); K=Path('/home/ubuntu/kernel2'); W=Path('/home/ubuntu/w18')
line=(OBJ/'lib/.bsearch_rust.o.cmd').read_text().splitlines()[0]
toks=line.split(':=',1)[1].split(); out=[]; i=0
while i<len(toks):
    x=toks[i]
    if x.startswith('--emit=') or x.endswith('.rs'): i+=1; continue
    out.append(x); i+=1
base=' '.join(out)
def comp(rel):
    rm=f'/tmp/c3_{os.getpid()}_{abs(hash(rel))%100000}.rmeta'
    cl=f"cd {OBJ} && export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/usr/bin:/bin && RUSTC_BOOTSTRAP=1 OBJTREE={OBJ} RUST_MODFILE={rel[:-len('_rust.rs')]} {base} --emit=metadata={rm} -o {rm} -A warnings {K/rel}"
    r=subprocess.run(['bash','-c',cl],capture_output=True,text=True,timeout=120)
    return r.returncode, r.stderr
MECH=('` is ambiguous','unknown key "author"','`__LOG_PREFIX`','reserved keyword','macro expansion ignores','null characters in C string')
def eligible(err): return any(m in err for m in MECH)
def fix(rel):
    p=K/rel; t=p.read_text(errors='replace')
    rc,err=comp(rel)
    if rc==0: return (rel,'ok','')
    if not eligible(err): return (rel,'fail',err.splitlines()[0][:160] if err else 'unknown')
    for _ in range(3):
        did=False
        names=sorted(set(re.findall(r'error\[E0659\]: `(\w+)` is ambiguous', err)))
        if names:
            lines=t.splitlines()
            for n in names:
                if re.search(r'^use kernel::bindings::'+re.escape(n)+r'\s*;', t, re.M): continue
                idx=0
                for i,l in enumerate(lines[:150]):
                    if re.match(r'^use .*;\s*$', l): idx=i+1
                lines.insert(idx,'use kernel::bindings::%s;'%n); t='\n'.join(lines); did=True
        if 'unknown key "author"' in err:
            t=re.sub(r'\bauthor\s*:','authors:',t); did=True
        if 'cannot find value `__LOG_PREFIX`' in err and '__LOG_PREFIX' not in t:
            m=re.search(r'\bname\s*:\s*"([^"]+)"',t); name=m.group(1) if m else Path(rel).stem
            ins=f'#[doc(hidden)]\npub const __LOG_PREFIX: &[u8] = b"{name}";\n'
            mm=re.search(r'module!\s*\{',t)
            if mm:
                depth=0;i2=mm.end()-1
                while i2<len(t):
                    if t[i2]=='{':depth+=1
                    elif t[i2]=='}':
                        depth-=1
                        if depth==0: break
                    i2+=1
                t=t[:i2+1]+'\n'+ins+t[i2+1:]
            else: t=ins+'\n'+t
            did=True
        if not did: break
        p.write_text(t)
        rc,err=comp(rel)
        if rc==0: return (rel,'ok','')
    return (rel,'fail',err.splitlines()[0][:160] if err else 'unknown')
res=W/'cap_results.tsv'
rows=[l.split('\t') for l in res.read_text().splitlines() if l.strip()]
fails=[(r[0],r[2] if len(r)>2 else '') for r in rows if len(r)>1 and r[1]=='fail']
sel=[f for f,e in fails if eligible(e)]
print('eligible',len(sel),'of',len(fails),flush=True)
rep={}
with cf.ThreadPoolExecutor(max_workers=8) as ex:
    for rec in ex.map(fix, sel): rep[rec[0]]=rec
seen={}
for r in rows:
    if len(r)>1 and r[1]=='fail' and r[0] in rep: seen[r[0]]=rep[r[0]]
    else: seen[r[0]]=tuple(r)
res.write_text('\n'.join('\t'.join(v) for v in seen.values())+'\n')
ok=sum(1 for v in seen.values() if v[1]=='ok')
print('ok_now',ok,'of',len(seen),flush=True)
