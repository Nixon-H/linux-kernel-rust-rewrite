#!/bin/bash
set -e
PD=/home/ubuntu/zcode-parallel/kernel-integration/linux-7.3.7
: > /tmp/verified_rs.txt
for p in $PD/*.patch; do
  awk '/^\+\+\+ b\/.*_rust\.rs$/{print substr($2,3)}' "$p" >> /tmp/verified_rs.txt
done
sort -u /tmp/verified_rs.txt -o /tmp/verified_rs.txt
wc -l /tmp/verified_rs.txt
python3 -I - <<'PY'
import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2')
verified=set(l.strip() for l in Path('/tmp/verified_rs.txt').read_text().splitlines() if l.strip())
n=0; kept=0
for mk in root.rglob('Makefile'):
    try: t=mk.read_text()
    except Exception: continue
    d=mk.parent.relative_to(root)
    def repl(m):
        global n,kept
        stem=m.group(1)
        rs=(str(d)+'/'+stem+'_rust.rs').lstrip('./')
        if rs in verified: kept+=1; return stem+'_rust.o'
        n+=1; return stem+'.o'
    t2=re.sub(r'(?<![A-Za-z0-9_.-])([A-Za-z0-9_.-]+)_rust\.o(?![A-Za-z0-9_.-])', repl, t)
    if t2!=t: mk.write_text(t2)
print('reverted',n,'kept_verified',kept)
PY
