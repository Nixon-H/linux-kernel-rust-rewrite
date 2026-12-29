#!/bin/bash
# Differentially execute the pristine C oracle object and the genuine Rust
# plist object in a host harness.  Both share the harness's upstream-shaped
# DEBUG_LIST validation provider so validation-call order and operand identity
# are compared as an explicit event stream.  Validation-only tooling; neither
# harness nor renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/plist-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/plist.c.rs" "$OUT" >/dev/null
cp "$HERE/oracle-objects/plist.o" "$OUT/plist-oracle.o"
objcopy \
    --redefine-sym plist_add=plist_add_oracle \
    --redefine-sym plist_del=plist_del_oracle \
    --redefine-sym plist_requeue=plist_requeue_oracle \
    "$OUT/plist-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/plist-differential" \
    "$HERE/plist_differential.c" \
    "$OUT/plist-oracle.o" \
    "$OUT/plist.c.o"
"$OUT/plist-differential"
