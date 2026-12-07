import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2')
created=set(l.strip() for l in Path('/home/ubuntu/w18/patch_created.txt').read_text().splitlines() if l.strip())
n=0
for mk in root.rglob('Makefile'):
    try: t=mk.read_text()
    except Exception: continue
    def repl(m):
        global n
        stem=m.group(1); cand=str((mk.parent.relative_to(root)/(stem+'_rust.rs')))
        if cand in created and not (mk.parent/(stem+'.c')).exists():
            n+=1; return stem+'_rust.o'
        return m.group(0)
    t2=re.sub(r'(?<![A-Za-z0-9_.-])([A-Za-z0-9_.-]+)\.o(?![A-Za-z0-9_.-])', repl, t)
    if t2!=t: mk.write_text(t2)
print('fixed',n)
