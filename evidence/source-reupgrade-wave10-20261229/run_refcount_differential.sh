#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust
# refcount object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/wave10-refcount-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/refcount.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/refcount.o" "$OUT/refcount-oracle.o"
objcopy \
    --redefine-sym refcount_warn_saturate=refcount_warn_saturate_oracle \
    --redefine-sym refcount_dec_if_one=refcount_dec_if_one_oracle \
    --redefine-sym refcount_dec_not_one=refcount_dec_not_one_oracle \
    --redefine-sym refcount_dec_and_mutex_lock=refcount_dec_and_mutex_lock_oracle \
    --redefine-sym refcount_dec_and_lock=refcount_dec_and_lock_oracle \
    --redefine-sym refcount_dec_and_lock_irqsave=refcount_dec_and_lock_irqsave_oracle \
    "$OUT/refcount-oracle.o"

gcc -O2 -Wall -Wextra -Werror -no-pie -pthread \
    -o "$OUT/refcount-differential" \
    "$HERE/refcount_differential.c" \
    "$OUT/refcount-oracle.o" \
    "$OUT/refcount.c.o"
"$OUT/refcount-differential"
