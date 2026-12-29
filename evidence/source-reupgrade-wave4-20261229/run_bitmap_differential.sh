#!/bin/bash
# Differentially execute the pristine C oracle object and the genuine Rust
# bitmap object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/bitmap-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/bitmap.c.rs" "$OUT" >/dev/null
cp "$HERE/oracle-objects/bitmap.o" "$OUT/bitmap-oracle.o"
objcopy \
    --redefine-sym __bitmap_equal=__bitmap_equal_oracle \
    --redefine-sym __bitmap_or_equal=__bitmap_or_equal_oracle \
    --redefine-sym __bitmap_complement=__bitmap_complement_oracle \
    --redefine-sym __bitmap_shift_right=__bitmap_shift_right_oracle \
    --redefine-sym __bitmap_shift_left=__bitmap_shift_left_oracle \
    --redefine-sym bitmap_cut=bitmap_cut_oracle \
    --redefine-sym __bitmap_and=__bitmap_and_oracle \
    --redefine-sym __bitmap_or=__bitmap_or_oracle \
    --redefine-sym __bitmap_xor=__bitmap_xor_oracle \
    --redefine-sym __bitmap_andnot=__bitmap_andnot_oracle \
    --redefine-sym __bitmap_replace=__bitmap_replace_oracle \
    --redefine-sym __bitmap_intersects=__bitmap_intersects_oracle \
    --redefine-sym __bitmap_subset=__bitmap_subset_oracle \
    --redefine-sym __bitmap_weight=__bitmap_weight_oracle \
    --redefine-sym __bitmap_weight_and=__bitmap_weight_and_oracle \
    --redefine-sym __bitmap_weight_andnot=__bitmap_weight_andnot_oracle \
    --redefine-sym __bitmap_weighted_or=__bitmap_weighted_or_oracle \
    --redefine-sym __bitmap_weighted_xor=__bitmap_weighted_xor_oracle \
    --redefine-sym __bitmap_set=__bitmap_set_oracle \
    --redefine-sym __bitmap_clear=__bitmap_clear_oracle \
    --redefine-sym bitmap_find_next_zero_area_off=bitmap_find_next_zero_area_off_oracle \
    --redefine-sym bitmap_bitremap=bitmap_bitremap_oracle \
    --redefine-sym bitmap_remap=bitmap_remap_oracle \
    --redefine-sym bitmap_alloc=bitmap_alloc_oracle \
    --redefine-sym bitmap_zalloc=bitmap_zalloc_oracle \
    --redefine-sym bitmap_alloc_node=bitmap_alloc_node_oracle \
    --redefine-sym bitmap_zalloc_node=bitmap_zalloc_node_oracle \
    --redefine-sym bitmap_free=bitmap_free_oracle \
    --redefine-sym devm_bitmap_alloc=devm_bitmap_alloc_oracle \
    --redefine-sym devm_bitmap_zalloc=devm_bitmap_zalloc_oracle \
    --redefine-sym bitmap_from_arr32=bitmap_from_arr32_oracle \
    --redefine-sym bitmap_to_arr32=bitmap_to_arr32_oracle \
    "$OUT/bitmap-oracle.o"
gcc -O2 -Wall -Wextra -Werror -fno-builtin -no-pie \
    -o "$OUT/bitmap-differential" \
    "$HERE/bitmap_differential.c" \
    "$OUT/bitmap-oracle.o" \
    "$OUT/bitmap.c.o"
"$OUT/bitmap-differential"
