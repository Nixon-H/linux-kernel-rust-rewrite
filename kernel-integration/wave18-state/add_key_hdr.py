from pathlib import Path
h=Path('/home/ubuntu/kernel2/rust/bindings/bindings_helper.h'); t=h.read_text()
for a in ['#include <linux/key.h>','#include <keys/asymmetric-subtype.h>','#include <crypto/public_key.h>']:
    if a not in t: t=t.rstrip('\n')+'\n'+a+'\n'
h.write_text(t); print('ok')
