from pathlib import Path
p=Path('/home/ubuntu/linux-7.3.7/lib/once_rust.rs'); t=p.read_text()
old="""            key: bindings::static_key {
                enabled: bindings::atomic_t { counter: 1 },
            },"""
new="""            key: bindings::static_key {
                enabled: bindings::atomic_t { counter: 1 },
                ..unsafe { core::mem::zeroed() }
            },"""
if old in t:
    t=t.replace(old,new); p.write_text(t); print('patched')
else: print('pattern not found')
