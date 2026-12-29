#!/bin/bash
# Differentially execute the pristine C oracle object and the genuine Rust
# find_bit object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/find-bit-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/find_bit.c.rs" "$OUT" >/dev/null
cp "$HERE/oracle-objects/find_bit.o" "$OUT/find_bit-oracle.o"
objcopy \
    --redefine-sym _find_first_bit=_find_first_bit_oracle \
    --redefine-sym _find_first_and_bit=_find_first_and_bit_oracle \
    --redefine-sym _find_first_andnot_bit=_find_first_andnot_bit_oracle \
    --redefine-sym _find_first_and_and_bit=_find_first_and_and_bit_oracle \
    --redefine-sym _find_first_zero_bit=_find_first_zero_bit_oracle \
    --redefine-sym _find_next_bit=_find_next_bit_oracle \
    --redefine-sym __find_nth_bit=__find_nth_bit_oracle \
    --redefine-sym __find_nth_and_bit=__find_nth_and_bit_oracle \
    --redefine-sym __find_nth_and_andnot_bit=__find_nth_and_andnot_bit_oracle \
    --redefine-sym _find_next_and_bit=_find_next_and_bit_oracle \
    --redefine-sym _find_next_andnot_bit=_find_next_andnot_bit_oracle \
    --redefine-sym _find_next_or_bit=_find_next_or_bit_oracle \
    --redefine-sym _find_next_zero_bit=_find_next_zero_bit_oracle \
    --redefine-sym _find_last_bit=_find_last_bit_oracle \
    --redefine-sym find_next_clump8=find_next_clump8_oracle \
    --redefine-sym find_random_bit=find_random_bit_oracle \
    "$OUT/find_bit-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/find-bit-differential" \
    "$HERE/find_bit_differential.c" \
    "$OUT/find_bit-oracle.o" \
    "$OUT/find_bit.c.o"
"$OUT/find-bit-differential"
