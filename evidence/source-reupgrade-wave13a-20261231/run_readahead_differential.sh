#!/bin/sh
# Build and run the host-only mm/readahead differential harness.
# Usage: run_readahead_differential.sh /path/to/rust/readahead.c.o
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
RUST_OBJ=${1:-/tmp/readahead-compile-test/readahead.c.o}
ORACLE_OBJ=/home/nixon/kernel-build-env/build/mm/readahead.o
WORK=$(mktemp -d /tmp/readahead-diff.XXXXXX)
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

# Export oracle-local implementation pieces in copied objects only so the
# harness can invoke exact machine code directly.  Rename every visible oracle
# implementation definition; originals are never modified.
LOCAL_SYMS="do_page_cache_ra folio_put ractl_alloc_folio.constprop.0 readahead_folio read_pages"
PUBLIC_SYMS="file_ra_state_init force_page_cache_ra page_cache_ra_order page_cache_ra_unbounded page_cache_sync_ra page_cache_async_ra ksys_readahead __x64_sys_readahead readahead_expand"
for sym in $LOCAL_SYMS; do
    objcopy --globalize-symbol "$sym" "$WORK/oracle.o"
    objcopy --globalize-symbol "$sym" "$WORK/rust.o"
done
for sym in $LOCAL_SYMS $PUBLIC_SYMS; do
    objcopy --redefine-sym "$sym=oracle_$sym" "$WORK/oracle.o"
done

gcc -O2 -Wall -Wextra -Werror -fno-omit-frame-pointer -no-pie \
    "$SCRIPT_DIR/readahead_differential.c" "$WORK/oracle.o" "$WORK/rust.o" \
    -o "$WORK/readahead_differential"

set +e
"$WORK/readahead_differential" > "$WORK/stdout.log" 2> "$WORK/stderr.log"
rc=$?
set -e
cat "$WORK/stdout.log"
cat "$WORK/stderr.log"
echo "harness-rc=$rc" >&2
exit "$rc"
