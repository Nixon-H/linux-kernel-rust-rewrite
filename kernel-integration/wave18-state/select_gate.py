import re, json
from pathlib import Path
W=Path('/home/ubuntu/w18'); K2=Path('/home/ubuntu/kernel2'); K=Path('/home/ubuntu/kernel2c')
N=60
done=set()
for f in ('gate_done.txt','gate_boot_failed.txt'):
    p=W/f
    if p.is_file(): done |= set(l.strip() for l in p.read_text().splitlines() if l.strip())
demoted=set()
p=W/'k2c_fix.log'
if p.is_file():
    for l in p.read_text().splitlines():
        if l.startswith('DEMOTE '): demoted.add(l.split(' ',1)[1])
# existing refs
refs=set()
for mk in K.rglob('Makefile'):
    try: t=mk.read_text(errors='replace')
    except Exception: continue
    d=mk.parent.relative_to(K)
    for m in re.finditer(r'(?<![A-Za-z0-9_.-])([A-Za-z0-9_.-]+)_rust\.o', t):
        refs.add(str(d/(m.group(1)+'_rust.rs')).lstrip('./'))
# compile-ok drafts first
ok=set()
cp=W/'cap_results.tsv'
if cp.is_file():
    for l in cp.read_text().splitlines():
        p2=l.split('\t')
        if len(p2)>1 and p2[1]=='ok': ok.add(p2[0])
def has_ref(rs):
    p=K2/rs; d=p.parent
    mk=None
    while True:
        c=d/'Makefile'
        if c.is_file(): mk=c; break
        if d==K2: break
        d=d.parent
    if mk is None: return False
    stem=Path(rs).name[:-len('_rust.rs')]
    return bool(re.search(r'(?<![A-Za-z0-9_.-])'+re.escape(stem)+r'\.o(?![A-Za-z0-9_.-])', mk.read_text(errors='replace')))
built = set()
bp = W/'buildable_c.txt'
if bp.is_file():
    built = {l.strip()[:-2] + '_rust.rs' for l in bp.read_text().splitlines() if l.strip().endswith('.c')}
NONX86 = tuple('arch/%s/' % a for a in ('arm','arm64','mips','powerpc','s390','riscv','loongarch','m68k','parisc','sparc','alpha','ia64','csky','hexagon','openrisc','sh','xtensa','nios2','microblaze','arc'))
cands=[]
pool = [rs for rs in sorted(ok) if rs in built] if built else []
for rs in pool:
    if rs in done or rs in demoted or rs in refs: continue
    if rs.startswith(('tools/','arch/x86/boot/')) or rs.startswith(NONX86): continue
    if not (K2/rs).is_file(): continue
    if not has_ref(rs): continue
    cands.append(rs)
    if len(cands)>=N: break
for rs in sorted(ok):
    if rs in done or rs in demoted or rs in refs: continue
    if rs.startswith(('tools/','arch/x86/boot/')) or rs.startswith(NONX86): continue
    if not (K2/rs).is_file(): continue
    if not has_ref(rs): continue
    cands.append(rs)
    if len(cands)>=N: break
if len(cands)<N:
    buildable=[l.strip() for l in (W/'buildable_c.txt').read_text().splitlines() if l.strip()]
    for c in buildable:
        rs=c[:-2]+'_rust.rs'
        if rs in done or rs in demoted or rs in refs or rs in cands: continue
        if not (K2/rs).is_file(): continue
        cands.append(rs)
        if len(cands)>=N: break
(W/'gate_next_list.txt').write_text('\n'.join(cands)+('\n' if cands else ''))
print('selected', len(cands), 'from_compile_ok', min(N, len([c for c in cands if c in ok])))
