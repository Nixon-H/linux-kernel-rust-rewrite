#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust
# iomap_copy object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/iomap-copy-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/iomap_copy.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/iomap_copy.o" "$OUT/iomap_copy-oracle.o"
objcopy \
    --redefine-sym __ioread32_copy=__ioread32_copy_oracle \
    --redefine-sym __iowrite64_copy=__iowrite64_copy_oracle \
    "$OUT/iomap_copy-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/iomap-copy-differential" \
    "$HERE/iomap_copy_differential.c" \
    "$OUT/iomap_copy-oracle.o" \
    "$OUT/iomap_copy.c.o"
"$OUT/iomap-copy-differential"
