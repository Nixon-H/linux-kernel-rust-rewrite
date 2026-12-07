from pathlib import Path
p=Path('/home/ubuntu/linux-7.3.7/lib/crypto/utils_rust.rs'); t=p.read_text()
t=t.replace('#[export]\npub unsafe extern "C" fn __crypto_xor','#[no_mangle]\npub unsafe extern "C" fn __crypto_xor')
p.write_text(t); print('ok')
