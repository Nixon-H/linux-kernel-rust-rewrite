#!/bin/bash
# Differentially execute the pristine C oracle object and the genuine Rust
# hweight object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/hweight-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/hweight.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/hweight.o" "$OUT/hweight-oracle.o"
objcopy \
    --redefine-sym __sw_hweight32=__sw_hweight32_oracle \
    --redefine-sym __sw_hweight16=__sw_hweight16_oracle \
    --redefine-sym __sw_hweight8=__sw_hweight8_oracle \
    --redefine-sym __sw_hweight64=__sw_hweight64_oracle \
    "$OUT/hweight-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/hweight-differential" \
    "$HERE/hweight_differential.c" \
    "$OUT/hweight-oracle.o" \
    "$OUT/hweight.c.o"
"$OUT/hweight-differential"
