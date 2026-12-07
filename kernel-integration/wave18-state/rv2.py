import re,sys
from pathlib import Path
root=Path('/home/ubuntu/kernel2')
for f in sys.argv[1:]:
    c=Path(f); mk=root/c.parent/'Makefile'; stem=c.stem
    t=mk.read_text(); t2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'_rust\.o(?![A-Za-z0-9_.-])', stem+'.o', t)
    if t2!=t: mk.write_text(t2); print('reverted',f)
    else: print('nochange',f)
