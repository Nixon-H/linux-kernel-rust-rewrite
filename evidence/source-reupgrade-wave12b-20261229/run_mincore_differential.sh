#!/bin/sh
# Build and run the host-only mm/mincore differential harness.
# Usage: run_mincore_differential.sh /path/to/rust/mincore.c.o
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
RUST_OBJ=${1:-/tmp/wave12b-mincore-compile/mincore.c.o}
ORACLE_OBJ=/home/nixon/kernel-build-env/build/mm/mincore.o
WORK=$(mktemp -d /tmp/mincore-diff.XXXXXX)
trap 'rm -rf "$WORK"' EXIT HUP INT TERM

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

# Export oracle-local callbacks in copied objects only so the harness can
# invoke exact machine code directly.  Rename all oracle-visible definitions;
# original artifacts remain untouched.
for sym in softleaf_from_pte __mincore_unmapped_range mincore_unmapped_range \
           mincore_pte_range mincore_pud_entry mincore_hugetlb mincore_walk_ops; do
    objcopy --globalize-symbol "$sym" "$WORK/oracle.o"
    objcopy --globalize-symbol "$sym" "$WORK/rust.o"
done
for sym in softleaf_from_pte __mincore_unmapped_range mincore_unmapped_range \
           mincore_pte_range mincore_pud_entry mincore_hugetlb mincore_walk_ops \
           __x64_sys_mincore; do
    objcopy --redefine-sym "$sym=oracle_$sym" "$WORK/oracle.o"
done

# Perform the boot-time USER_PTR_MAX runtime-constant patch in both copies.
python3 "$SCRIPT_DIR/patch_mincore_access_const.py" 00007ffffffff000 \
    "$WORK/oracle.o" "$WORK/rust.o" > "$WORK/patch.log"

gcc -O2 -Wall -Wextra -Werror -fno-omit-frame-pointer -pthread -no-pie \
    "$SCRIPT_DIR/mincore_differential.c" "$WORK/oracle.o" "$WORK/rust.o" \
    -o "$WORK/mincore_differential"

set +e
"$WORK/mincore_differential" > "$WORK/stdout.log" 2> "$WORK/stderr.log"
rc=$?
set -e
cat "$WORK/patch.log"
cat "$WORK/stdout.log"
cat "$WORK/stderr.log"
exit "$rc"
