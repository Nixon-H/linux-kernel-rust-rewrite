from pathlib import Path
h=Path('/home/ubuntu/linux-7.3.7/rust/bindings/bindings_helper.h'); t=h.read_text()
for inc in ['#include <crypto/nh.h>','#include <crypto/chacha.h>']:
    if inc not in t:
        t=t.rstrip('\n')+'\n'+inc+'\n'
h.write_text(t); print('ok')
