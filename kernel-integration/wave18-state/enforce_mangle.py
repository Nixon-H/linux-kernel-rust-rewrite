import re, sys
from pathlib import Path
roots=[Path(p) for p in sys.argv[1:]] or [Path('/home/ubuntu/kernel2c')]
tot=0; files=0
for root in roots:
    for p in root.rglob('*_rust.rs'):
        try: t=p.read_text(errors='replace')
        except Exception: continue
        if 'extern "C" fn' not in t: continue
        lines=t.splitlines(); out=[]; changed=False
        for l in lines:
            m=re.match(r'^(\s*)(pub\s+(?:unsafe\s+)?extern\s+"C"\s+fn\b)', l)
            if m and not (out and out[-1].strip()=='#[no_mangle]'):
                out.append(m.group(1)+'#[no_mangle]'); tot+=1; changed=True
            out.append(l)
        if changed:
            p.write_text('\n'.join(out)+'\n'); files+=1
print('files', files, 'attributes', tot)
