import re,subprocess,os
from pathlib import Path
T=Path('/home/ubuntu/linux-7.3.7'); B=T/'rust/bindings/bindings_helper.h'; OBJ=Path('/home/ubuntu/kbuild')
env=dict(os.environ); env['PATH']='/home/ubuntu/.cargo/bin:'+env.get('PATH',''); env['LIBCLANG_PATH']='/usr/lib/llvm-18/lib'
removed=[]
for i in range(80):
    r=subprocess.run(['make',f'O={OBJ}','-j8','prepare'],capture_output=True,text=True,cwd=str(T),env=env)
    if r.returncode==0:
        print('CLEAN after',i,flush=True); break
    log=r.stdout+r.stderr
    hdrs=set(re.findall(r'(/home/ubuntu/linux-7\.3\.7/(?:include|arch/x86/include)/[^\s:]+\.h):\d+:\d+: error',log))
    s=B.read_text(); changed=False
    for full in hdrs:
        rel=full.split('/include/',1)[1] if '/include/' in full else full
        for cand in (rel, rel[len('arch/x86/'):] if rel.startswith('arch/x86/') else rel):
            pat=f'#include <{cand}>'
            if pat in s:
                s=s.replace(pat+'\n','').replace(pat,''); removed.append(cand); changed=True
    if not changed:
        # transitive: remove direct includes whose header references the failing header
        s=B.read_text(); incs=re.findall(r'#include <([^>]+)>',s); rem2=[]
        for full in hdrs:
            base=full.rsplit('/',1)[-1]
            key='/'.join(full.split('/include/',1)[-1].split('/')[-2:])
            for inc in incs:
                hp=(T/'include'/inc)
                if not hp.is_file(): hp=T/'arch/x86/include'/inc
                try: t=hp.read_text(errors='ignore')
                except Exception: continue
                if key in t:
                    s=s.replace(f'#include <{inc}>\n','').replace(f'#include <{inc}>',''); rem2.append(inc)
        if rem2:
            B.write_text(s); removed.extend(rem2); print('removed parents',rem2[:3],flush=True); continue
        print('STUCK', list(hdrs)[:4],flush=True); break
    B.write_text(s)
print('removed_count',len(removed),flush=True)
Path('/home/ubuntu/clean_bh.done').write_text('\n'.join(removed))
