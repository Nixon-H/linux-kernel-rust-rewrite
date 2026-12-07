from pathlib import Path
p=Path('/home/ubuntu/kernel2/crypto/asymmetric_keys/signature_rust.rs'); t=p.read_text()
t=t.replace('(*key).payload.data[0]','(*key).__bindgen_anon_4.payload.data[0]')
t=t.replace('(*key).type_ as *const _','(*key).__bindgen_anon_3.__bindgen_anon_1.type_ as *const _')
p.write_text(t); print('patched')
