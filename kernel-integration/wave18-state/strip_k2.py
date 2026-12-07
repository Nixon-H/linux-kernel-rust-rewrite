import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2'); n=0
for mk in root.rglob('Makefile'):
    try: t=mk.read_text()
    except Exception: continue
    t2=re.sub(r'^obj-y \+= [A-Za-z0-9_.-]+_rust\.o # gate-\w+\n','',t,flags=re.M)
    if t2!=t: mk.write_text(t2); n+=1
print('stripped',n)
