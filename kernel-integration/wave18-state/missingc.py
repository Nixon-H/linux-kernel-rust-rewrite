import re
from pathlib import Path
K=Path('/home/ubuntu/kernel2c'); n=0; files=0
for mk in K.rglob('Makefile'):
    try: t=mk.read_text(errors='replace')
    except Exception: continue
    d=mk.parent; changed=False
    def repl(m):
        global n
        pre=m.group(1); stem=m.group(2)
        if (d/pre/(stem+'.c')).is_file(): return m.group(0)
        if (d/pre/(stem+'_rust.rs')).is_file():
            n+=1; changed=True
            return pre+stem+'_rust.o'
        return m.group(0)
    t2=re.sub(r'(?<![A-Za-z0-9_.-])((?:[A-Za-z0-9_.-]+/)*)([A-Za-z0-9_.-]+)\.o(?![A-Za-z0-9_.-])', repl, t)
    if t2!=t: mk.write_text(t2); files+=1
print('missing_c_conversions', n, 'makefiles', files)
