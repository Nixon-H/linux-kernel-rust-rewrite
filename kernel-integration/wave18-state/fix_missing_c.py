import re
from pathlib import Path
root=Path('/home/ubuntu/zcode-lockdep-src'); n=0
for mk in root.rglob('Makefile'):
    try: lines=mk.read_text().splitlines(keepends=True)
    except Exception: continue
    out=[]
    for l in lines:
        def repl(m):
            global n
            stem=m.group(1)
            if not (mk.parent/(stem+'.c')).exists() and (mk.parent/(stem+'_rust.rs')).exists():
                n+=1; return stem+'_rust.o'
            return m.group(0)
        l=re.sub(r'(?<![A-Za-z0-9_.-])([A-Za-z0-9_.-]+)\.o(?![A-Za-z0-9_.-])', repl, l)
        out.append(l)
    t=''.join(out)
    if t!=''.join(lines): mk.write_text(t)
print('restored rust refs',n)
