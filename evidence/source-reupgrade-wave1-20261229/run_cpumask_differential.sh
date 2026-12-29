#!/bin/bash
# Differentially execute the pristine C oracle object and the genuine Rust
# cpumask object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/cpumask-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/cpumask.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/cpumask.o" "$OUT/cpumask-oracle.o"
objcopy \
    --redefine-sym cpumask_local_spread=cpumask_local_spread_oracle \
    --redefine-sym cpumask_any_and_distribute=cpumask_any_and_distribute_oracle \
    --redefine-sym cpumask_any_distribute=cpumask_any_distribute_oracle \
    "$OUT/cpumask-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/cpumask-differential" \
    "$HERE/cpumask_differential.c" \
    "$OUT/cpumask-oracle.o" \
    "$OUT/cpumask.c.o"
"$OUT/cpumask-differential"
