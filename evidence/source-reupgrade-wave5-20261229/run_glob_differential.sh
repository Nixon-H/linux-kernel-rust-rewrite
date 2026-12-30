#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust glob
# object in a host harness.  Validation-only tooling.
set -euo pipefail
ROOT=/home/nixon/linux-kernel-rust-rewrite
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/glob-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1
python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/glob.c.rs" "$OUT" >/dev/null
cp "$HERE/oracle-objects/glob.o" "$OUT/glob-oracle.o"
objcopy \
    --redefine-sym glob_match=glob_match_oracle \
    --redefine-sym glob_match_len=glob_match_len_oracle \
    "$OUT/glob-oracle.o"
gcc -O2 -fno-builtin -Wall -Wextra -Werror -no-pie \
    -o "$OUT/glob-differential" \
    "$HERE/glob_differential.c" \
    "$OUT/glob-oracle.o" \
    "$OUT/glob.c.o"
"$OUT/glob-differential"
