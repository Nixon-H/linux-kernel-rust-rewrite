import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2')
files=[l.strip() for l in Path('/home/ubuntu/w18/gateS.txt').read_text().splitlines() if l.strip()]
n=0
for rel in files:
    p=root/rel
    if not p.is_file(): continue
    t=p.read_text(errors='replace')
    if '__LOG_PREFIX' in t: continue
    if not re.search(r'\b(pr_info!|pr_err!|pr_warn!|pr_debug!|pr_notice!|pr_crit!|dev_info!|dev_err!|dev_warn!|dev_dbg!)', t): continue
    name=p.stem[:-5] if p.stem.endswith('_rust') else p.stem
    prefix='const __LOG_PREFIX: &[u8] = b"%s\\0";\n\n' % name.replace('"','')
    lines=t.splitlines(keepends=True); idx=0
    for i,l in enumerate(lines[:25]):
        if l.startswith('use ') or l.startswith('//!') or l.startswith('// SPDX') or l.strip()=='':
            idx=i+1
    p.write_text(''.join(lines[:idx])+prefix+''.join(lines[idx:])); n+=1
print('fixed',n)
