#!/bin/bash
grep '^swapped ' /home/ubuntu/w18/swap_gG.log | awk '{print $2}' > /tmp/gG_swapped.txt
python3 -I - <<'PY'
import re
from pathlib import Path
paths=[l.strip() for l in Path('/tmp/gG_swapped.txt').read_text().splitlines() if l.strip()]
root=Path('/home/ubuntu/kernel2'); n=0
for p in paths:
    c=Path(p); mk=root/c.parent/'Makefile'
    if not mk.is_file(): continue
    stem=c.stem; s=mk.read_text()
    s2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'_rust\.o(?![A-Za-z0-9_.-])', stem+'.o', s)
    if s2!=s: mk.write_text(s2); n+=1
print('reverted',n)
PY
