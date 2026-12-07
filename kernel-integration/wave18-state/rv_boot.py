import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2'); n=0
for mk in (root/'arch/x86/boot').rglob('Makefile'):
    t=mk.read_text(); t2=re.sub(r'(?<![A-Za-z0-9_.-])([A-Za-z0-9_.-]+)_rust\.o', r'\1.o', t)
    if t2!=t: mk.write_text(t2); n+=1
print('makefiles_cleaned',n)
