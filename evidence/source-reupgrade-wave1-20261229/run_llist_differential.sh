#!/bin/bash
# Differentially execute the pristine C oracle object and the genuine Rust
# llist object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/llist-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/llist.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/llist.o" "$OUT/llist-oracle.o"
objcopy \
    --redefine-sym llist_del_first=llist_del_first_oracle \
    --redefine-sym llist_del_first_this=llist_del_first_this_oracle \
    --redefine-sym llist_reverse_order=llist_reverse_order_oracle \
    "$OUT/llist-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie -pthread \
    -o "$OUT/llist-differential" \
    "$HERE/llist_differential.c" \
    "$OUT/llist-oracle.o" \
    "$OUT/llist.c.o"
"$OUT/llist-differential"
