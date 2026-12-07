#!/usr/bin/env python3
"""Normalize the clean k2c tree so the verified Rust set (vlist.txt) is
actually referenced by Makefiles, independent of local patch-hunk drift.

Steps:
 1. Ensure every verified _rust.rs exists in k2c (copy from drafts store if the
    patch that should have created it failed to apply).
 2. Drop all stale `# gate-*` injection lines (never trusted) and remove .rej.
 3. In the owning Makefile, replace `<stem>.o` with `<stem>_rust.o` for each
    verified file, then de-duplicate identical lines.
 4. Re-apply the small in-tree fixes that earlier setup needed.
 5. Report how many verified files now have a live Makefile reference.
"""
import re
import shutil
import tarfile
from pathlib import Path

K2 = Path('/home/ubuntu/kernel2')     # drafts store (content source)
K2C = Path('/home/ubuntu/kernel2c')   # clean series-applied tree
VLIST = Path('/home/ubuntu/w18/vlist.txt')
TAR = Path('/home/ubuntu/linux-7.3.7.tar.xz')

ver = [l.strip() for l in VLIST.read_text().splitlines() if l.strip()]

# 1. content
copied, kept, missing_src = [], [], []
for rs in ver:
    src, dst = K2 / rs, K2C / rs
    if not src.is_file():
        missing_src.append(rs)
        continue
    if not dst.is_file():
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dst)
        copied.append(rs)
    else:
        kept.append(rs)
(Path('/home/ubuntu/w18') / 'k2c_copy.log').write_text(
    'copied %d\nkept %d\nmissing_src %d\n%s\n' %
    (len(copied), len(kept), len(missing_src), '\n'.join(missing_src)))

# 2. scrub rejects and gate lines
for rej in K2C.rglob('*.rej'):
    rej.unlink()

def owning_makefile(rs_rel):
    d = (K2C / rs_rel).parent
    while True:
        mk = d / 'Makefile'
        if mk.is_file():
            return mk
        if d == K2C:
            return None
        d = d.parent

gate = re.compile(r'^obj-(?:y|\$\([^)]*\))\s*\+=\s*\S+#\s*gate-\w+\s*$')
norm = 0
for rs in ver:
    if rs in missing_src:
        continue
    stem = rs[:-len('_rust.rs')]
    name = Path(stem).name
    mk = owning_makefile(rs)
    if mk is None:
        continue
    t = mk.read_text(errors='replace')
    lines = [l for l in t.splitlines() if not gate.match(l)]
    t2 = '\n'.join(lines) + ('\n' if lines else '')
    t2 = re.sub(r'(?<![A-Za-z0-9_.-])' + re.escape(name) + r'\.o(?![A-Za-z0-9_.-])',
                name + '_rust.o', t2)
    out, seen = [], set()
    for l in t2.splitlines():
        if l in seen and re.match(r'^obj-', l):
            continue
        seen.add(l)
        out.append(l)
    t3 = '\n'.join(out) + '\n'
    if t3 != t:
        mk.write_text(t3)
        norm += 1

# 3. known in-tree fixes (same as the historical setup script, idempotent)
h = K2C / 'rust/bindings/bindings_helper.h'
t = h.read_text()
for inc in ['#include <crypto/utils.h>', '#include <crypto/nh.h>', '#include <crypto/chacha.h>',
            '#include <linux/rtc.h>', '#include <linux/pps_kernel.h>',
            '#include "../../drivers/gpu/drm/i915/i915_drv.h"']:
    if inc not in t:
        t = t.rstrip('\n') + '\n' + inc + '\n'
h.write_text(t)

rmk = K2C / 'rust/Makefile'
t = rmk.read_text()
old = 'bindgen_c_flags_final = $(bindgen_c_flags_lto) -fno-builtin -D__BINDGEN__\n'
new = ('bindgen_c_flags_final = $(bindgen_c_flags_lto) -fno-builtin -D__BINDGEN__ \\\n'
       '\t-I$(srctree)/drivers/gpu/drm/i915 -I$(srctree)/drivers/gpu/drm/i915/display\n')
