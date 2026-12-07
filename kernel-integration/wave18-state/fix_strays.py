import re
from pathlib import Path
root=Path('/home/ubuntu/zcode-lockdep-src')
strays=['bio-integrity-fs','ledtrig-default-on','ledtrig-mtd','try-catch','ssm2602-spi']
for mk in root.rglob('Makefile'):
    try: t=mk.read_text()
    except Exception: continue
    t2=t
    for s in strays:
        t2=re.sub(r'^obj-y \+= '+re.escape(s)+r'_rust\.o # b17force\n','',t2,flags=re.M)
        t2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(s)+r'_rust\.o(?![A-Za-z0-9_.-])', s+'.o', t2)
        t2=re.sub(r'^obj-y \+= '+re.escape(s)+r'_rust\.o\n','',t2,flags=re.M)
    if t2!=t: mk.write_text(t2); print('fixed', mk.relative_to(root))
