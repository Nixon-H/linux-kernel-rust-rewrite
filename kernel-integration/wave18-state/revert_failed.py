import re, sys
from pathlib import Path
log=Path('/home/ubuntu/w18/wave-build.log')
txt=log.read_text(errors='replace')
fails=set(re.findall(r'RUSTC\s+L?\s*(\S+?)_rust\.o', txt))
root=Path('/home/ubuntu/zcode-lockdep-src')
n=0
for rel in fails:
    rel=rel.lstrip('/')
    if ' ' in rel or not rel.endswith('.o') and '/' not in rel: pass
    # rel like drivers/clk/bcm/clk-bcm63xx (no .o because regex captured before _rust.o)
    path=rel
    mk=root/Path(path).parent/'Makefile'
    if not mk.is_file(): 
        print('nomk', path); continue
    stem=Path(path).name
    t=mk.read_text()
    t2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'_rust\.o(?![A-Za-z0-9_.-])', stem+'.o', t)
    t2=re.sub(r'^obj-y \+= '+re.escape(stem)+r'_rust\.o # b17force\n','',t2,flags=re.M)
    if t2!=t: mk.write_text(t2); n+=1; print('reverted', path)
print('total',n)
