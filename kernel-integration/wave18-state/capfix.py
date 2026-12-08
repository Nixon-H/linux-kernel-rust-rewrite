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
def compile_file(rel):
    rm=f'/tmp/cf_{os.getpid()}_{abs(hash(rel))%100000}.rmeta'
    cl=f"cd {OBJ} && export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/usr/bin:/bin && RUSTC_BOOTSTRAP=1 OBJTREE={OBJ} RUST_MODFILE={rel[:-len('_rust.rs')]} {base} --emit=metadata={rm} -o {rm} -A warnings {K/rel}"
    r=subprocess.run(['bash','-c',cl],capture_output=True,text=True,timeout=300)
    return r.returncode, r.stderr
def fix(rel):
    p=K/rel
    for _ in range(3):
        rc,err=compile_file(rel)
        if rc==0: return (rel,'ok','')
        names=sorted(set(re.findall(r'error\[E0659\]: `(\w+)` is ambiguous', err)))
        if not names: 
            errs=[l for l in err.splitlines() if l.startswith('error')]
            return (rel,'fail',(errs[0] if errs else 'unknown')[:160])
        t=p.read_text(errors='replace')
        lines=t.splitlines()
        for n in names:
            if re.search(r'^use kernel::bindings::'+re.escape(n)+r'\s*;', t, re.M): continue
            # choose binding or prelude based on availability
            imp='use kernel::bindings::%s;'%n
            idx=0
            for i,l in enumerate(lines[:120]):
                if re.match(r'^use .*;\s*$', l): idx=i+1
            lines.insert(idx, imp); t='\n'.join(lines); lines=t.splitlines()
        p.write_text('\n'.join(lines)+'\n')
    return (rel,'fail','ambiguity unresolved')
res=W/'cap_results.tsv'
rows=[l.split('\t') for l in res.read_text().splitlines() if l.strip()]
fails=[r[0] for r in rows if len(r)>1 and r[1]=='fail']
print('fixing', len(fails), flush=True)
rep={}
with cf.ThreadPoolExecutor(max_workers=8) as ex:
    for rec in ex.map(fix, fails): rep[rec[0]]=rec
new=[]
for r in rows:
    if len(r)>1 and r[1]=='fail' and r[0] in rep:
        new.append(rep[r[0]])
    else:
        new.append(tuple(r))
res.write_text('\n'.join('\t'.join(r) for r in new)+'\n')
ok=sum(1 for r in new if len(r)>1 and r[1]=='ok')
print('total ok now', ok, 'of', len(new), flush=True)
