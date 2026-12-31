#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust rcuref
# object in a host harness.  Validation-only tooling; neither the harness nor
# the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/rcuref-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/rcuref.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/rcuref.o" "$OUT/rcuref-oracle.o"
objcopy \
    --redefine-sym rcuref_get_slowpath=rcuref_get_slowpath_oracle \
    --redefine-sym rcuref_put_slowpath=rcuref_put_slowpath_oracle \
    "$OUT/rcuref-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie -pthread \
    -o "$OUT/rcuref-differential" \
    "$HERE/rcuref_differential.c" \
    "$OUT/rcuref-oracle.o" \
    "$OUT/rcuref.c.o"
"$OUT/rcuref-differential"
