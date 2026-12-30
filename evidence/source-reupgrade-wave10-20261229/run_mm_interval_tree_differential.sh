#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust
# mm/interval_tree object in a host harness.  Both target implementations
# share the same pristine rbtree provider; augmented insertion/erase entry
# points are interposed only for validation event logging.  Neither harness
# nor renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/wave10-mm-interval-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/mm/interval_tree.c.rs" "$OUT" >/dev/null
cp "$BUILD/mm/interval_tree.o" "$OUT/mm-interval-tree-oracle.o"
objcopy \
    --redefine-sym mapping_rmap_tree_insert=mapping_rmap_tree_insert_oracle \
    --redefine-sym mapping_rmap_tree_insert_after=mapping_rmap_tree_insert_after_oracle \
    --redefine-sym mapping_rmap_tree_remove=mapping_rmap_tree_remove_oracle \
    --redefine-sym mapping_rmap_tree_iter_first=mapping_rmap_tree_iter_first_oracle \
    --redefine-sym mapping_rmap_tree_iter_next=mapping_rmap_tree_iter_next_oracle \
    --redefine-sym anon_rmap_tree_insert=anon_rmap_tree_insert_oracle \
    --redefine-sym anon_rmap_tree_remove=anon_rmap_tree_remove_oracle \
    --redefine-sym anon_rmap_tree_iter_first=anon_rmap_tree_iter_first_oracle \
    --redefine-sym anon_rmap_tree_iter_next=anon_rmap_tree_iter_next_oracle \
    "$OUT/mm-interval-tree-oracle.o"

cp "$BUILD/lib/rbtree.o" "$OUT/rbtree-for-interposition.o"
objcopy \
    --redefine-sym __rb_insert_augmented=__rb_insert_augmented_real \
    --redefine-sym __rb_erase_color=__rb_erase_color_real \
    "$OUT/rbtree-for-interposition.o"

gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/mm-interval-tree-differential" \
    "$HERE/mm_interval_tree_differential.c" \
    "$OUT/mm-interval-tree-oracle.o" \
    "$OUT/interval_tree.c.o" \
    "$OUT/rbtree-for-interposition.o"
"$OUT/mm-interval-tree-differential"
