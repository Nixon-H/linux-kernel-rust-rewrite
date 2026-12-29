#!/bin/bash
# Differentially execute the pristine C oracle object and the genuine Rust
# sort object in a host harness.  Validation-only tooling; neither the harness
# nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/sort-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/sort.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/sort.o" "$OUT/sort-oracle.o"
objcopy \
    --redefine-sym sort=sort_oracle \
    --redefine-sym sort_nonatomic=sort_nonatomic_oracle \
    --redefine-sym sort_r=sort_r_oracle \
    --redefine-sym sort_r_nonatomic=sort_r_nonatomic_oracle \
    "$OUT/sort-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/sort-differential" \
    "$HERE/sort_differential.c" \
    "$OUT/sort-oracle.o" \
    "$OUT/sort.c.o"
"$OUT/sort-differential"
