#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust once
# object in a host harness.  Validation-only tooling; neither the harness nor
# the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/once-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/once.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/once.o" "$OUT/once-oracle.o"
objcopy \
    --redefine-sym __do_once_start=__do_once_start_oracle \
    --redefine-sym __do_once_done=__do_once_done_oracle \
    --redefine-sym __do_once_sleepable_start=__do_once_sleepable_start_oracle \
    --redefine-sym __do_once_sleepable_done=__do_once_sleepable_done_oracle \
    "$OUT/once-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie -pthread \
    -o "$OUT/once-differential" \
    "$HERE/once_differential.c" \
    "$OUT/once-oracle.o" \
    "$OUT/once.c.o"
"$OUT/once-differential"
