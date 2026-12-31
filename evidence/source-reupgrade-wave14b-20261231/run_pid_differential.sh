#!/bin/sh
# Build and run the host-only kernel/pid differential harness.
# Usage: run_pid_differential.sh /path/to/rust/pid.c.o
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
RUST_OBJ=${1:-/tmp/wave14b-work/pid-compile/pid.c.o}
ORACLE_OBJ=/home/nixon/kernel-build-env/build/kernel/pid.o
WORK=$(mktemp -d /tmp/pid-diff.XXXXXX)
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
# Rename oracle definitions only in host copies; kernel input artifacts remain
# untouched.  Local compiler-generation symbols do not participate in linking.
objcopy \
    --redefine-sym init_pid_ns=oracle_init_pid_ns \
    --redefine-sym init_struct_pid=oracle_init_struct_pid \
    --redefine-sym put_pid=oracle_put_pid \
    --redefine-sym find_pid_ns=oracle_find_pid_ns \
    --redefine-sym find_vpid=oracle_find_vpid \
    --redefine-sym pid_task=oracle_pid_task \
    --redefine-sym get_task_pid=oracle_get_task_pid \
    --redefine-sym get_pid_task=oracle_get_pid_task \
    --redefine-sym find_get_pid=oracle_find_get_pid \
    --redefine-sym pid_nr_ns=oracle_pid_nr_ns \
    --redefine-sym pid_vnr=oracle_pid_vnr \
    --redefine-sym __task_pid_nr_ns=oracle___task_pid_nr_ns \
    --redefine-sym task_active_pid_ns=oracle_task_active_pid_ns \
    --redefine-sym find_ge_pid=oracle_find_ge_pid \
    --redefine-sym alloc_pid=oracle_alloc_pid \
    --redefine-sym free_pid=oracle_free_pid \
    --redefine-sym free_pids=oracle_free_pids \
    --redefine-sym disable_pid_allocation=oracle_disable_pid_allocation \
    --redefine-sym attach_pid=oracle_attach_pid \
    --redefine-sym detach_pid=oracle_detach_pid \
    --redefine-sym change_pid=oracle_change_pid \
    --redefine-sym exchange_tids=oracle_exchange_tids \
    --redefine-sym transfer_pid=oracle_transfer_pid \
    --redefine-sym find_task_by_pid_ns=oracle_find_task_by_pid_ns \
    --redefine-sym find_task_by_vpid=oracle_find_task_by_vpid \
    --redefine-sym find_get_task_by_vpid=oracle_find_get_task_by_vpid \
    --redefine-sym pidfd_get_pid=oracle_pidfd_get_pid \
    --redefine-sym pidfd_get_task=oracle_pidfd_get_task \
    --redefine-sym __x64_sys_pidfd_open=oracle___x64_sys_pidfd_open \
    --redefine-sym register_pidns_sysctls=oracle_register_pidns_sysctls \
    --redefine-sym unregister_pidns_sysctls=oracle_unregister_pidns_sysctls \
    --redefine-sym pid_idr_init=oracle_pid_idr_init \
    --redefine-sym __x64_sys_pidfd_getfd=oracle___x64_sys_pidfd_getfd \
    "$WORK/oracle.o"

gcc -O2 -Wall -Wextra -fno-omit-frame-pointer -fno-pie -no-pie \
    -Wl,-z,noexecstack \
    "$SCRIPT_DIR/pid_differential.c" "$WORK/oracle.o" "$WORK/rust.o" \
    -o "$WORK/pid_differential"

"$WORK/pid_differential"
