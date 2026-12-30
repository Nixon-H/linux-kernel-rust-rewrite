#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust siphash
# object in a host harness.  Validation-only tooling; neither the harness nor
# the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/wave10-siphash-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/siphash.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/siphash.o" "$OUT/siphash-oracle.o"
objcopy \
    --redefine-sym __siphash_unaligned=__siphash_unaligned_oracle \
    --redefine-sym siphash_1u64=siphash_1u64_oracle \
    --redefine-sym siphash_2u64=siphash_2u64_oracle \
    --redefine-sym siphash_3u64=siphash_3u64_oracle \
    --redefine-sym siphash_4u64=siphash_4u64_oracle \
    --redefine-sym siphash_1u32=siphash_1u32_oracle \
    --redefine-sym siphash_3u32=siphash_3u32_oracle \
    --redefine-sym __hsiphash_unaligned=__hsiphash_unaligned_oracle \
    --redefine-sym hsiphash_1u32=hsiphash_1u32_oracle \
    --redefine-sym hsiphash_2u32=hsiphash_2u32_oracle \
    --redefine-sym hsiphash_3u32=hsiphash_3u32_oracle \
    --redefine-sym hsiphash_4u32=hsiphash_4u32_oracle \
    "$OUT/siphash-oracle.o"

gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/siphash-differential" \
    "$HERE/siphash_differential.c" \
    "$OUT/siphash-oracle.o" \
    "$OUT/siphash.c.o"
"$OUT/siphash-differential"
