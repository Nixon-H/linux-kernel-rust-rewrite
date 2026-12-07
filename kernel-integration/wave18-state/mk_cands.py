from pathlib import Path
K=Path('/home/ubuntu/kernel2')
b=set(l.strip() for l in Path('/home/ubuntu/w18/buildable_c.txt').read_text().splitlines() if l.strip())
ver=set(l.strip() for l in Path('/home/ubuntu/w18/vlist.txt').read_text().splitlines() if l.strip()) if Path('/home/ubuntu/w18/vlist.txt').exists() else set()
out=[]
for p in K.rglob('*_rust.rs'):
    c=str(p.relative_to(K))[:-len('_rust.rs')]+'.c'
    if c in b and str(p.relative_to(K)) not in ver:
        out.append(str(p.relative_to(K)))
Path('/home/ubuntu/w18/gateU.txt').write_text('\n'.join(sorted(out))+'\n')
print('candidates',len(out))
