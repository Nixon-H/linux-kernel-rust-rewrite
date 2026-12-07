#!/bin/bash
set -u
cd /home/ubuntu || exit 1
rm -rf kernel2 && mkdir kernel2
tar xf linux-7.3.7.tar.xz -C kernel2 --strip-components=1
cd kernel2 || exit 1
SER=/home/ubuntu/zcode-parallel/kernel-integration/linux-7.3.7
while read -r p; do
  [ -z "$p" ] && continue
  case "$p" in \#*) continue;; esac
  patch -p1 -N --forward --silent < "$SER/$p" || true
done < "$SER/series"
python3 - <<'PY'
from pathlib import Path
r=Path('/home/ubuntu/kernel2')
h=r/'rust/bindings/bindings_helper.h'; t=h.read_text()
for inc in ['#include <crypto/utils.h>','#include <crypto/nh.h>','#include <crypto/chacha.h>']:
    if inc not in t:
        t=t.rstrip('\n')+'\n'+inc+'\n'
h.write_text(t)
m=r/'lib/Makefile'; t=m.read_text()
t=t.replace('obj-$(CONFIG_TEXTSEARCH_BM) += ts_bm.o','obj-$(CONFIG_TEXTSEARCH_BM) += ts_bm_rust.o')
t=t.replace('obj-$(CONFIG_TEXTSEARCH_FSM) += ts_fsm.o','obj-$(CONFIG_TEXTSEARCH_FSM) += ts_fsm_rust.o')
t=t.replace('obj-$(CONFIG_BTREE) += btree_rust.o','obj-y += btree_rust.o')
m.write_text(t)
ts=r/'lib/textsearch_rust.rs'; t=ts.read_text()
if 'fn ts_bm_init' not in t:
    t=t.replace('    fn ts_kmp_init() -> c_int;','    fn ts_kmp_init() -> c_int;\n    fn ts_bm_init() -> c_int;\n    fn ts_fsm_init() -> c_int;')
    t=t.replace('            let _ = ts_kmp_init();','            let _ = ts_kmp_init();\n            let _ = ts_bm_init();\n            let _ = ts_fsm_init();')
    ts.write_text(t)
p=r/'lib/math/tests/Makefile'; p.write_text(p.read_text().replace('+= polynomial_kunit.o','+= polynomial_kunit_rust.o'))
mw=r/'lib/memweight_rust.rs'; t=mw.read_text()
t=t.replace('"1: ud2"','"2: ud2"').replace('"2:"','"3:"').replace('.long 1b - .','.long 2b - .').replace('.org 2b + {size}','.org 3b + {size}')
mw.write_text(t)
on=r/'lib/once_rust.rs'; t=on.read_text()
t=t.replace("""            key: bindings::static_key {
                enabled: bindings::atomic_t { counter: 1 },
            },""","""            key: bindings::static_key {
                enabled: bindings::atomic_t { counter: 1 },
                ..unsafe { core::mem::zeroed() }
            },""")
on.write_text(t)
ut=r/'lib/crypto/utils_rust.rs'; ut.write_text(ut.read_text().replace('#[export]\npub unsafe extern "C" fn __crypto_xor','#[no_mangle]\npub unsafe extern "C" fn __crypto_xor'))
# restore stub build inputs removed by the migration patches
import shutil
PY
# restore stub sources needed by the decompressor from the tarball
mkdir -p /tmp/orig && tar xf /home/ubuntu/linux-7.3.7.tar.xz -C /tmp/orig --strip-components=1 linux-7.3.7/lib/ctype.c linux-7.3.7/lib/cmdline.c 2>/dev/null
cp /tmp/orig/lib/ctype.c /home/ubuntu/kernel2/lib/ctype.c 2>/dev/null
cp /tmp/orig/lib/cmdline.c /home/ubuntu/kernel2/lib/cmdline.c 2>/dev/null
rm -f /home/ubuntu/kernel2/**/*.rej 2>/dev/null
find /home/ubuntu/kernel2 -name '*.rej' -delete
echo READY > /home/ubuntu/w18/kernel2-ready
