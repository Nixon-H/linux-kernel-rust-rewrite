from pathlib import Path
p=Path('/home/ubuntu/linux-7.3.7/lib/memweight_rust.rs'); t=p.read_text()
t=t.replace('"1: ud2"','"Lud2: ud2"')
t=t.replace('"2:"','"Lend:"')
t=t.replace('.long 1b - .','.long Lud2b - .')
t=t.replace('"2: \".org 2b + {size}"','')
t=t.replace('.org 2b + {size}','.org Lendb + {size}')
p.write_text(t); print('patched')
