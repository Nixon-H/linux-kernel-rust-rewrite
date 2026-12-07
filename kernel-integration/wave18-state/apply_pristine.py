import re
from pathlib import Path
root=Path('/home/ubuntu/linux-7.3.7')
tsv=Path('/home/ubuntu/w18-evidence2/gP.tsv')
passed=[]
for line in tsv.read_text().splitlines():
    p=line.split('\t')
    if len(p)>=5 and p[0]=='PASS': passed.append(p[4])
print('passes',len(passed))
swapped=0
for rs in passed:
    c=Path(rs[:-len('_rust.rs')]+'.c'); stem=c.stem
    mk=root/c.parent/'Makefile'
    if not mk.is_file(): print('nomk',c); continue
    t=mk.read_text()
    if not (root/rs).is_file(): print('nors',rs); continue
    t2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'\.o(?![A-Za-z0-9_.-])', stem+'_rust.o', t)
    if t2!=t:
        mk.write_text(t2); swapped+=1; print('swap',c)
Path('/home/ubuntu/w18/passed_pristine.txt').write_text('\n'.join(passed)+'\n')
print('swapped',swapped)
