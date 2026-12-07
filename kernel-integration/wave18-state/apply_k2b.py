import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2'); tsv=Path('/home/ubuntu/w18-evidence4/gK2.tsv')
passed=[l.split('\t')[4] for l in tsv.read_text().splitlines() if l.startswith('PASS\t')]
sw=[]
for rs in passed:
    c=Path(rs[:-len('_rust.rs')]+'.c'); stem=c.stem; mk=root/c.parent/'Makefile'
    if not mk.is_file(): continue
    t=mk.read_text()
    t2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'\.o(?![A-Za-z0-9_.-])', stem+'_rust.o', t)
    if t2!=t: mk.write_text(t2); sw.append(str(c))
print('swapped',len(sw))
Path('/home/ubuntu/w18/passed_k2b.txt').write_text('\n'.join(sw)+'\n')
