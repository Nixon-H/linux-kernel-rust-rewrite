import ast,re,subprocess,sys
from pathlib import Path
T=Path('/home/ubuntu/linux-7.3.7')
led=Path('/home/ubuntu/cobj_ledger2.txt').read_text().splitlines()
changed=0; files=0
for line in led:
    m=re.match(r'(\S+_rust\.rs)\tC=(\d+)\tR=(\d+)\tonlyC=(\[.*?\])\tonlyR=(\[.*?\])(\t|$)',line)
    if not m: continue
    rel=m.group(1); onlyC=ast.literal_eval(m.group(4)); onlyR=ast.literal_eval(m.group(5))
    if not onlyC or not onlyR: continue
    target=[]; 
    for c in onlyC:
        if any(c in r and r.startswith('_RN') for r in onlyR): target.append(c)
    if not target: continue
    p=T/rel; s=p.read_text(errors='surrogateescape'); orig=s; n=0
    for name in target:
        # add no_mangle before definition if missing
        pat=re.compile(r'(^[ \t]*)(?!#\[no_mangle\])((?:pub\s+)?(?:unsafe\s+)?(?:extern\s+"C"\s+)?(?:fn|static(?:\s+mut)?)\s+'+re.escape(name)+r'\b)',re.M)
        def rep(mm):
            nonlocal_dummy=None
            return mm.group(1)+'#[no_mangle]\n'+mm.group(1)+mm.group(2)
        # avoid double adding: check preceding line
        lines=s.splitlines(True); out=[]; added=0
        for i,l in enumerate(lines):
            if re.search(r'\b(?:fn|static(?:\s+mut)?)\s+'+re.escape(name)+r'\b',l) and not l.lstrip().startswith('//'):
                prev=out[-1] if out else ''
                if '#[no_mangle]' not in prev:
                    out.append('#[no_mangle]\n'); added+=1
            out.append(l)
        s=''.join(out); n+=added
    if n:
        p.write_text(s,errors='surrogateescape')
        r=subprocess.run(['python3','/home/ubuntu/compile_one.py',rel],capture_output=True,text=True,timeout=320)
        if not (r.stdout.strip().splitlines()[:1]==['OK']):
            p.write_text(orig,errors='surrogateescape')
        else:
            changed+=n; files+=1
print('files_fixed',files,'symbols_added',changed)
