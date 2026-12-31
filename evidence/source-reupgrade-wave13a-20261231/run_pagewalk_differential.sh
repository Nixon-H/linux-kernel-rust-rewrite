#!/bin/sh
set -eu
SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
RUST_OBJ=${1:-/tmp/pagewalk-compile-test/pagewalk.c.o}
ORACLE_OBJ=/home/nixon/kernel-build-env/build/mm/pagewalk.o
WORK=$(mktemp -d /tmp/pagewalk-diff.XXXXXX)
trap 'rm -rf "$WORK"' EXIT HUP INT TERM
cp "$ORACLE_OBJ" "$WORK/oracle.o"
cp "$RUST_OBJ" "$WORK/rust.o"
locals='walk_page_test process_vma_walk_lock pgd_none_or_clear_bad test_ti_thread_flag.constprop.0 p4d_offset walk_pte_range_inner walk_pgd_range __walk_page_range __rcu_read_unlock'
publics='walk_page_range_mm_unsafe walk_page_range walk_kernel_page_table_range_lockless walk_kernel_page_table_range walk_page_range_debug walk_page_range_vma_unsafe walk_page_range_vma walk_page_vma walk_page_mapping folio_walk_start'
for sym in $locals; do
  objcopy --globalize-symbol "$sym" "$WORK/oracle.o"
  objcopy --globalize-symbol "$sym" "$WORK/rust.o"
done
for sym in $locals $publics; do
  objcopy --redefine-sym "$sym=oracle_$sym" "$WORK/oracle.o"
done
gcc -O2 -Wall -Wextra -Werror -fno-omit-frame-pointer -no-pie \
  "$SCRIPT_DIR/pagewalk_differential.c" "$WORK/oracle.o" "$WORK/rust.o" -o "$WORK/pagewalk_differential"
set +e
"$WORK/pagewalk_differential" >"$WORK/stdout" 2>"$WORK/stderr"
rc=$?
set -e
cat "$WORK/stdout"
cat "$WORK/stderr"
echo harness-rc=$rc
exit "$rc"
