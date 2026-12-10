import subprocess,os,re
from pathlib import Path
T=Path('/home/ubuntu/linux-7.3.7'); OBJ=Path('/home/ubuntu/kbuild'); W=Path('/home/ubuntu')
comp=set()
for f in ['compiled_rust.txt','repair/accepted.txt','repair2/accepted.txt','rewrite/accepted.txt']:
    p=W/f
    if p.exists(): comp.update(x.strip() for x in p.read_text().splitlines() if x.strip())
rows=[]
for rel in sorted(comp):
    c=T/rel.replace('_rust.rs','.c')
    if c.is_file(): rows.append(rel)
print('pairs',len(rows),flush=True)
Path('/home/ubuntu/parity_list.txt').write_text('\n'.join(rows)+'\n')
# build C objects in batches
objs=[r.replace('_rust.rs','.o') for r in rows]
env=dict(os.environ); env['PATH']='/home/ubuntu/.cargo/bin:'+env.get('PATH',''); env['LIBCLANG_PATH']='/usr/lib/llvm-18/lib'
for i in range(0,len(objs),500):
    b=objs[i:i+500]
    subprocess.run(['make',f'O={OBJ}','-j8','-k']+b,cwd=str(T),env=env,capture_output=True,text=True,timeout=3600)
    print('built batch',i,flush=True)
def syms(obj):
    r=subprocess.run(['nm',str(obj)],capture_output=True,text=True)
    if r.returncode!=0: return None
    out=set()
    for l in r.stdout.splitlines():
        p=l.split()
        if len(p)>=3 and p[1] in 'TDBCR': out.add(p[2])
    return out
ident=0; diff=0; missing=0; details=[]
for rel in rows:
    o=OBJ/rel.replace('_rust.rs','.o'); ro=OBJ/rel.replace('.rs','.o')
    cs=syms(o); rs=syms(ro)
    if cs is None or rs is None: missing+=1; continue
    common=cs&rs
    if cs==rs: ident+=1
    else:
        diff+=1
        details.append((rel,len(cs),len(rs),sorted(cs-rs)[:5],sorted(rs-cs)[:5]))
print('IDENTICAL',ident,'DIFF',diff,'NO_OBJECT',missing,flush=True)
Path('/home/ubuntu/parity_ledger.txt').write_text('\n'.join(f'{r}\tC={a}\tR={b}\tonlyC={c}\tonlyR={d}' for r,a,b,c,d in details))
Path('/home/ubuntu/SYM_AUDIT.DONE').write_text('1')
