#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust xxhash
# object in a host harness.  Validation-only tooling; neither the harness nor
# the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/wave11a-xxhash-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/xxhash.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/xxhash.o" "$OUT/xxhash-oracle.o"
objcopy \
    --redefine-sym xxh32=xxh32_oracle \
    --redefine-sym xxh64=xxh64_oracle \
    --redefine-sym xxh64_reset=xxh64_reset_oracle \
    --redefine-sym xxh64_update=xxh64_update_oracle \
    --redefine-sym xxh64_digest=xxh64_digest_oracle \
    "$OUT/xxhash-oracle.o"

gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/xxhash-differential" \
    "$HERE/xxhash_differential.c" \
    "$OUT/xxhash-oracle.o" \
    "$OUT/xxhash.c.o"
"$OUT/xxhash-differential"
