import re
from pathlib import Path
root=Path('/home/ubuntu/zcode-lockdep-src'); changed=0
for mk in root.rglob('Makefile'):
    try: lines=mk.read_text().splitlines(keepends=True)
    except Exception: continue
    # collect stems referenced in non-obj-y lines
    others=set()
    for l in lines:
        if l.startswith('obj-y += '): continue
        for m in re.finditer(r'(?<![A-Za-z0-9_.-])([A-Za-z0-9_.-]+)\.o(?![A-Za-z0-9_.-])', l):
            others.add(m.group(1))
    out=[]
    for l in lines:
        if re.match(r'^obj-y \+= \S+\.o # gate-', l): continue
        m=re.match(r'^obj-y \+= ([A-Za-z0-9_.-]+)\.o\s*$', l)
        if m and m.group(1) in others: continue
        out.append(l)
    t=''.join(out)
    if t!=mk.read_text():
        mk.write_text(t); changed+=1
print('deduped',changed)
