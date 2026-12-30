#!/bin/bash
# Compile the canonical modular Rust port warning-free, co-link its exact
# object with the renamed GCC oracle object, and run the differential harness.
set -euo pipefail
OUT=${1:-/tmp/maple-diff}
REPO=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
EVIDENCE=$REPO/evidence/source-reupgrade-wave9-20261229
rm -rf "$OUT" && mkdir -p "$OUT/port"

(
    cd "$REPO"
    RUSTUP_TOOLCHAIN=1.100.1 python3 tools/compile_genuine_port.py \
        kernel-rust/lib/maple_tree.c.rs "$OUT/port" --verbose
) >"$OUT/compile.log" 2>&1

cp "$BUILD/lib/maple_tree.o" "$OUT/maple-oracle.o"
syms='mas_alloc_cyclic mas_walk mas_empty_area mas_empty_area_rev mas_store mas_store_gfp mas_store_prealloc mas_preallocate mas_destroy mas_next mas_next_range mt_next mas_prev mas_prev_range mt_prev mas_pause mas_find mas_find_range mas_find_rev mas_find_range_rev mas_erase mtree_load mtree_store_range mtree_store mtree_insert_range mtree_insert mtree_alloc_range mtree_alloc_cyclic mtree_alloc_rrange mtree_erase __mt_dup mtree_dup __mt_destroy mtree_destroy mt_find mt_find_after mas_nomem mas_nomem_nofail maple_tree_init'
args=()
for s in $syms; do args+=(--redefine-sym "$s=oracle_$s"); done
objcopy "${args[@]}" "$OUT/maple-oracle.o"
cp "$OUT/port/maple_tree.c.o" "$OUT/maple-rust.o"

gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/maple-differential" \
    "$EVIDENCE/differential/maple_differential.c" \
    "$OUT/maple-oracle.o" "$OUT/maple-rust.o" \
    >"$OUT/gcc.log" 2>&1

set +e
"$OUT/maple-differential" >"$OUT/result.txt" 2>"$OUT/stderr.txt"
rc=$?
set -e
if [ "$rc" -ne 0 ]; then
    echo "FAIL rc=$rc"
    cat "$OUT/stderr.txt"
    head -80 "$OUT/result.txt"
    exit "$rc"
fi
cat "$OUT/result.txt"
