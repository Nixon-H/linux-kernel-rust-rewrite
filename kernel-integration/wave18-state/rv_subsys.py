import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2')
log=Path('/home/ubuntu/w18/swap_J.log').read_text().splitlines()
sw=[l.split()[1] for l in log if l.startswith('swapped')]
bad=[p for p in sw if '/acpica/' in p or '/nouveau/' in p]
print('reverting',len(bad),'of',len(sw))
for p in bad:
    c=Path(p); stem=c.stem
    d=c.parent
    while str(d)!='.' and not (root/d/'Makefile').is_file(): d=d.parent
    mk=root/d/'Makefile'
    if not mk.is_file(): continue
    t=mk.read_text(); t2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'_rust\.o(?![A-Za-z0-9_.-])', stem+'.o', t)
    if t2!=t: mk.write_text(t2)
