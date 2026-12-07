import re
from pathlib import Path
root=Path('/home/ubuntu/kernel2')
files=[l.strip() for l in Path('/home/ubuntu/w18/gateS.txt').read_text().splitlines() if l.strip()]
pairs={'kref_init':'rust_helper_kref_init','list_empty':'rust_helper_list_empty','list_del_init':'rust_helper_list_del_init','kzalloc':'rust_helper_kzalloc'}
n=0
for rel in files:
    p=root/rel
    if not p.is_file(): continue
    t=p.read_text(errors='replace'); o=t
    for a,b in pairs.items():
        t=re.sub(r'(?<![\w:])'+a+r'(?=\s*\()', b, t)
        t=t.replace('bindings::'+b, 'bindings::'+b)
    if t!=o: p.write_text(t); n+=1
print('rewritten',n)
