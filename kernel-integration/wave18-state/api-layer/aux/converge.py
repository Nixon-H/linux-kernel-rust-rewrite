#!/usr/bin/env python3
import re, subprocess, sys
from pathlib import Path
T=Path('/home/ubuntu/linux-7.3.7'); OBJ=Path('/home/ubuntu/kbuild')
HELP=T/'rust/helpers/net/compat_auto.c'; BH=T/'rust/bindings/bindings_helper.h'
env=dict(__import__('os').environ); env['PATH']='/home/ubuntu/.cargo/bin:'+env.get('PATH',''); env['LIBCLANG_PATH']='/usr/lib/llvm-18/lib'
def sh(cmd,timeout=600,cwd=T):
    return subprocess.run(cmd,capture_output=True,text=True,timeout=timeout,cwd=str(cwd),env=env)
def prepare_prune(maxit=15):
    for i in range(maxit):
        r=sh(['make',f'O={OBJ}','-j8','prepare'],timeout=900)
        if r.returncode==0: return True
        log=r.stdout+r.stderr
        miss_ty=set(re.findall(r'cannot find type `(\w+)`',log))
        if miss_ty and 'bindings_helpers_generated.rs' in log:
            idx=type_index(); bs=BH.read_text(); have=set(re.findall(r'#include <([^>]+)>',bs)); added=0
            for t in miss_ty:
                h=idx.get(t)
                if h and h not in have:
                    bs=bs.replace('#include <linux/types.h>','#include <linux/types.h>\n#include <'+h+'>',1) if '#include <linux/types.h>' in bs else bs+'\n#include <'+h+'>'
                    have.add(h); added+=1
            if added:
                BH.write_text(bs); continue
        lines=HELP.read_text().splitlines()
        errs=[int(m.group(1)) for m in re.finditer(r'compat_auto\.c:(\d+):\d+: (?:error|fatal)',log)]
        hdrs=re.findall(r'([A-Za-z0-9_./-]+\.h):\d+:\d+: error',log)
        rem=set()
        for h in hdrs:
            for i2,l in enumerate(lines):
                if l.strip()==f'#include <{h}>': rem.add(i2)
        for ln in errs:
            idx=ln-1
            if idx<len(lines) and lines[idx].lstrip().startswith('#include'): rem.add(idx); continue
            st=next((j for j in range(min(idx,len(lines)-1),-1,-1) if lines[j].startswith('__rust_helper')),None)
            if st is None: continue
            en=st
            while en<len(lines) and lines[en].strip()!='}': en+=1
            rem.update(range(st,en+1))
        if not rem: return False
        HELP.write_text('\n'.join(l for i2,l in enumerate(lines) if i2 not in rem)+'\n')
    return False
proto=re.compile(r'\bstatic\s+inline\s+([A-Za-z_][\w \t\*]*?)\b(\w+)\s*\(([^;{)]*(?:\([^)]*\)[^;{)]*)*)\)\s*\{')
roots=[T/'include',T/'arch/x86/include']
_INL=None
def inline_index():
    global _INL
    if _INL is not None: return _INL
    idx={}
    for r in roots:
        for p in r.rglob('*.h'):
            try: s=p.read_text(errors='ignore')
            except Exception: continue
            for m in proto.finditer(s):
                n=m.group(2)
                if n in idx: continue
                hdr=str(p.relative_to(T))
                if hdr.startswith('include/'): hdr=hdr[8:]
                elif hdr.startswith('arch/x86/include/'): hdr=hdr[len('arch/x86/include/'):]
                idx[n]=(m.group(1).strip(),m.group(3).strip(),hdr)
    _INL=idx; return idx
def find_inline(name):
    return inline_index().get(name)
def add_wrappers(want):
    s=HELP.read_text(); have=set(re.findall(r'rust_helper_(\w+)\s*\(',s)); incs=set(re.findall(r'#include <([^>]+)>',s))
    add=[]; addinc=[]
    for n in want:
        if n in have: continue
        f=find_inline(n)
        if not f: continue
        ret,args,hdr=f
        if '...' in args: continue
        if hdr not in incs: addinc.append(hdr); incs.add(hdr)
        anames=[a.strip().split()[-1].lstrip('*') for a in args.split(',') if a.strip() and a.strip()!='void']
        add.append(f'__rust_helper {ret} rust_helper_{n}({args})\n{{\n    '+(('return ' if ret!='void' else '')+f'{n}({", ".join(anames)});')+'\n}\n')
    if addinc:
        s=s.replace('#include <linux/types.h>','#include <linux/types.h>\n'+'\n'.join(f'#include <{h}>' for h in addinc),1)
    if add: s=s.rstrip('\n')+'\n\n'+'\n'.join(add)
    HELP.write_text(s); return len(add)
_IDX=None
def type_index():
    global _IDX
    if _IDX is not None: return _IDX
    idx={}
    pat=re.compile(r'(?:struct|union|enum)\s+(\w+)\s*[;{]|typedef[^;]*\b(\w+)\s*;')
    for r in [T/'include',T/'arch/x86/include']:
        for p in r.rglob('*.h'):
            try: txt=p.read_text(errors='ignore')
            except Exception: continue
            for m in pat.finditer(txt):
                n=m.group(1) or m.group(2)
                if n not in idx:
                    h=str(p.relative_to(T))
                    if h.startswith('include/'): h=h[8:]
                    elif h.startswith('arch/x86/include/'): h=h[len('arch/x86/include/'):]
                    idx[n]=h
    _IDX=idx; return idx
def add_type_headers(types):
    s=BH.read_text(); have=set(re.findall(r'#include <([^>]+)>',s)); idx=type_index(); added=0
    for t in types:
        h=idx.get(t)
        if not h: continue
        if h not in have:
            s=s.replace('#include <linux/types.h>','#include <linux/types.h>\n#include <'+h+'>',1) if '#include <linux/types.h>' in s else s+'\n#include <'+h+'>'
            have.add(h); added+=1
    BH.write_text(s); return added
work=[l.strip() for l in Path(sys.argv[1]).read_text().splitlines() if l.strip()]
for rnd in range(1,13):
    subprocess.run(['python3','/home/ubuntu/mass_chk.py',sys.argv[1]],capture_output=True,text=True,timeout=3600,cwd=str(T),env=env)
    fails={}
    for l in Path('/home/ubuntu/mass_chk.tsv').read_text(errors='replace').splitlines():
        if '\t' in l:
            p,e=l.split('\t',1); fails[p]=e
    ok=len(work)-len(fails)
    print(f'round {rnd}: files {len(work)} ok {ok} fail {len(fails)}',flush=True)
    if not fails: break
    funcs=set(); types=set()
    for e in fails.values():
        m=re.search(r'cannot find function `(\w+)`',e)
        if m: funcs.add(m.group(1))
        m=re.search(r'cannot find type `(\w+)`',e)
        if m: types.add(m.group(1))
    nf=add_wrappers(sorted(funcs)); nth=add_type_headers(sorted(types))
    print(f'  new_wrappers {nf} type_headers {nth}',flush=True)
    if nf==0 and nth==0: print('  no new APIs; stop'); break
    if not prepare_prune(): print('  prepare FAILED'); break
print('done')
