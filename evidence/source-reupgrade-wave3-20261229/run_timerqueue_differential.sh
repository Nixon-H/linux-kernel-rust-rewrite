#!/bin/bash
# Differentially execute the pristine C oracle object and the genuine Rust
# timerqueue object in a host harness.  Both target implementations share the
# same pristine rbtree oracle object so this harness isolates timerqueue logic.
# Validation-only tooling; neither the harness nor renamed oracle participates
# in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/timerqueue-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/timerqueue.c.rs" "$OUT" >/dev/null
cp "$HERE/oracle-objects/timerqueue.o" "$OUT/timerqueue-oracle.o"
objcopy \
    --redefine-sym timerqueue_add=timerqueue_add_oracle \
    --redefine-sym timerqueue_del=timerqueue_del_oracle \
    --redefine-sym timerqueue_iterate_next=timerqueue_iterate_next_oracle \
    --redefine-sym timerqueue_linked_add=timerqueue_linked_add_oracle \
    "$OUT/timerqueue-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/timerqueue-differential" \
    "$HERE/timerqueue_differential.c" \
    "$OUT/timerqueue-oracle.o" \
    "$OUT/timerqueue.c.o" \
    "$HERE/oracle-objects/rbtree.o"
"$OUT/timerqueue-differential"
