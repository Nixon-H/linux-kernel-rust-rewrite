from pathlib import Path
p=Path('/home/ubuntu/kernel2/lib/kunit/resource_rust.rs'); t=p.read_text()
t=t.replace('#![allow(unsafe_op_in_unsafe_fn)]\n','')
p.write_text(t); print('reverted')
