import json, re, sys
from pathlib import Path
W=Path('/home/ubuntu/w18'); K=Path('/home/ubuntu/kernel2')
model=sys.argv[1]; out=Path(sys.argv[2]); limit=int(sys.argv[3]); shard=int(sys.argv[4]); mod=int(sys.argv[5])
done=set((W/'semantic_repaired.txt').read_text().split()) if (W/'semantic_repaired.txt').is_file() else set()
counts={}
cf=W/'semantic_attempt_counts.tsv'
if cf.is_file():
    for line in cf.read_text().splitlines():
        if '\t' in line:
            k,v=line.split('\t',1)
            try: counts[k]=int(v)
            except ValueError: counts[k]=0
items=[]
for l in (W/'semantic_failures.tsv').read_text().splitlines():
    if '\t' not in l: continue
    rel,err=l.split('\t',1)
    if rel in done or counts.get(rel,0) >= 2: continue
    c=K/rel.replace('_rust.rs','.c'); r=K/rel
    if not (c.is_file() and r.is_file()): continue
    items.append((c.stat().st_size, rel, err, c, r))
items.sort()
items=[it for i,it in enumerate(items) if i%mod==shard][:limit]
T='''You are repairing a Linux kernel Rust port so that it COMPILES against the kernel crate.
The current port fails with:

{err}

TASK: output the COMPLETE repaired Rust file that compiles and preserves 1:1 semantics with the C file.
Rules: pure Rust, no C fallback; use kernel::bindings only for symbols that exist
(check kernel::bindings and rust_helper wrappers); mirror driver-private structs locally;
unsafe blocks around unsafe calls; export macros exactly as the C EXPORT_SYMBOL* require;
module! keys must be name/type/authors/description/license/alias; add
`#[doc(hidden)] pub const __LOG_PREFIX: &[u8] = b"<name>";` when print macros are used.
FORMAT:
STATUS: READY
```rust
<complete file>
```
FILE: {path}
C SOURCE:
```c
{csrc}
```
CURRENT RUST:
```rust
{rsrc}
```
'''
jobs=[]
for i,(size,rel,err,c,r) in enumerate(items):
    p=T.replace('{err}',err).replace('{path}',rel).replace('{csrc}',c.read_text(errors='replace')).replace('{rsrc}',r.read_text(errors='replace'))
    jobs.append({'name':'sem-%04d-%s'%(i,re.sub(r'[^A-Za-z0-9]+','-',rel).strip('-')),'worker':'w%02d'%(i%40+1),'model':model,'prompt':p})
out.write_text(json.dumps(jobs,indent=1)+'\n')
print('sem_jobs',len(jobs),'remaining',len(items))
