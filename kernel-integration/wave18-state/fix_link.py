import re
from pathlib import Path
files=attrs=stripped=0
for root in (Path('/home/ubuntu/kernel2c'), Path('/home/ubuntu/kernel2')):
    for p in root.rglob('*_rust.rs'):
        try: t=p.read_text(errors='replace')
        except Exception: continue
        orig=t
        # drop invalid export attribute
        if '#[export]' in t:
            t='\n'.join(l for l in t.splitlines() if l.strip()!='#[export]')+'\n'; stripped+=1
        out=[]; changed=False
        for l in t.splitlines():
            m=re.match(r'^(\s*)(pub\s+(?:unsafe\s+)?extern\s+"C"\s+fn\b)', l)
            if m and not (out and out[-1].strip()=='#[no_mangle]'):
                out.append(m.group(1)+'#[no_mangle]'); attrs+=1; changed=True
            out.append(l)
        t2='\n'.join(out)+'\n'
        if t2!=orig:
            p.write_text(t2); files+=1
print('files',files,'mangle',attrs,'export_stripped',stripped)
