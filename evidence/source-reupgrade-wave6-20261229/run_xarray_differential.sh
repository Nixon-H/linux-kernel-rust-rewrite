#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust xarray
# object in a host harness.  Validation-only tooling; neither the harness nor
# the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/xarray-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/xarray.c.rs" "$OUT" >/dev/null
cp "$HERE/oracle-objects/xarray.o" "$OUT/xarray-oracle.o"
objcopy \
    --redefine-sym xas_load=oracle_xas_load \
    --redefine-sym xas_destroy=oracle_xas_destroy \
    --redefine-sym xas_nomem=oracle_xas_nomem \
    --redefine-sym xas_create_range=oracle_xas_create_range \
    --redefine-sym xas_store=oracle_xas_store \
    --redefine-sym xas_get_mark=oracle_xas_get_mark \
    --redefine-sym xas_set_mark=oracle_xas_set_mark \
    --redefine-sym xas_clear_mark=oracle_xas_clear_mark \
    --redefine-sym xas_init_marks=oracle_xas_init_marks \
    --redefine-sym xas_split_alloc=oracle_xas_split_alloc \
    --redefine-sym xas_split=oracle_xas_split \
    --redefine-sym xas_try_split_min_order=oracle_xas_try_split_min_order \
    --redefine-sym xas_try_split=oracle_xas_try_split \
    --redefine-sym xas_pause=oracle_xas_pause \
    --redefine-sym __xas_prev=oracle___xas_prev \
    --redefine-sym __xas_next=oracle___xas_next \
    --redefine-sym xas_find=oracle_xas_find \
    --redefine-sym xas_find_marked=oracle_xas_find_marked \
    --redefine-sym xas_find_conflict=oracle_xas_find_conflict \
    --redefine-sym xa_load=oracle_xa_load \
    --redefine-sym __xa_erase=oracle___xa_erase \
    --redefine-sym xa_erase=oracle_xa_erase \
    --redefine-sym __xa_store=oracle___xa_store \
    --redefine-sym xa_store=oracle_xa_store \
    --redefine-sym __xa_cmpxchg=oracle___xa_cmpxchg \
    --redefine-sym __xa_insert=oracle___xa_insert \
    --redefine-sym xa_store_range=oracle_xa_store_range \
    --redefine-sym xas_get_order=oracle_xas_get_order \
    --redefine-sym xa_get_order=oracle_xa_get_order \
    --redefine-sym __xa_alloc=oracle___xa_alloc \
    --redefine-sym __xa_alloc_cyclic=oracle___xa_alloc_cyclic \
    --redefine-sym __xa_set_mark=oracle___xa_set_mark \
    --redefine-sym __xa_clear_mark=oracle___xa_clear_mark \
    --redefine-sym xa_get_mark=oracle_xa_get_mark \
    --redefine-sym xa_set_mark=oracle_xa_set_mark \
    --redefine-sym xa_clear_mark=oracle_xa_clear_mark \
    --redefine-sym xa_find=oracle_xa_find \
    --redefine-sym xa_find_after=oracle_xa_find_after \
    --redefine-sym xa_extract=oracle_xa_extract \
    --redefine-sym xa_delete_node=oracle_xa_delete_node \
    --redefine-sym xa_destroy=oracle_xa_destroy \
    "$OUT/xarray-oracle.o"

gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/xarray-differential" \
    "$HERE/xarray_differential.c" \
    "$OUT/xarray-oracle.o" \
    "$OUT/xarray.c.o"
"$OUT/xarray-differential"
