#!/bin/sh
# Reproduce the wave-7 idr oracle/Rust differential run.
# Validation-only host harness; no kernel object is patched or substituted.
set -eu

REPO=${REPO:-/home/nixon/linux-kernel-rust-rewrite}
BUILD=${BUILD:-/home/nixon/kernel-build-env/build}
EVIDENCE=${EVIDENCE:-$REPO/evidence/source-reupgrade-wave7-20261229}
WORK=${WORK:-/tmp/idr-differential-repro}

cd "$REPO"
rm -rf "$WORK"
mkdir -p "$WORK" "$WORK/compile"

RUSTUP_TOOLCHAIN=1.100.1 python3 tools/compile_genuine_port.py \
    kernel-rust/lib/idr.c.rs "$WORK/compile" --verbose \
    > "$WORK/compile.log" 2>&1

cp "$WORK/compile/idr.c.o" "$WORK/idr-rust.o"
cp "$EVIDENCE/oracle-objects/idr.o" "$WORK/idr-oracle.o"

# Rename only the oracle's thirteen public idr/ida entry points.  Undefined
# externs deliberately keep their exact names so both sides bind to the same
# integrated provider objects.
objcopy \
 --redefine-sym idr_alloc_u32=oracle_idr_alloc_u32 \
 --redefine-sym idr_alloc=oracle_idr_alloc \
 --redefine-sym idr_alloc_cyclic=oracle_idr_alloc_cyclic \
 --redefine-sym idr_remove=oracle_idr_remove \
 --redefine-sym idr_find=oracle_idr_find \
 --redefine-sym idr_for_each=oracle_idr_for_each \
 --redefine-sym idr_get_next_ul=oracle_idr_get_next_ul \
 --redefine-sym idr_get_next=oracle_idr_get_next \
 --redefine-sym idr_replace=oracle_idr_replace \
 --redefine-sym ida_alloc_range=oracle_ida_alloc_range \
 --redefine-sym ida_find_first_range=oracle_ida_find_first_range \
 --redefine-sym ida_free=oracle_ida_free \
 --redefine-sym ida_destroy=oracle_ida_destroy \
 "$WORK/idr-oracle.o"

gcc -std=gnu11 -O2 -Wall -Wextra -Werror -fno-pie -fno-PIC \
    -c "$EVIDENCE/idr_differential.c" -o "$WORK/harness.o"

gcc -no-pie -Wl,--build-id=none -o "$WORK/idr_differential" \
    "$WORK/harness.o" "$WORK/idr-oracle.o" "$WORK/idr-rust.o" \
    "$BUILD/lib/xarray_rust.o" \
    "$BUILD/lib/radix_tree_rust.o" \
    "$BUILD/lib/radix_tree_support_rust.o" \
    -Wl,--wrap=idr_get_free \
    -Wl,--wrap=radix_tree_iter_replace \
    -Wl,--wrap=radix_tree_iter_tag_clear \
    -Wl,--wrap=radix_tree_delete_item \
    -Wl,--wrap=radix_tree_lookup \
    -Wl,--wrap=radix_tree_next_chunk \
    -Wl,--wrap=__radix_tree_lookup \
    -Wl,--wrap=radix_tree_tag_get \
    -Wl,--wrap=__radix_tree_replace \
    -Wl,--wrap=xa_find \
    -Wl,--wrap=xas_load \
    -Wl,--wrap=xas_store \
    -Wl,--wrap=xas_find \
    -Wl,--wrap=xas_find_marked \
    -Wl,--wrap=xas_nomem \
    -Wl,--wrap=xas_set_mark \
    -Wl,--wrap=xas_clear_mark

"$WORK/idr_differential" | tee "$WORK/differential.log"
sha256sum "$WORK/compile/idr.c.o" "$WORK/idr_differential" "$EVIDENCE/idr_differential.c" \
    > "$WORK/differential.sha256"
