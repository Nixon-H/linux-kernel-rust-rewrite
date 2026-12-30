#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust
# dec_and_lock object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/dec-and-lock-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/dec_and_lock.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/dec_and_lock.o" "$OUT/dec_and_lock-oracle.o"
objcopy \
    --redefine-sym atomic_dec_and_lock=atomic_dec_and_lock_oracle \
    --redefine-sym _atomic_dec_and_lock_irqsave=_atomic_dec_and_lock_irqsave_oracle \
    --redefine-sym atomic_dec_and_raw_lock=atomic_dec_and_raw_lock_oracle \
    --redefine-sym _atomic_dec_and_raw_lock_irqsave=_atomic_dec_and_raw_lock_irqsave_oracle \
    "$OUT/dec_and_lock-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie -pthread \
    -o "$OUT/dec-and-lock-differential" \
    "$HERE/dec_and_lock_differential.c" \
    "$OUT/dec_and_lock-oracle.o" \
    "$OUT/dec_and_lock.c.o"
"$OUT/dec-and-lock-differential"
