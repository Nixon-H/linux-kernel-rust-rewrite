import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2'); pdir=Path('/home/ubuntu/zcode-parallel/kernel-integration/linux-7.3.7')
count=0
for pf in sorted(pdir.glob('*.patch')):
    text=pf.read_text(errors='replace')
    for m in re.finditer(r'(?ms)^(--- [^\n]*)\n(\+\+\+ b/(\S+))\n(.*?)(?=^--- |\Z)', text):
        old, path, body = m.group(1), m.group(3), m.group(4)
        lines=body.splitlines()
        if old.startswith('--- /dev/null'):
            content=[l[1:] for l in lines if l.startswith('+')]
            (root/path).write_text('\n'.join(content)+'\n'); count+=1
        else:
            minus=[l[1:] for l in lines if l.startswith('-') and not l.startswith('---')]
            plus=[l[1:] for l in lines if l.startswith('+') and not l.startswith('+++')]
            f=root/path
            if not f.exists(): continue
            t=f.read_text()
            for a,b in zip(minus,plus):
                if a in t and b not in t: t=t.replace(a,b)
            f.write_text(t)
print('restored_files',count)
