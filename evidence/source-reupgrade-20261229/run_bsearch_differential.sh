#!/bin/bash
# Differentially execute the pristine C oracle object and the genuine Rust
# bsearch object in a host harness.  This is validation-only tooling; it does
# not form part of the kernel build or implementation.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/bsearch-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/bsearch.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/bsearch.o" "$OUT/bsearch-oracle.o"
objcopy --redefine-sym bsearch=bsearch_oracle "$OUT/bsearch-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/bsearch-differential" \
    "$HERE/bsearch_differential.c" \
    "$OUT/bsearch-oracle.o" \
    "$OUT/bsearch.c.o"
"$OUT/bsearch-differential"
