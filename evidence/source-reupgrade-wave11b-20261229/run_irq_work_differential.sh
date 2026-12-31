#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust
# irq_work object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed/patched object copies participate in the kernel
# build.  The conditional jumps guarding upstream's BUG_ON(!irqs_disabled())
# ud2 are NOPed byte-identically in both harness copies because userspace
# always runs with IF set; see patch_irqwork_trap.py.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/irq-work-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/kernel/irq_work.c.rs" "$OUT" >/dev/null

cp "$BUILD/kernel/irq_work.o" "$OUT/irq_work-oracle.o"
objcopy \
    --redefine-sym irq_work_queue=irq_work_queue_oracle \
    --redefine-sym irq_work_queue_on=irq_work_queue_on_oracle \
    --redefine-sym irq_work_needs_cpu=irq_work_needs_cpu_oracle \
    --redefine-sym irq_work_run=irq_work_run_oracle \
    --redefine-sym irq_work_tick=irq_work_tick_oracle \
    --redefine-sym irq_work_single=irq_work_single_oracle \
    --redefine-sym irq_work_sync=irq_work_sync_oracle \
    --redefine-sym raised_list=raised_list_oracle \
    --redefine-sym lazy_list=lazy_list_oracle \
    "$OUT/irq_work-oracle.o"
objcopy \
    --globalize-symbol raised_list_oracle \
    --globalize-symbol lazy_list_oracle \
    "$OUT/irq_work-oracle.o"

# The Rust object's percpu list symbols are emitted assembly-local exactly
# like the oracle; globalize copies for harness inspection/reset.
cp "$OUT/irq_work.c.o" "$OUT/irq_work-rust-harness.o"
objcopy \
    --globalize-symbol raised_list \
    --globalize-symbol lazy_list \
    "$OUT/irq_work-rust-harness.o"

python3 "$HERE/patch_irqwork_trap.py" \
    "$OUT/irq_work-oracle.o" "$OUT/irq_work-rust-harness.o"

gcc -O2 -Wall -Wextra -Werror -no-pie -pthread \
    -o "$OUT/irq_work-differential" \
    "$HERE/irq_work_differential.c" \
    "$OUT/irq_work-oracle.o" \
    "$OUT/irq_work-rust-harness.o"
"$OUT/irq_work-differential"