if old in t:
    rmk.write_text(t.replace(old, new))

libmk = K2C / 'lib/Makefile'
t = libmk.read_text()
for a, b in [
    ('obj-$(CONFIG_TEXTSEARCH_BM) += ts_bm.o', 'obj-$(CONFIG_TEXTSEARCH_BM) += ts_bm_rust.o'),
    ('obj-$(CONFIG_TEXTSEARCH_FSM) += ts_fsm.o', 'obj-$(CONFIG_TEXTSEARCH_FSM) += ts_fsm_rust.o'),
    ('obj-$(CONFIG_BTREE) += btree_rust.o', 'obj-y += btree_rust.o'),
]:
    t = t.replace(a, b)
libmk.write_text(t)

ts = K2C / 'lib/textsearch_rust.rs'
if ts.is_file():
    t = ts.read_text()
    if 'fn ts_bm_init' not in t:
        t = t.replace('    fn ts_kmp_init() -> c_int;',
                      '    fn ts_kmp_init() -> c_int;\n    fn ts_bm_init() -> c_int;\n    fn ts_fsm_init() -> c_int;')
        t = t.replace('            let _ = ts_kmp_init();',
                      '            let _ = ts_kmp_init();\n            let _ = ts_bm_init();\n            let _ = ts_fsm_init();')
        ts.write_text(t)

pmk = K2C / 'lib/math/tests/Makefile'
if pmk.is_file():
    pmk.write_text(pmk.read_text().replace('+= polynomial_kunit.o', '+= polynomial_kunit_rust.o'))

mw = K2C / 'lib/memweight_rust.rs'
if mw.is_file():
    t = mw.read_text()
    t = t.replace('"1: ud2"', '"2: ud2"').replace('"2:"', '"3:"').replace(
        '.long 1b - .', '.long 2b - .').replace('.org 2b + {size}', '.org 3b + {size}')
    mw.write_text(t)

on = K2C / 'lib/once_rust.rs'
if on.is_file():
    t = on.read_text()
    t = t.replace("""            key: bindings::static_key {
                enabled: bindings::atomic_t { counter: 1 },
            },""", """            key: bindings::static_key {
                enabled: bindings::atomic_t { counter: 1 },
                ..unsafe { core::mem::zeroed() }
            },""")
    on.write_text(t)

ut = K2C / 'lib/crypto/utils_rust.rs'
if ut.is_file():
    ut.write_text(ut.read_text().replace('#[export]\npub unsafe extern "C" fn __crypto_xor',
                                          '#[no_mangle]\npub unsafe extern "C" fn __crypto_xor'))

# restore build inputs that migration patches removed but the decompressor needs
with tarfile.open(TAR) as tf:
    for m in ['lib/ctype.c', 'lib/cmdline.c']:
        rel = 'linux-7.3.7/' + m
        dst = K2C / m
        if not dst.is_file():
            try:
                src = tf.extractfile(rel)
            except KeyError:
                continue
            if src:
                dst.write_bytes(src.read())

# 4. audit
refs = 0
unref = []
for rs in ver:
    stem = rs[:-len('_rust.rs')]
    name = Path(stem).name
    mk = owning_makefile(rs)
    hit = bool(mk and re.search(r'(?<![A-Za-z0-9_.-])' + re.escape(name) + r'_rust\.o(?![A-Za-z0-9_.-])',
                                mk.read_text(errors='replace')))
    if hit:
        refs += 1
    else:
        unref.append(rs)
Path('/home/ubuntu/w18/k2c_unref.txt').write_text('\n'.join(unref) + '\n')
print('verified', len(ver), 'makefiles_normalized', norm, 'refs', refs, 'unref', len(unref),
      'copied', len(copied), 'missing_src', len(missing_src))
