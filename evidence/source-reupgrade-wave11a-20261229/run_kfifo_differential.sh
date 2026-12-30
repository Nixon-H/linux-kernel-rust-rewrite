#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust kfifo
# object in a host harness.  Validation-only tooling; neither the harness nor
# the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/wave11a-kfifo-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/kfifo.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/kfifo.o" "$OUT/kfifo-oracle.o"
objcopy \
    --redefine-sym __kfifo_alloc_node=oracle___kfifo_alloc_node \
    --redefine-sym __kfifo_free=oracle___kfifo_free \
    --redefine-sym __kfifo_init=oracle___kfifo_init \
    --redefine-sym __kfifo_in=oracle___kfifo_in \
    --redefine-sym __kfifo_out_peek=oracle___kfifo_out_peek \
    --redefine-sym __kfifo_out_linear=oracle___kfifo_out_linear \
    --redefine-sym __kfifo_out=oracle___kfifo_out \
    --redefine-sym __kfifo_from_user=oracle___kfifo_from_user \
    --redefine-sym __kfifo_to_user=oracle___kfifo_to_user \
    --redefine-sym __kfifo_dma_in_prepare=oracle___kfifo_dma_in_prepare \
    --redefine-sym __kfifo_dma_out_prepare=oracle___kfifo_dma_out_prepare \
    --redefine-sym __kfifo_max_r=oracle___kfifo_max_r \
    --redefine-sym __kfifo_len_r=oracle___kfifo_len_r \
    --redefine-sym __kfifo_in_r=oracle___kfifo_in_r \
    --redefine-sym __kfifo_out_peek_r=oracle___kfifo_out_peek_r \
    --redefine-sym __kfifo_out_linear_r=oracle___kfifo_out_linear_r \
    --redefine-sym __kfifo_out_r=oracle___kfifo_out_r \
    --redefine-sym __kfifo_skip_r=oracle___kfifo_skip_r \
    --redefine-sym __kfifo_from_user_r=oracle___kfifo_from_user_r \
    --redefine-sym __kfifo_to_user_r=oracle___kfifo_to_user_r \
    --redefine-sym __kfifo_dma_in_prepare_r=oracle___kfifo_dma_in_prepare_r \
    --redefine-sym __kfifo_dma_in_finish_r=oracle___kfifo_dma_in_finish_r \
    --redefine-sym __kfifo_dma_out_prepare_r=oracle___kfifo_dma_out_prepare_r \
    "$OUT/kfifo-oracle.o"

gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/kfifo-differential" \
    "$HERE/kfifo_differential.c" \
    "$OUT/kfifo-oracle.o" \
    "$OUT/kfifo.c.o"
"$OUT/kfifo-differential"
