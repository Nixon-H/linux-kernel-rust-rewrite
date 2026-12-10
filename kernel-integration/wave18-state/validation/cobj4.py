import os,re,shlex,subprocess
from pathlib import Path
T=Path('/home/ubuntu/linux-7.3.7'); OBJ=Path('/home/ubuntu/kbuild'); outdir=Path('/tmp/symobs4'); outdir.mkdir(exist_ok=True)
pairs=[l.strip() for l in Path('/home/ubuntu/parity_list.txt').read_text().splitlines()]
env=dict(os.environ); env['PATH']='/home/ubuntu/.cargo/bin:'+env.get('PATH',''); env['LIBCLANG_PATH']='/usr/lib/llvm-18/lib'
line=(OBJ/'net/xfrm/.xfrm_state_rust.o.cmd').read_text().splitlines()[0]
tk=shlex.split(line.split(':=',1)[1]); pre={}
while tk and re.match(r'^[A-Za-z_]\w*=',tk[0]): k,v=tk.pop(0).split('=',1); pre[k]=v
rb=[];i=0
while i<len(tk):
    t=tk[i]
    if t.startswith('--emit=') or t.endswith('_rust.rs') or t=='-o': i+=2 if t=='-o' else 1; continue
    if t in ('-MMD','-MP','-MD'): i+=1; continue
    if t in ('-MF','-MT','-MQ'): i+=2; continue
    rb.append(t); i+=1
def nm(o):
    r=subprocess.run(['nm',str(o)],capture_output=True,text=True)
    if r.returncode: return None
    s=set()
    for l in r.stdout.splitlines():
        p=l.split()
        if len(p)>=3 and p[1] in 'TDBCR': s.add(p[2])
    return s
found=0; ident=diff=fail=0; det=[]
for rel in pairs:
    src=T/rel.replace('_rust.rs','.c'); d=src.parent; base=src.name[:-2]; c=OBJ/d/('.'+base+'.o.cmd')
    if not c.is_file(): continue
    found+=1
    ln=c.read_text().splitlines()[0]; tk=shlex.split(ln.split(':=',1)[1]); ce={}
    while tk and re.match(r'^[A-Za-z_]\w*=',tk[0]): k,v=tk.pop(0).split('=',1); ce[k]=v
    cf=[];i=0
    while i<len(tk):
        t=tk[i]
        if t=='-o': i+=2; continue
        if t.endswith(('.c','.S','.o')): i+=1; continue
        if t in ('-MMD','-MP','-MD'): i+=1; continue
        if t in ('-MF','-MT','-MQ'): i+=2; continue
        cf.append(t); i+=1
    tag=rel.replace('/','_'); co=outdir/(tag+'.c.o'); ro=outdir/(tag+'.r.o')
    e=dict(env); e.update(ce)
    r=subprocess.run(cf+['-c',str(src),'-o',str(co)],capture_output=True,text=True,cwd=str(OBJ),env=e,timeout=120)
    if r.returncode: fail+=1; continue
    e2=dict(env); e2.update(pre); e2['OBJTREE']=str(OBJ); e2['RUSTC_BOOTSTRAP']='1'; e2['RUST_MODFILE']=rel[:-len('_rust.rs')]
    r2=subprocess.run(rb+['-A','warnings',f'--emit=obj={ro}','-o',str(ro),str(T/rel)],capture_output=True,text=True,cwd=str(OBJ),env=e2,timeout=180)
    if r2.returncode: fail+=1; continue
    a=nm(co); b=nm(ro)
    if a is None or b is None: fail+=1; continue
    if a==b: ident+=1
    else: diff+=1; det.append((rel,len(a),len(b),sorted(a-b)[:6],sorted(b-a)[:6]))
print('with_cmd',found,'C/R_FAIL',fail,'IDENTICAL',ident,'DIFF',diff)
Path('/home/ubuntu/cobj_ledger4.txt').write_text('\n'.join(f'{r}\tC={x}\tR={y}\tonlyC={a}\tonlyR={b}' for r,x,y,a,b in det))
