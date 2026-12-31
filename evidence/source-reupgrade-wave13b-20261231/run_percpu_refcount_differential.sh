#!/bin/sh
# Build and run the host-only lib/percpu-refcount differential harness.
# Usage: run_percpu_refcount_differential.sh /path/to/rust/percpu-refcount.c.o
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
RUST_OBJ=${1:-/tmp/wave13b-percpu-compile/percpu-refcount.c.o}
ORACLE_OBJ=/home/nixon/kernel-build-env/build/lib/percpu-refcount.o
WORK=$(mktemp -d /tmp/percpu-refcount-diff.XXXXXX)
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
# Rename oracle exports only in host copies.  Also expose the specialized
# internal nr=1 get/put clones under linkable names so the harness can enter
# the exact fast-path machine code rather than testing only public wrappers.
objcopy \
    --globalize-symbol percpu_ref_get_many.constprop.0 \
    --globalize-symbol percpu_ref_put_many.constprop.0 \
    "$WORK/oracle.o"
objcopy \
    --globalize-symbol percpu_ref_get_many.constprop.0 \
    --globalize-symbol percpu_ref_put_many.constprop.0 \
    "$WORK/rust.o"
objcopy \
    --redefine-sym percpu_ref_init=oracle_percpu_ref_init \
    --redefine-sym percpu_ref_exit=oracle_percpu_ref_exit \
    --redefine-sym percpu_ref_switch_to_atomic=oracle_percpu_ref_switch_to_atomic \
    --redefine-sym percpu_ref_switch_to_atomic_sync=oracle_percpu_ref_switch_to_atomic_sync \
    --redefine-sym percpu_ref_switch_to_percpu=oracle_percpu_ref_switch_to_percpu \
    --redefine-sym percpu_ref_kill_and_confirm=oracle_percpu_ref_kill_and_confirm \
    --redefine-sym percpu_ref_is_zero=oracle_percpu_ref_is_zero \
    --redefine-sym percpu_ref_reinit=oracle_percpu_ref_reinit \
    --redefine-sym percpu_ref_resurrect=oracle_percpu_ref_resurrect \
    --redefine-sym percpu_ref_get_many.constprop.0=oracle_pcpu_get \
    --redefine-sym percpu_ref_put_many.constprop.0=oracle_pcpu_put \
    "$WORK/oracle.o"
objcopy \
    --redefine-sym percpu_ref_get_many.constprop.0=rust_pcpu_get \
    --redefine-sym percpu_ref_put_many.constprop.0=rust_pcpu_put \
    "$WORK/rust.o"

gcc -O2 -Wall -Wextra -fno-omit-frame-pointer -pthread -fno-pie -no-pie \
    -Wl,--defsym=__preempt_count=harness_percpu_area \
    -Wl,-z,noexecstack \
    "$SCRIPT_DIR/percpu_refcount_differential.c" "$WORK/oracle.o" "$WORK/rust.o" \
    -o "$WORK/percpu_refcount_differential"

set +e
"$WORK/percpu_refcount_differential" > "$WORK/stdout.log" 2> "$WORK/stderr.log"
rc=$?
set -e
cat "$WORK/stdout.log"
cat "$WORK/stderr.log"
exit "$rc"
