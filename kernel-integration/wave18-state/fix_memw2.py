from pathlib import Path
p=Path('/home/ubuntu/linux-7.3.7/lib/memweight_rust.rs'); t=p.read_text()
t=t.replace('"Lud2: ud2"','"2: ud2"').replace('"Lend:"','"3:"')
t=t.replace('.long Lud2b - .','.long 2b - .').replace('.org Lendb + {size}','.org 3b + {size}')
p.write_text(t); print('ok')
