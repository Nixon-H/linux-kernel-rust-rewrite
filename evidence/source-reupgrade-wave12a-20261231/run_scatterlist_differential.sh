#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust
# scatterlist object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/wave12a-scatter-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/scatterlist.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/scatterlist.o" "$OUT/scatterlist-oracle.o"
objcopy \
    --redefine-sym extract_iter_to_sg=oracle_extract_iter_to_sg \
    --redefine-sym sg_zero_buffer=oracle_sg_zero_buffer \
    --redefine-sym sg_pcopy_to_buffer=oracle_sg_pcopy_to_buffer \
    --redefine-sym sg_pcopy_from_buffer=oracle_sg_pcopy_from_buffer \
    --redefine-sym sg_copy_to_buffer=oracle_sg_copy_to_buffer \
    --redefine-sym sg_copy_from_buffer=oracle_sg_copy_from_buffer \
    --redefine-sym sg_copy_buffer=oracle_sg_copy_buffer \
    --redefine-sym sg_miter_stop=oracle_sg_miter_stop \
    --redefine-sym sg_miter_next=oracle_sg_miter_next \
    --redefine-sym sg_miter_skip=oracle_sg_miter_skip \
    --redefine-sym sg_miter_start=oracle_sg_miter_start \
    --redefine-sym __sg_page_iter_dma_next=oracle___sg_page_iter_dma_next \
    --redefine-sym __sg_page_iter_next=oracle___sg_page_iter_next \
    --redefine-sym __sg_page_iter_start=oracle___sg_page_iter_start \
    --redefine-sym sgl_free=oracle_sgl_free \
    --redefine-sym sgl_free_order=oracle_sgl_free_order \
    --redefine-sym sgl_free_n_order=oracle_sgl_free_n_order \
    --redefine-sym sgl_alloc=oracle_sgl_alloc \
    --redefine-sym sgl_alloc_order=oracle_sgl_alloc_order \
    --redefine-sym sg_alloc_table_from_pages_segment=oracle_sg_alloc_table_from_pages_segment \
    --redefine-sym sg_alloc_append_table_from_pages=oracle_sg_alloc_append_table_from_pages \
    --redefine-sym sg_alloc_table=oracle_sg_alloc_table \
    --redefine-sym __sg_alloc_table=oracle___sg_alloc_table \
    --redefine-sym sg_free_table=oracle_sg_free_table \
    --redefine-sym sg_free_append_table=oracle_sg_free_append_table \
    --redefine-sym __sg_free_table=oracle___sg_free_table \
    --redefine-sym sg_init_one=oracle_sg_init_one \
    --redefine-sym sg_init_table=oracle_sg_init_table \
    --redefine-sym sg_last=oracle_sg_last \
    --redefine-sym sg_nents_for_dma=oracle_sg_nents_for_dma \
    --redefine-sym sg_nents_for_len=oracle_sg_nents_for_len \
    --redefine-sym sg_nents=oracle_sg_nents \
    "$OUT/scatterlist-oracle.o"

gcc -O2 -Wall -Wextra -Werror -Wno-unused-function -Wno-unused-variable -no-pie \
    -o "$OUT/scatterlist-differential" \
    "$HERE/scatterlist_differential.c" \
    "$OUT/scatterlist-oracle.o" \
    "$OUT/scatterlist.c.o"
"$OUT/scatterlist-differential"
