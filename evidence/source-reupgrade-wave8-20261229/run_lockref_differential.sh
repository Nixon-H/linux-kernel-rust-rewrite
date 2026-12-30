#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust lockref
# object in a host harness.  Validation-only tooling; neither the harness nor
# the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/lockref-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/lockref.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/lockref.o" "$OUT/lockref-oracle.o"
objcopy \
    --redefine-sym lockref_get=lockref_get_oracle \
    --redefine-sym lockref_get_not_zero=lockref_get_not_zero_oracle \
    --redefine-sym lockref_put_return=lockref_put_return_oracle \
    --redefine-sym lockref_put_or_lock=lockref_put_or_lock_oracle \
    --redefine-sym lockref_mark_dead=lockref_mark_dead_oracle \
    --redefine-sym lockref_get_not_dead=lockref_get_not_dead_oracle \
    "$OUT/lockref-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie -pthread \
    -o "$OUT/lockref-differential" \
    "$HERE/lockref_differential.c" \
    "$OUT/lockref-oracle.o" \
    "$OUT/lockref.c.o"
"$OUT/lockref-differential"
