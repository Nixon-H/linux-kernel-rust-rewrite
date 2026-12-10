import re, subprocess, os, sys
from collections import Counter
from pathlib import Path
T=Path('/home/ubuntu/linux-7.3.7'); OBJ=Path('/home/ubuntu/kbuild'); HELP=T/'rust/helpers/net/compat_auto.c'; BH=T/'rust/bindings/bindings_helper.h'
env=dict(os.environ); env['PATH']='/home/ubuntu/.cargo/bin:'+env.get('PATH',''); env['LIBCLANG_PATH']='/usr/lib/llvm-18/lib'
def sh(c,timeout=900): return subprocess.run(c,capture_output=True,text=True,timeout=timeout,cwd=str(T),env=env)
need=Counter(); needt=Counter()
for l in Path('/home/ubuntu/mass_pass1.tsv').read_text(errors='replace').splitlines():
    m=re.search(r'cannot find function `(\w+)`',l)
    if m: need[m.group(1)]+=1
    m=re.search(r'cannot find type `(\w+)`',l)
    if m: needt[m.group(1)]+=1
proto=re.compile(r'\bstatic\s+inline\s+([A-Za-z_][\w \t\*]*?)\b(\w+)\s*\(([^;{)]*(?:\([^)]*\)[^;{)]*)*)\)\s*\{')
roots=[T/'include',T/'arch/x86/include']
inl={}; typ={}
tp=re.compile(r'(?:struct|union|enum)\s+(\w+)\s*[;{]|typedef[^;]*\b(\w+)\s*;')
for r in roots:
    for p in r.rglob('*.h'):
        try: s=p.read_text(errors='ignore')
        except Exception: continue
        for m in proto.finditer(s):
            n=m.group(2)
            if n in need and n not in inl:
                h=str(p.relative_to(T))
                if h.startswith('include/'): h=h[8:]
                elif h.startswith('arch/x86/include/'): h=h[len('arch/x86/include/'):]
                inl[n]=(m.group(1).strip(),m.group(3).strip(),h)
        for m in tp.finditer(s):
            n=m.group(1) or m.group(2)
            if n in needt and n not in typ:
                h=str(p.relative_to(T))
                if h.startswith('include/'): h=h[8:]
                elif h.startswith('arch/x86/include/'): h=h[len('arch/x86/include/'):]
                typ[n]=h
s=HELP.read_text(); have=set(re.findall(r'rust_helper_(\w+)\s*\(',s)); incs=set(re.findall(r'#include <([^>]+)>',s))
add=[];addinc=[]
for n,_ in need.most_common():
    if n in have or n not in inl: continue
    ret,args,h=inl[n]
    if '...' in args: continue
    if h not in incs: addinc.append(h); incs.add(h)
    an=[a.strip().split()[-1].lstrip('*') for a in args.split(',') if a.strip() and a.strip()!='void']
    add.append(f'__rust_helper {ret} rust_helper_{n}({args})\n{{\n    '+(('return ' if ret!='void' else '')+f'{n}({", ".join(an)});')+'\n}\n')
if addinc:
    s=s.replace('#include <linux/types.h>','#include <linux/types.h>\n'+'\n'.join(f'#include <{h}>' for h in addinc),1)
if add: s=s.rstrip('\n')+'\n\n'+'\n'.join(add)
HELP.write_text(s)
bs=BH.read_text(); bhave=set(re.findall(r'#include <([^>]+)>',bs)); ti=0
for t,_ in needt.most_common(300):
    h=typ.get(t)
    if h and h not in bhave:
        bs=bs.replace('#include <linux/types.h>','#include <linux/types.h>\n#include <'+h+'>',1) if '#include <linux/types.h>' in bs else bs+'\n#include <'+h+'>'
        bhave.add(h); ti+=1
BH.write_text(bs)
print('wrappers_added',len(add),'includes',len(addinc),'type_headers',ti,flush=True)
# prepare with prune/type-fix
def idx_types():
    return typ
for i in range(20):
    r=sh(['make',f'O={OBJ}','-j8','prepare'])
    if r.returncode==0: print('prepare OK',flush=True); break
    log=r.stdout+r.stderr
    mt=set(re.findall(r'cannot find type `(\w+)`',log))
    if mt and 'bindings_helpers_generated.rs' in log:
        bs=BH.read_text(); bh=set(re.findall(r'#include <([^>]+)>',bs)); a=0
        for t in mt:
            h=typ.get(t)
            if h and h not in bh:
                bs=bs.replace('#include <linux/types.h>','#include <linux/types.h>\n#include <'+h+'>',1) if '#include <linux/types.h>' in bs else bs+'\n#include <'+h+'>'
                bh.add(h); a+=1
        if a: BH.write_text(bs); continue
    lines=HELP.read_text().splitlines()
    errs=[int(m.group(1)) for m in re.finditer(r'compat_auto\.c:(\d+):\d+: (?:error|fatal)',log)]
    rem=set()
    for ln in errs:
        ix=ln-1
        if ix<len(lines) and lines[ix].lstrip().startswith('#include'): rem.add(ix); continue
        st=next((j for j in range(min(ix,len(lines)-1),-1,-1) if lines[j].startswith('__rust_helper')),None)
        if st is None: continue
        en=st
        while en<len(lines) and lines[en].strip()!='}': en+=1
        rem.update(range(st,en+1))
    if not rem: print('prepare FAILED no-prune',flush=True); break
    HELP.write_text('\n'.join(l for i2,l in enumerate(lines) if i2 not in rem)+'\n')
    print('pruned',len(rem),flush=True)
print('final wrappers',len(re.findall(r'__rust_helper',HELP.read_text())),flush=True)
Path('/home/ubuntu/BULK.DONE').write_text('1')
