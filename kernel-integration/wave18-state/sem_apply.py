import json, re, os, subprocess, shutil, sys
from pathlib import Path
outdir=Path(sys.argv[1]); K=Path('/home/ubuntu/kernel2'); OBJ=Path('/home/ubuntu/k2c-build'); W=Path('/home/ubuntu/w18')
man=json.loads((outdir/'manifest.json').read_text())
name2={j['name']:re.search(r'^FILE: (\S+)',j['prompt'],re.M).group(1) for j in man if re.search(r'^FILE: (\S+)',j['prompt'],re.M)}
line=(OBJ/'lib/.bsearch_rust.o.cmd').read_text().splitlines()[0]
toks=line.split(':=',1)[1].split(); base=[]
i=0
while i<len(toks):
    x=toks[i]
    if x.startswith('--emit=') or x.endswith('.rs'): i+=1; continue
    base.append(x); i+=1
base=' '.join(base)
def comp(rel):
    rm=f'/tmp/sa_{os.getpid()}.rmeta'
    cl=f"cd {OBJ} && export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/usr/bin:/bin && RUSTC_BOOTSTRAP=1 OBJTREE={OBJ} RUST_MODFILE={rel[:-len('_rust.rs')]} {base} --emit=metadata={rm} -o {rm} -A warnings {K/rel}"
    r=subprocess.run(['bash','-c',cl],capture_output=True,text=True,timeout=180)
    return r.returncode==0
back=W/'drafts_backup'; ok=bad=0
cnt_file=W/'semantic_attempt_counts.tsv'
repaired=set((W/'semantic_repaired.txt').read_text().split()) if (W/'semantic_repaired.txt').is_file() else set()
counts={}
if cnt_file.is_file():
    for line in cnt_file.read_text().splitlines():
        if '\t' in line:
            k,v=line.split('\t',1)
            try: counts[k]=int(v)
            except ValueError: counts[k]=0
def allowed(rel): return counts.get(rel,0) < 2
def bump(rel):
    counts[rel]=counts.get(rel,0)+1
def save_counts():
    with open(cnt_file,'w') as f:
        for k,v in sorted(counts.items()): f.write(f'{k}\t{v}\n')
for md in sorted(outdir.glob('*.md')):
    rel=name2.get(md.stem)
    if not rel or rel in repaired or not allowed(rel): continue
    t=md.read_text(errors='replace')
    if 'STATUS: BLOCKED' in t: bad+=1; continue
    b=re.findall(r'```rust\s*\n(.*?)```',t,re.S)
    if not b: bad+=1; continue
    code=max(b,key=len).rstrip()+'\n'
    target=K/rel
    bd=back/target.parent.relative_to(K); bd.mkdir(parents=True,exist_ok=True)
    if target.is_file() and not (bd/target.name).exists(): shutil.copy2(target,bd/target.name)
    target.write_text(code)
    if comp(rel):
        with open(W/'semantic_repaired.txt','a') as f: f.write(rel+'\n')
        with open(W/'cap_results.tsv','a') as f: f.write(rel+'\tok\t\n')
        ok+=1
    else:
        if (bd/target.name).is_file(): shutil.copy2(bd/target.name,target)
        bad+=1
    bump(rel); save_counts()
print('sem_accepted',ok,'reverted',bad,'of',len(name2))
