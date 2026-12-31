#!/bin/sh
# Build and run the host-only lib/percpu_counter differential harness.
# Usage: run_percpu_counter_differential.sh /path/to/rust/percpu_counter.c.o
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
RUST_OBJ=${1:-/tmp/wave12b-pcc-compile/percpu_counter.c.o}
ORACLE_OBJ=/home/nixon/kernel-build-env/build/lib/percpu_counter.o
WORK=$(mktemp -d /tmp/percpu-counter-diff.XXXXXX)
trap 'rm -rf "$WORK"' EXIT HUP INT TERM

if [ ! -r "$RUST_OBJ" ]; then
    echo "missing Rust object: $RUST_OBJ" >&2
    exit 2
fi
if [ ! -r "$ORACLE_OBJ" ]; then
    echo "missing oracle object: $ORACLE_OBJ" >&2
    exit 2
fi

cp "$ORACLE_OBJ" "$WORK/oracle.o"
cp "$RUST_OBJ" "$WORK/rust.o"

# The oracle and Rust objects intentionally define the same exported ABI.
# Rename oracle definitions only; kernel input artifacts remain untouched.
objcopy --globalize-symbol percpu_counter_startup "$WORK/oracle.o"
objcopy \
    --redefine-sym percpu_counter_startup=oracle_percpu_counter_startup \
    --redefine-sym percpu_counter_batch=oracle_percpu_counter_batch \
    --redefine-sym percpu_counter_set=oracle_percpu_counter_set \
    --redefine-sym percpu_counter_add_batch=oracle_percpu_counter_add_batch \
    --redefine-sym percpu_counter_sync=oracle_percpu_counter_sync \
    --redefine-sym __percpu_counter_sum=oracle___percpu_counter_sum \
    --redefine-sym __percpu_counter_init_many=oracle___percpu_counter_init_many \
    --redefine-sym percpu_counter_destroy_many=oracle_percpu_counter_destroy_many \
    --redefine-sym __percpu_counter_compare=oracle___percpu_counter_compare \
    --redefine-sym __percpu_counter_limited_add=oracle___percpu_counter_limited_add \
    "$WORK/oracle.o"
objcopy --globalize-symbol percpu_counter_startup "$WORK/rust.o"

python3 "$SCRIPT_DIR/patch_percpu_counter_irq.py" "$WORK/oracle.o" "$WORK/rust.o" \
    > "$WORK/patch.log"

gcc -O2 -Wall -Wextra -Werror -fno-omit-frame-pointer -pthread -no-pie \
    "$SCRIPT_DIR/percpu_counter_differential.c" "$WORK/oracle.o" "$WORK/rust.o" \
    -o "$WORK/percpu_counter_differential"

set +e
"$WORK/percpu_counter_differential" > "$WORK/stdout.log" 2> "$WORK/stderr.log"
rc=$?
set -e
cat "$WORK/patch.log"
cat "$WORK/stdout.log"
cat "$WORK/stderr.log"
exit "$rc"
