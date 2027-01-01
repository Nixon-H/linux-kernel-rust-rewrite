#!/bin/bash
# Build and run the host-only targeted mm/vma differential harness.
# Usage: run_vma_targeted_differential.sh [/path/to/vma.c.o]
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
OUT=$(mktemp -d /tmp/vma-targeted-diff.XXXXXX)
trap 'rm -rf "$OUT"' EXIT HUP INT TERM

if [ "${1:-}" ]; then
    RUST_OBJ=$1
else
    python3 "$ROOT/tools/compile_genuine_port.py" \
        "$ROOT/kernel-rust/mm/vma.c.rs" "$OUT" >/dev/null
    RUST_OBJ=$OUT/vma.c.o
fi
ORACLE_OBJ=$BUILD/mm/vma.o

cp "$ORACLE_OBJ" "$OUT/vma-oracle.o"
cp "$RUST_OBJ" "$OUT/vma-rust.o"

# Rename every globally defined oracle symbol in the host copy.  The oracle
# and genuine objects intentionally implement the same external ABI; host
# renaming is validation plumbing only and never feeds back into the kernel.
python3 - "$OUT/vma-oracle.o" > "$OUT/rename-args.txt" <<'PY'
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
    xargs -a "$OUT/rename-args.txt" objcopy "$OUT/vma-oracle.o"
fi


# Expose selected oracle-local exact-name helpers in host-only copies.  The
# operation order matters: objcopy must first rename the local symbol and then
# globalize the renamed instance.  These aliases let the harness invoke the
# same production machine instructions directly; they never alter the objects
# used in the kernel build.
UNIT_SYMS="\
__linear_anon_page_index \
vma_is_fork_child \
is_shared_maywrite \
vma_is_shared_writable \
vma_fs_can_writeback \
test_ti_thread_flag \
signal_pending \
security_vm_enough_memory_mm \
vm_unacct_memory \
vma_end_write_all \
vma_start_write \
vma_mark_detached \
"
for sym in $UNIT_SYMS; do
    objcopy \
        --redefine-sym="$sym=oracle_unit_${sym##__}" \
        --globalize-symbol="oracle_unit_${sym##__}" \
        "$OUT/vma-oracle.o"
    objcopy \
        --redefine-sym="$sym=rust_unit_${sym##__}" \
        --globalize-symbol="rust_unit_${sym##__}" \
        "$OUT/vma-rust.o"
done

gcc -O2 -Wall -Wextra -fno-omit-frame-pointer -fno-pie -no-pie \
    -Wl,-z,noexecstack \
    "$HERE/vma_targeted_differential.c" \
    "$OUT/vma-oracle.o" "$OUT/vma-rust.o" \
    -o "$OUT/vma_targeted_differential"

if [ "${VMA_DIFF_TRACE_DIR:-}" ]; then
    mkdir -p "$VMA_DIFF_TRACE_DIR"
    VMA_DIFF_ORACLE_TRACE="$OUT/oracle.trace" \
    VMA_DIFF_RUST_TRACE="$OUT/rust.trace" \
        "$OUT/vma_targeted_differential"
    cp "$OUT/oracle.trace" "$VMA_DIFF_TRACE_DIR/oracle.trace"
    cp "$OUT/rust.trace" "$VMA_DIFF_TRACE_DIR/rust.trace"
else
    "$OUT/vma_targeted_differential"
fi
