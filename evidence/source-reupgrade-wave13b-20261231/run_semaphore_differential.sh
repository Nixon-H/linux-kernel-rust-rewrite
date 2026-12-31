#!/bin/sh
# Build and run the host-only kernel/locking/semaphore differential harness.
# Usage: run_semaphore_differential.sh /path/to/rust/semaphore.c.o
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
RUST_OBJ=${1:-/tmp/wave13b-sem-compile/semaphore.c.o}
ORACLE_OBJ=/home/nixon/kernel-build-env/build/kernel/locking/semaphore.o
WORK=$(mktemp -d /tmp/semaphore-diff.XXXXXX)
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
# Rename oracle global definitions only; kernel input artifacts remain untouched.
objcopy \
    --redefine-sym down=oracle_down \
    --redefine-sym down_interruptible=oracle_down_interruptible \
    --redefine-sym down_killable=oracle_down_killable \
    --redefine-sym down_trylock=oracle_down_trylock \
    --redefine-sym down_timeout=oracle_down_timeout \
    --redefine-sym up=oracle_up \
    --redefine-sym sem_last_holder=oracle_sem_last_holder \
    "$WORK/oracle.o"

gcc -O2 -Wall -Wextra -Werror -fno-omit-frame-pointer -pthread -no-pie \
    "$SCRIPT_DIR/semaphore_differential.c" "$WORK/oracle.o" "$WORK/rust.o" \
    -o "$WORK/semaphore_differential"

"$WORK/semaphore_differential"
