#!/bin/bash
# Build and run the host-only targeted mm/mmap differential harness.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
OUT=$(mktemp -d /tmp/mmap-targeted-diff.XXXXXX)
trap 'rm -rf "$OUT"' EXIT HUP INT TERM

ORACLE_OBJ=${1:-$HERE/oracle-objects/mmap-oracle.o}
RUST_OBJ=${2:-$BUILD/mm/mmap_rust.o}

cp "$ORACLE_OBJ" "$OUT/mmap-oracle.o"
cp "$RUST_OBJ" "$OUT/mmap-rust.o"

# Rename every globally defined oracle symbol in the host copy.  The oracle
# and genuine objects intentionally implement the same external ABI; host
# renaming is validation plumbing only and never feeds back into the kernel.
python3 - "$OUT/mmap-oracle.o" > "$OUT/rename-args.txt" <<'PY'
import subprocess, sys
obj = sys.argv[1]
out = subprocess.check_output(['nm', obj], text=True)
for line in out.splitlines():
    parts = line.split()
    if len(parts) >= 3 and parts[-2] in ('T', 'W', 'D', 'B', 'R'):
        sym = parts[-1]
        print(f'--redefine-sym={sym}=oracle_{sym}')
PY
if [ -s "$OUT/rename-args.txt" ]; then
    xargs -a "$OUT/rename-args.txt" objcopy "$OUT/mmap-oracle.o"
fi

# Expose selected translation-unit-local production helpers/state in host-only
# copies.  objcopy first renames the local symbol and then globalizes the
# renamed instance.  These aliases let the harness invoke exact production
# machine instructions and reset exact object-local once/param state.
python3 - "$OUT/mmap-oracle.o" "$OUT/mmap-rust.o" <<'PY'
import subprocess, sys

oracle, rust = sys.argv[1:3]
unit_map = {
    'vma_end_write_all': 'vma_end_write_all',
    'mmap_write_lock': 'mmap_write_lock',
    'mmap_write_lock_killable': 'mmap_write_lock_killable',
    'mmap_write_unlock': 'mmap_write_unlock',
    'vm_start_gap': 'vm_start_gap',
    'mt_clear_in_rcu': 'mt_clear_in_rcu',
    'vm_unacct_memory': 'vm_unacct_memory',
    '__do_sys_brk': '__do_sys_brk',
    'special_mapping_vmops': 'special_mapping_vmops',
    'ignore_rlimit_data': 'ignore_rlimit_data',
    '__already_done.1': 'remap_once',
    '__already_done.2': 'may_expand_once',
}
for obj, prefix in ((oracle, 'oracle_unit_'), (rust, 'rust_unit_')):
    text = subprocess.check_output(['nm', '-a', obj], text=True)
    have = {line.split()[-1] for line in text.splitlines() if line.split()}
    for src, dst in unit_map.items():
        if src not in have:
            raise SystemExit(f'missing local symbol {src} in {obj}')
        target = prefix + dst
        subprocess.check_call([
            'objcopy',
            f'--redefine-sym={src}={target}',
            f'--globalize-symbol={target}',
            obj,
        ])
PY

gcc -O2 -Wall -Wextra -fno-omit-frame-pointer -fno-pie -no-pie \
    -Wl,-z,noexecstack \
    "$HERE/mmap_targeted_differential.c" \
    "$OUT/mmap-oracle.o" "$OUT/mmap-rust.o" \
    -o "$OUT/mmap_targeted_differential"

if [ "${MMAP_DIFF_TRACE_DIR:-}" ]; then
    mkdir -p "$MMAP_DIFF_TRACE_DIR"
    MMAP_DIFF_ORACLE_TRACE="$OUT/oracle.trace" \
    MMAP_DIFF_RUST_TRACE="$OUT/rust.trace" \
        "$OUT/mmap_targeted_differential"
    cp "$OUT/oracle.trace" "$MMAP_DIFF_TRACE_DIR/oracle.trace"
    cp "$OUT/rust.trace" "$MMAP_DIFF_TRACE_DIR/rust.trace"
else
    "$OUT/mmap_targeted_differential"
fi
