#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust
# ucs2_string object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/ucs2-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/ucs2_string.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/ucs2_string.o" "$OUT/ucs2_string-oracle.o"
objcopy \
    --redefine-sym ucs2_strnlen=ucs2_strnlen_oracle \
    --redefine-sym ucs2_strlen=ucs2_strlen_oracle \
    --redefine-sym ucs2_strsize=ucs2_strsize_oracle \
    --redefine-sym ucs2_strscpy=ucs2_strscpy_oracle \
    --redefine-sym ucs2_strncmp=ucs2_strncmp_oracle \
    --redefine-sym ucs2_utf8size=ucs2_utf8size_oracle \
    --redefine-sym ucs2_as_utf8=ucs2_as_utf8_oracle \
    "$OUT/ucs2_string-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/ucs2-differential" \
    "$HERE/ucs2_differential.c" \
    "$OUT/ucs2_string-oracle.o" \
    "$OUT/ucs2_string.c.o"
"$OUT/ucs2-differential"
