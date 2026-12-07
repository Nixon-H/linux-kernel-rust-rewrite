import re
from pathlib import Path
root=Path('/home/ubuntu/zcode-lockdep-src')
verified=set(l.strip() for l in Path('/home/ubuntu/w18/verified_paths.txt').read_text().splitlines() if l.strip())
n=0
for mk in root.rglob('Makefile'):
    rel_dir=mk.parent.relative_to(root)
    try: lines=mk.read_text().splitlines(keepends=True)
    except Exception: continue
    out=[]
    for l in lines:
        if re.search(r'# (gate-\w+|b17force)', l): continue
        def repl(m):
            global n
            stem=m.group(1)
            path=(str(rel_dir)+'/'+stem).lstrip('./')
            if path in verified: return stem+'_rust.o'
            n+=1; return stem+'.o'
        l=re.sub(r'(?<![A-Za-z0-9_.-])([A-Za-z0-9_.-]+)_rust\.o(?![A-Za-z0-9_.-])', repl, l)
        out.append(l)
    t=''.join(out)
    if t!=''.join(lines): mk.write_text(t)
print('reverted refs',n)
