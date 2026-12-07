import re, subprocess, os
from pathlib import Path
root=Path('/home/ubuntu/zcode-lockdep-src'); log=Path('/home/ubuntu/w18/base-build3.log')
syms=set(re.findall(r'undefined symbol: (\w+)', log.read_text(errors='replace')))
print('undefined',len(syms))
env=dict(os.environ); env['PATH']='/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:'+env['PATH']
env['LIBCLANG_PATH']='/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib'
for sym in syms:
    found=None
    for f in root.rglob('*.c'):
        try: t=f.read_text(errors='ignore')
        except Exception: continue
        if re.search(r'\b'+re.escape(sym)+r'\s*\(', t): found=f; break
    if not found:
        for f in root.rglob('*.S'):
            try: t=f.read_text(errors='ignore')
            except Exception: continue
            if re.search(r'\b'+re.escape(sym)+r'\b', t): found=f; break
    if not found: print('nofile',sym); continue
    mk=found.parent/'Makefile'; stem=found.stem
    if not mk.is_file(): print('nomk',sym,found); continue
    t=mk.read_text()
    if re.search(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'\.o(?![A-Za-z0-9_.-])', t):
        print('ref exists but link fails',sym,found); continue
    mk.write_text(t.rstrip('\n')+'\nobj-y += '+stem+'.o\n')
    print('added ref',sym,found.relative_to(root))
