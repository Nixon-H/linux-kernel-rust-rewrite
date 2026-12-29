#!/bin/bash
# Differentially execute the pristine C oracle object and the genuine Rust
# list_sort object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/list-sort-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/list_sort.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/list_sort.o" "$OUT/list-sort-oracle.o"
objcopy --redefine-sym list_sort=list_sort_oracle "$OUT/list-sort-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/list-sort-differential" \
    "$HERE/list_sort_differential.c" \
    "$OUT/list-sort-oracle.o" \
    "$OUT/list_sort.c.o"
"$OUT/list-sort-differential"
