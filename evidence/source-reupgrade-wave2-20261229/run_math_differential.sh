#!/bin/bash
# Differentially execute the pristine C oracle objects and genuine Rust objects
# for lib/math/int_pow, lib/math/int_sqrt, and lib/math/gcd in one host harness.
# Validation-only tooling; neither the harness nor renamed oracles participate
# in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/math-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

for unit in int_pow int_sqrt gcd; do
    mkdir "$OUT/$unit"
    python3 "$ROOT/tools/compile_genuine_port.py" \
        "$ROOT/kernel-rust/lib/math/$unit.c.rs" "$OUT/$unit" >/dev/null
done

cp "$BUILD/lib/math/int_pow.o" "$OUT/int_pow-oracle.o"
objcopy --redefine-sym int_pow=int_pow_oracle "$OUT/int_pow-oracle.o"
cp "$BUILD/lib/math/int_sqrt.o" "$OUT/int_sqrt-oracle.o"
objcopy --redefine-sym int_sqrt=int_sqrt_oracle "$OUT/int_sqrt-oracle.o"
cp "$BUILD/lib/math/gcd.o" "$OUT/gcd-oracle.o"
objcopy \
    --redefine-sym gcd=gcd_oracle \
    --redefine-sym efficient_ffs_key=efficient_ffs_key_oracle \
    "$OUT/gcd-oracle.o"

gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/math-differential" \
    "$HERE/math_differential.c" \
    "$OUT/int_pow-oracle.o" "$OUT/int_pow/int_pow.c.o" \
    "$OUT/int_sqrt-oracle.o" "$OUT/int_sqrt/int_sqrt.c.o" \
    "$OUT/gcd-oracle.o" "$OUT/gcd/gcd.c.o"
"$OUT/math-differential"
