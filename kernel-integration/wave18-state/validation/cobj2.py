import os,re,shlex,subprocess,sys
from pathlib import Path
T=Path('/home/ubuntu/linux-7.3.7'); OBJ=Path('/home/ubuntu/kbuild')
N=int(sys.argv[1]); pairs=[l.strip() for l in Path('/home/ubuntu/parity_list.txt').read_text().splitlines()][:N]
outdir=Path('/tmp/symobs2'); outdir.mkdir(exist_ok=True)
gen=Path('/home/ubuntu/cflags.txt').read_text().split()
env=dict(os.environ); env['PATH']='/home/ubuntu/.cargo/bin:'+env.get('PATH',''); env['LIBCLANG_PATH']='/usr/lib/llvm-18/lib'
line=(OBJ/'net/xfrm/.xfrm_state_rust.o.cmd').read_text().splitlines()[0]
toks=shlex.split(line.split(':=',1)[1]); pre={}
while toks and re.match(r'^[A-Za-z_]\w*=',toks[0]):
    k,v=toks.pop(0).split('=',1); pre[k]=v
rbase=[];i=0
while i<len(toks):
    t=toks[i]
    if t.startswith('--emit=') or t.endswith('_rust.rs') or t=='-o': i+=2 if t=='-o' else 1; continue
    if t in ('-MMD','-MP','-MD'): i+=1; continue
    if t in ('-MF','-MT','-MQ'): i+=2; continue
    rbase.append(t); i+=1
def cmd_for(src):
    d=src.parent; base=src.name[:-2]
    c=OBJ/d/('.'+base+'.o.cmd')
    if c.is_file():
        ln=c.read_text().splitlines()[0]
        tk=shlex.split(ln.split(':=',1)[1]); e={}
        while tk and re.match(r'^[A-Za-z_]\w*=',tk[0]):
            k,v=tk.pop(0).split('=',1); e[k]=v
        o=[];i=0
        while i<len(tk):
            t=tk[i]
            if t=='-o': i+=2; continue
            if t.endswith('.c') or t.endswith('.S') or t.endswith('.o'): i+=1; continue
            if t in ('-MMD','-MP','-MD'): i+=1; continue
            if t in ('-MF','-MT','-MQ'): i+=2; continue
            o.append(t); i+=1
        return o,e
    return gen,{}
def nm(o):
    r=subprocess.run(['nm',str(o)],capture_output=True,text=True)
    if r.returncode: return None
    s=set()
    for l in r.stdout.splitlines():
        p=l.split()
        if len(p)>=3 and p[1] in 'TDBCR': s.add(p[2])
    return s
ident=diff=cmiss=none=0; det=[]
for rel in pairs:
    src=T/rel.replace('_rust.rs','.c'); tag=rel.replace('/','_')
    co=outdir/(tag+'.c.o'); ro=outdir/(tag+'.r.o')
    cf,ce=cmd_for(src)
    e=dict(env); e.update(ce)
    try: r=subprocess.run(cf+['-c',str(src),'-o',str(co)],capture_output=True,text=True,cwd=str(OBJ),env=e,timeout=120)
    except Exception: cmiss+=1; continue
    if r.returncode: cmiss+=1; continue
    e2=dict(env); e2.update(pre); e2['OBJTREE']=str(OBJ); e2['RUSTC_BOOTSTRAP']='1'; e2['RUST_MODFILE']=rel[:-len('_rust.rs')]
    r2=subprocess.run(rbase+['-A','warnings',f'--emit=obj={ro}','-o',str(ro),str(T/rel)],capture_output=True,text=True,cwd=str(OBJ),env=e2,timeout=180)
    if r2.returncode: none+=1; continue
    a=nm(co); b=nm(ro)
    if a is None or b is None: none+=1; continue
    if a==b: ident+=1
    else: diff+=1; det.append((rel,len(a),len(b),sorted(a-b)[:6],sorted(b-a)[:6]))
print('sample',len(pairs),'C_FAIL',cmiss,'RUST_FAIL',none,'IDENTICAL',ident,'DIFF',diff)
Path('/home/ubuntu/cobj_ledger2.txt').write_text('\n'.join(f'{r}\tC={x}\tR={y}\tonlyC={a}\tonlyR={b}' for r,x,y,a,b in det))
