import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2'); pdir=Path('/home/ubuntu/zcode-parallel/kernel-integration/linux-7.3.7')
patches=['0129-signature-rust.patch','0130-driver-core-init-rust.patch','0131-acpi-debugfs-rust.patch','0132-acpica-uthex-rust.patch','0133-acpica-utascii-rust.patch']
for pn in patches:
    text=(pdir/pn).read_text()
    # split per-file sections
    for m in re.finditer(r'(?ms)^(--- [^\n]*)\n(\+\+\+ b/(\S+))\n(.*?)(?=^--- |\Z)', text):
        old, new, path, body = m.group(1), m.group(2), m.group(3), m.group(4)
        lines=body.splitlines()
        if old.startswith('--- /dev/null'):
            content=[l[1:] for l in lines if l.startswith('+')]
            (root/path).write_text('\n'.join(content)+'\n'); print('restored file',path)
        else:
            # exact one-line swap hunks
            minus=[l[1:] for l in lines if l.startswith('-') and not l.startswith('---')]
            plus=[l[1:] for l in lines if l.startswith('+') and not l.startswith('+++')]
            f=root/path; t=f.read_text()
            for a,b in zip(minus,plus):
                if a in t and b not in t: t=t.replace(a,b)
            f.write_text(t); print('patched makefile',path)
