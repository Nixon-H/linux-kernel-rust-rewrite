#!/bin/bash
# Differentially execute the pristine C oracle object and the genuine Rust
# interval-tree object in a host harness.  Both target implementations share
# the same pristine rbtree implementation.  Its two augmented entry points are
# renamed and re-exposed by the harness so rotation callbacks can be logged
# and forwarded at exactly the upstream callback positions.  Validation-only
# tooling; neither harness nor renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/interval-tree-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/interval_tree.c.rs" "$OUT" >/dev/null
cp "$HERE/oracle-objects/interval_tree.o" "$OUT/interval-tree-oracle.o"
objcopy \
    --redefine-sym interval_tree_insert=interval_tree_insert_oracle \
    --redefine-sym interval_tree_remove=interval_tree_remove_oracle \
    --redefine-sym interval_tree_subtree_search=interval_tree_subtree_search_oracle \
    --redefine-sym interval_tree_iter_first=interval_tree_iter_first_oracle \
    --redefine-sym interval_tree_iter_next=interval_tree_iter_next_oracle \
    --redefine-sym interval_tree_span_iter_first=interval_tree_span_iter_first_oracle \
    --redefine-sym interval_tree_span_iter_next=interval_tree_span_iter_next_oracle \
    --redefine-sym interval_tree_span_iter_advance=interval_tree_span_iter_advance_oracle \
    "$OUT/interval-tree-oracle.o"

cp "$HERE/oracle-objects/rbtree.o" "$OUT/rbtree-for-interposition.o"
objcopy \
    --redefine-sym __rb_insert_augmented=__rb_insert_augmented_real \
    --redefine-sym __rb_erase_color=__rb_erase_color_real \
    "$OUT/rbtree-for-interposition.o"

gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/interval-tree-differential" \
    "$HERE/interval_tree_differential.c" \
    "$OUT/interval-tree-oracle.o" \
    "$OUT/interval_tree.c.o" \
    "$OUT/rbtree-for-interposition.o"
"$OUT/interval-tree-differential"
