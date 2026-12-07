import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2'); pdir=Path('/home/ubuntu/zcode-parallel/kernel-integration/linux-7.3.7')
count=0
for pf in sorted(pdir.glob('*.patch')):
    text=pf.read_text(errors='replace')
    for m in re.finditer(r'(?ms)^(--- /dev/null[^\n]*)\n(\+\+\+ b/(\S+))\n(.*?)(?=^--- |\Z)', text):
        path, body = m.group(3), m.group(4)
        content=[l[1:] for l in body.splitlines() if l.startswith('+')]
        (root/path).write_text('\n'.join(content)+'\n'); count+=1
print('created_files',count)
