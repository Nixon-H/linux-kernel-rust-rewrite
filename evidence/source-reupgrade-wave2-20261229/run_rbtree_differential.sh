#!/bin/bash
# Differentially execute the pristine C oracle object and the genuine Rust
# rbtree object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/rbtree-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/rbtree.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/rbtree.o" "$OUT/rbtree-oracle.o"
objcopy \
    --redefine-sym __rb_erase_color=__rb_erase_color_oracle \
    --redefine-sym rb_insert_color=rb_insert_color_oracle \
    --redefine-sym rb_erase=rb_erase_oracle \
    --redefine-sym rb_erase_linked=rb_erase_linked_oracle \
    --redefine-sym __rb_insert_augmented=__rb_insert_augmented_oracle \
    --redefine-sym rb_next=rb_next_oracle \
    --redefine-sym rb_prev=rb_prev_oracle \
    --redefine-sym rb_replace_node=rb_replace_node_oracle \
    --redefine-sym rb_replace_node_rcu=rb_replace_node_rcu_oracle \
    --redefine-sym rb_next_postorder=rb_next_postorder_oracle \
    --redefine-sym rb_first_postorder=rb_first_postorder_oracle \
    "$OUT/rbtree-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/rbtree-differential" \
    "$HERE/rbtree_differential.c" \
    "$OUT/rbtree-oracle.o" \
    "$OUT/rbtree.c.o"
"$OUT/rbtree-differential"
