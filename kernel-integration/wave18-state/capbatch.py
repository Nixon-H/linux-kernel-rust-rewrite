import re, subprocess, os, sys, json, concurrent.futures as cf
from pathlib import Path
OBJ=Path('/home/ubuntu/k2c-build'); K=Path('/home/ubuntu/kernel2'); W=Path('/home/ubuntu/w18')
line=(OBJ/'lib/.bsearch_rust.o.cmd').read_text().splitlines()[0]
cmd=line.split(':=',1)[1].strip()
m=re.match(r'(?P<env>(?:\w+=\S+\s+)*)(?P<cmd>.*)$', cmd)
toks=m.group('cmd').split(); out=[]; i=0
while i<len(toks):
    t=toks[i]
    if t.startswith('--emit=') or t.endswith('.rs'): i+=1; continue
    out.append(t); i+=1
base=' '.join(out)
res=W/'cap_results.tsv'
done=set(l.split('\t',1)[0] for l in res.read_text().splitlines() if l.strip()) if res.is_file() else set()
listf=W/'cap_targets.txt'
pool=[l.strip() for l in listf.read_text().splitlines() if l.strip()] if listf.is_file() else [str(p.relative_to(K)) for p in K.rglob('*_rust.rs')]
files=[r for r in pool if r not in done and (K/r).is_file()]
print('todo', len(files), 'done', len(done), flush=True)
def check(rel):
    rm=f'/tmp/cap_{os.getpid()}_{abs(hash(rel))%100000}.rmeta'
    cl=f"cd {OBJ} && export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/usr/bin:/bin && RUSTC_BOOTSTRAP=1 OBJTREE={OBJ} RUST_MODFILE={rel[:-len('_rust.rs')]} {base} --emit=metadata={rm} -o {rm} -A warnings {K/rel}"
    try: r=subprocess.run(['bash','-c',cl],capture_output=True,text=True,timeout=300)
    except subprocess.TimeoutExpired: return (rel,'timeout','')
    if r.returncode==0: return (rel,'ok','')
    errs=[l for l in r.stderr.splitlines() if l.startswith('error')]
    return (rel,'fail',(errs[0] if errs else (r.stderr.splitlines()[-1] if r.stderr.splitlines() else 'unknown'))[:160])
with cf.ThreadPoolExecutor(max_workers=10) as ex, open(res,'a') as f:
    for rec in ex.map(check, files):
        f.write('\t'.join(rec)+'\n'); f.flush()
print('batch done', flush=True)
