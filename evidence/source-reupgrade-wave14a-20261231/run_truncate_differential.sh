#!/bin/sh
# Build and run the host-only mm/truncate differential harness.
# Usage: run_truncate_differential.sh /path/to/localized/rust/truncate.c.o
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
RUST_OBJ=${1:-/tmp/wave14a-compile/truncate-fix/truncate.c.o}
ORACLE_OBJ=/home/nixon/kernel-build-env/build/mm/truncate.o
WORK=$(mktemp -d /tmp/truncate-diff.XXXXXX)
if [ "${KEEP_TRUNCATE_WORK:-0}" = 1 ]; then
    echo "work=$WORK" >&2
else
    trap 'rm -rf "$WORK"' EXIT HUP INT TERM
fi

if [ ! -r "$RUST_OBJ" ]; then
    echo "missing Rust object: $RUST_OBJ" >&2
    exit 2
fi
if [ ! -r "$ORACLE_OBJ" ]; then
    echo "missing oracle object: $ORACLE_OBJ" >&2
    exit 2
fi

cp "$ORACLE_OBJ" "$WORK/oracle.o"
cp "$RUST_OBJ" "$WORK/rust.o"

# No CLI/STI sites are expected in the active truncate objects, but use the
# same user-mode patching discipline as the folio harness if future compiler
# inlining introduces one.  Only copied objects are modified.
python3 - "$WORK/oracle.o" "$WORK/rust.o" <<'PY'
import re, subprocess, sys

def patch(path):
    wide = subprocess.check_output(['readelf', '-SW', path], text=True)
    text_off = None
    for line in wide.splitlines():
        if '] .text ' in line:
            parts = line.split()
            text_off = int(parts[5], 16)
            break
    if text_off is None:
        raise SystemExit(f'no .text section in {path}')
    dis = subprocess.check_output(['objdump', '-d', '--no-show-raw-insn', path], text=True)
    sites = []
    for line in dis.splitlines():
        m = re.match(r'\s*([0-9a-f]+):\s+(cli|sti)\s*$', line)
        if m:
            sites.append((int(m.group(1), 16), m.group(2)))
    with open(path, 'r+b') as f:
        for addr, op in sites:
            f.seek(text_off + addr)
            old = f.read(1)
            want = b'\xfa' if op == 'cli' else b'\xfb'
            if old != want:
                raise SystemExit(f'{path}: {op}@{addr:x} byte {old.hex()} != {want.hex()}')
            f.seek(text_off + addr)
            f.write(b'\x90')
    print(f'{path}: patched {len(sites)} user-mode irq instructions')

for path in sys.argv[1:]:
    patch(path)
PY

PUBLIC_SYMS="folio_invalidate folio_unmap_invalidate generic_error_remove_folio invalidate_inode_pages2 invalidate_inode_pages2_range invalidate_mapping_pages mapping_evict_folio mapping_try_invalidate pagecache_isize_extended truncate_inode_folio truncate_inode_pages truncate_inode_pages_final truncate_inode_pages_range truncate_inode_partial_folio truncate_pagecache truncate_pagecache_range truncate_setsize"
for sym in $PUBLIC_SYMS; do
    objcopy --redefine-sym "$sym=oracle_$sym" "$WORK/oracle.o"
done

gcc -O2 -Wall -Wextra -Werror -fno-omit-frame-pointer -no-pie \
    "$SCRIPT_DIR/truncate_differential.c" "$WORK/oracle.o" "$WORK/rust.o" \
    -o "$WORK/truncate_differential"

set +e
"$WORK/truncate_differential" > "$WORK/stdout.log" 2> "$WORK/stderr.log"
rc=$?
set -e
cat "$WORK/stdout.log"
cat "$WORK/stderr.log"
echo "harness-rc=$rc" >&2
exit "$rc"
