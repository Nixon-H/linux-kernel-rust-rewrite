import re
from pathlib import Path
root=Path('/home/ubuntu/zcode-lockdep-src'); added=0
refs={}
for mk in root.rglob('Makefile'):
    try: t=mk.read_text()
    except Exception: continue
    for m in re.finditer(r'(?<![A-Za-z0-9_.-])([A-Za-z0-9_.-]+)_rust\.o', t):
        refs.setdefault(str(mk.parent.relative_to(root)), set()).add(m.group(1))
for rs in root.rglob('*_rust.rs'):
    d=str(rs.parent.relative_to(root)); stem=rs.stem[:-5] if rs.stem.endswith('_rust') else rs.stem
    if stem in refs.get(d,set()): continue
    c=rs.parent/(stem+'.c')
    if c.exists(): continue   # C still built; adding would duplicate
    mk=rs.parent/'Makefile'
    if mk.is_file():
        mk.write_text(mk.read_text().rstrip('\n')+'\nobj-$(CONFIG_RUST) += '+stem+'_rust.o\n')
        added+=1; print('added', d+'/'+stem)
print('added',added)
