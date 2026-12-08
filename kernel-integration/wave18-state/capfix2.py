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
    rm=f'/tmp/c2_{os.getpid()}_{abs(hash(rel))%100000}.rmeta'
    cl=f"cd {OBJ} && export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/usr/bin:/bin && RUSTC_BOOTSTRAP=1 OBJTREE={OBJ} RUST_MODFILE={rel[:-len('_rust.rs')]} {base} --emit=metadata={rm} -o {rm} -A warnings {K/rel}"
    r=subprocess.run(['bash','-c',cl],capture_output=True,text=True,timeout=300)
    return r.returncode, r.stderr
def fix(rel):
    p=K/rel; t=p.read_text(errors='replace'); changed=False
    for _ in range(2):
        rc,err=comp(rel)
        if rc==0: return (rel,'ok','')
        did=False
        if 'unknown key "author"' in err and re.search(r'\bauthor\s*:', t):
            t=re.sub(r'\bauthor\s*:', 'authors:', t); did=True
        if 'cannot find value `__LOG_PREFIX`' in err and '__LOG_PREFIX' not in t:
            m=re.search(r'\bname\s*:\s*"([^"]+)"', t)
            name=m.group(1) if m else Path(rel).stem
            ins=f'#[doc(hidden)]\npub const __LOG_PREFIX: &[u8] = b"{name}";\n'
            # place after module! block if present else before first use
            mm=re.search(r'module!\s*\{', t)
            if mm:
                depth=0; i=mm.end()-1
                while i < len(t):
                    if t[i]=='{': depth+=1
                    elif t[i]=='}':
                        depth-=1
                        if depth==0: break
                    i+=1
                t=t[:i+1]+'\n'+ins+t[i+1:]; did=True
            else:
                t=ins+'\n'+t; did=True
        if not did: break
        p.write_text(t); changed=True
    rc,err=comp(rel)
    if rc==0: return (rel,'ok','')
    errs=[l for l in err.splitlines() if l.startswith('error')]
    return (rel,'fail',(errs[0] if errs else 'unknown')[:160])
res=W/'cap_results.tsv'
rows=[l.split('\t') for l in res.read_text().splitlines() if l.strip()]
fails=[r[0] for r in rows if len(r)>1 and r[1]=='fail']
print('targets', len(fails), flush=True)
rep={}
with cf.ThreadPoolExecutor(max_workers=8) as ex:
    for rec in ex.map(fix, fails): rep[rec[0]]=rec
seen={}
for r in rows:
    if len(r)>1 and r[1]=='fail' and r[0] in rep: seen[r[0]]=rep[r[0]]
    else: seen[r[0]]=tuple(r)
res.write_text('\n'.join('\t'.join(v) for v in seen.values())+'\n')
ok=sum(1 for v in seen.values() if v[1]=='ok')
print('ok_now', ok, 'of', len(seen), flush=True)
