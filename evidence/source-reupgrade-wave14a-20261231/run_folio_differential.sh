#!/bin/sh
# Build and run the host-only mm/folio differential harness.
# Usage: run_folio_differential.sh /path/to/localized/rust/folio.c.o
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
RUST_OBJ=${1:-/tmp/wave14a-folio-compile2/folio.c.o}
ORACLE_OBJ=/home/nixon/kernel-build-env/build/mm/folio.o
WORK=$(mktemp -d /tmp/folio-diff.XXXXXX)
if [ "${KEEP_FOLIO_WORK:-0}" = 1 ]; then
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

# x86 CLI/STI trap in user space.  The host model is single-threaded and has
# no interrupt delivery, so replacing only instruction-boundary CLI/STI bytes
# with same-length NOPs preserves every host-observable memory/event semantic
# while allowing exact surrounding machine code to execute.  Originals are
# never modified.
python3 - "$WORK/oracle.o" "$WORK/rust.o" <<'PY'
import re, subprocess, sys

def patch(path):
    wide = subprocess.check_output(['readelf', '-SW', path], text=True)
    text_off = None
    for line in wide.splitlines():
        if '] .text ' in line:
            parts = line.split()
            # [ 1] .text PROGBITS addr fileoff size ...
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

# Expose object-local implementation storage in copied objects only, then
# rename every visible oracle definition.  Machine-code references remain in
# the copied oracle; original objects are never modified.
STORAGE_SYMS="cpu_fbatches lru_add_drain_work has_work.0 lock.1 lru_drain_gen.2"
HIDDEN_SYMS="folio_expected_ref_count folio_order folio_nr_pages"
PUBLIC_SYMS="deactivate_file_folio folio_activate folio_add_lru folio_add_lru_vma __folio_batch_release folio_batch_remove_exceptionals folio_deactivate folio_mark_accessed folio_mark_lazyfree __folio_put folio_rotate_reclaimable folios_put_refs lru_add_drain lru_add_drain_all lru_add_drain_cpu lru_add_drain_cpu_zone lru_cache_disable lru_cache_drain_for_folio release_pages lru_disable_count"

for sym in $STORAGE_SYMS $HIDDEN_SYMS; do
    objcopy --globalize-symbol "$sym" "$WORK/oracle.o"
    objcopy --globalize-symbol "$sym" "$WORK/rust.o"
done
for sym in $STORAGE_SYMS $HIDDEN_SYMS $PUBLIC_SYMS; do
    objcopy --redefine-sym "$sym=oracle_$sym" "$WORK/oracle.o"
done

gcc -O2 -Wall -Wextra -Werror -fno-omit-frame-pointer -no-pie \
    "$SCRIPT_DIR/folio_differential.c" "$WORK/oracle.o" "$WORK/rust.o" \
    -o "$WORK/folio_differential"

set +e
"$WORK/folio_differential" > "$WORK/stdout.log" 2> "$WORK/stderr.log"
rc=$?
set -e
cat "$WORK/stdout.log"
cat "$WORK/stderr.log"
echo "harness-rc=$rc" >&2
exit "$rc"
