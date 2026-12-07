import re, subprocess, os
from pathlib import Path
root=Path('/home/ubuntu/zcode-lockdep-src'); build='/home/ubuntu/zcode-wave-build'
env=dict(os.environ); env['PATH']='/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:'+env['PATH']
env['LIBCLANG_PATH']='/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib'
# find all swapped rust objects
swapped=[]
for mk in root.rglob('Makefile'):
    try: t=mk.read_text()
    except Exception: continue
    for m in re.finditer(r'(?<![A-Za-z0-9_.-])([A-Za-z0-9_.-]+)_rust\.o(?![A-Za-z0-9_.-])', t):
        swapped.append(str((mk.parent/m.group(1)).relative_to(root)))
swapped=sorted(set(swapped))
good=[]; bad=[]
for t in swapped:
    rs=root/(t+'_rust.rs')
    if not rs.exists(): bad.append((t,'nors')); continue
    r=subprocess.run(['make','O='+build,'LLVM=1','-j8',t+'_rust.o'],cwd=root,env=env,capture_output=True,text=True)
    (good if r.returncode==0 else bad).append(t)
for t in bad:
    p=Path(t); mk=root/p.parent/'Makefile'; stem=p.name
    s=mk.read_text(); s2=re.sub(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'_rust\.o(?![A-Za-z0-9_.-])', stem+'.o', s)
    if s2!=s: mk.write_text(s2)
Path('/home/ubuntu/w18/consistency.txt').write_text('GOOD %d BAD %d\n'%(len(good),len(bad))+'\n'.join(bad)+'\n')
print('GOOD',len(good),'BAD',len(bad))
