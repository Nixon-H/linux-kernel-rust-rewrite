#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust
# task_work object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/task-work-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/kernel/task_work.c.rs" "$OUT" >/dev/null
cp "$BUILD/kernel/task_work.o" "$OUT/task_work-oracle.o"
objcopy \
    --redefine-sym task_work_add=task_work_add_oracle \
    --redefine-sym task_work_run=task_work_run_oracle \
    --redefine-sym task_work_cancel=task_work_cancel_oracle \
    --redefine-sym task_work_cancel_func=task_work_cancel_func_oracle \
    --redefine-sym task_work_cancel_match=task_work_cancel_match_oracle \
    "$OUT/task_work-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie -pthread \
    -o "$OUT/task_work-differential" \
    "$HERE/task_work_differential.c" \
    "$OUT/task_work-oracle.o" \
    "$OUT/task_work.c.o"
"$OUT/task_work-differential"
