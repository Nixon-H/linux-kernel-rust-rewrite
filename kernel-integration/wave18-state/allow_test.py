from pathlib import Path
p=Path('/home/ubuntu/kernel2/lib/kunit/resource_rust.rs'); t=p.read_text()
if 'unsafe_op_in_unsafe_fn' not in t:
    t=t.replace('// SPDX-License-Identifier:','// SPDX-License-Identifier:') 
    t='#![allow(unsafe_op_in_unsafe_fn)]\n'+t
    p.write_text(t)
print('ok')
