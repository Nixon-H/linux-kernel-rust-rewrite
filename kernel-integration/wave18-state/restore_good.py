import re, subprocess, os
from pathlib import Path
root=Path('/home/ubuntu/zcode-lockdep-src'); build='/home/ubuntu/zcode-wave-build'
log=Path('/home/ubuntu/w18/wave-build.log').read_text(errors='replace')
targets=sorted(set(re.findall(r'RUSTC\s+L?\s*(\S+?)_rust\.o', log)))
env=dict(os.environ); env['PATH']='/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:'+env['PATH']
env['LIBCLANG_PATH']='/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib'
good=[]
for t in targets:
    rs=root/(t+'_rust.rs')
    if not rs.exists(): continue
    r=subprocess.run(['make','O='+build,'LLVM=1','-j8',t+'_rust.o'],cwd=root,env=env,capture_output=True,text=True)
    if r.returncode==0: good.append(t)
print('GOOD', len(good), 'of', len(targets))
# restore swaps
for t in good:
    p=Path(t); mk=root/p.parent/'Makefile'; stem=p.name
    s=mk.read_text()
    s2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'\.o(?![A-Za-z0-9_.-])', stem+'_rust.o', s)
    if s2!=s: mk.write_text(s2)
print('restored', len(good))
