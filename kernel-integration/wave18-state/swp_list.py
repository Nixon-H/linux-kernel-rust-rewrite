import re,sys
from pathlib import Path
root=Path('/home/ubuntu/kernel2')
for rs in sys.argv[1:]:
    c=Path(rs[:-len('_rust.rs')]+'.c'); stem=c.stem
    mk=root/c.parent/'Makefile'
    if not mk.is_file(): print('nomk',c); continue
    t=mk.read_text(); t2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'\.o(?![A-Za-z0-9_.-])', stem+'_rust.o', t)
    if t2!=t: mk.write_text(t2); print('swapped',c)
    else: print('nochange',c)
