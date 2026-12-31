#!/bin/sh
# Build and run the host-only mm/util differential harness.
# Usage: run_util_differential.sh /path/to/rust/util.c.o
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
RUST_OBJ=${1:-/tmp/wave14b-work/util-compile/util.c.o}
ORACLE_OBJ=/home/nixon/kernel-build-env/build/mm/util.o
WORK=$(mktemp -d /tmp/util-diff.XXXXXX)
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

# Rename oracle definitions only in host copies; kernel input artifacts remain
# untouched.  This is the same dual-object linkage methodology used for pid.
objcopy \
    --redefine-sym kfree_const=oracle_kfree_const \
    --redefine-sym kstrdup=oracle_kstrdup \
    --redefine-sym kstrdup_const=oracle_kstrdup_const \
    --redefine-sym kstrndup=oracle_kstrndup \
    --redefine-sym kmemdup_noprof=oracle_kmemdup_noprof \
    --redefine-sym kmemdup_array=oracle_kmemdup_array \
    --redefine-sym kvmemdup=oracle_kvmemdup \
    --redefine-sym kmemdup_nul=oracle_kmemdup_nul \
    --redefine-sym memdup_user=oracle_memdup_user \
    --redefine-sym vmemdup_user=oracle_vmemdup_user \
    --redefine-sym strndup_user=oracle_strndup_user \
    --redefine-sym memdup_user_nul=oracle_memdup_user_nul \
    --redefine-sym vma_is_stack_for_current=oracle_vma_is_stack_for_current \
    --redefine-sym vma_set_file=oracle_vma_set_file \
    --redefine-sym randomize_stack_top=oracle_randomize_stack_top \
    --redefine-sym randomize_page=oracle_randomize_page \
    --redefine-sym __account_locked_vm=oracle___account_locked_vm \
    --redefine-sym account_locked_vm=oracle_account_locked_vm \
    --redefine-sym vm_mmap_pgoff=oracle_vm_mmap_pgoff \
    --redefine-sym vm_mmap=oracle_vm_mmap \
    --redefine-sym __vmalloc_array_noprof=oracle___vmalloc_array_noprof \
    --redefine-sym vmalloc_array_noprof=oracle_vmalloc_array_noprof \
    --redefine-sym __vcalloc_noprof=oracle___vcalloc_noprof \
    --redefine-sym vcalloc_noprof=oracle_vcalloc_noprof \
    --redefine-sym folio_anon_vma=oracle_folio_anon_vma \
    --redefine-sym folio_mapping=oracle_folio_mapping \
    --redefine-sym folio_copy=oracle_folio_copy \
    --redefine-sym folio_mc_copy=oracle_folio_mc_copy \
    --redefine-sym vm_commit_limit=oracle_vm_commit_limit \
    --redefine-sym vm_memory_committed=oracle_vm_memory_committed \
    --redefine-sym __vm_enough_memory=oracle___vm_enough_memory \
    --redefine-sym get_cmdline=oracle_get_cmdline \
    --redefine-sym memcmp_pages=oracle_memcmp_pages \
    --redefine-sym mem_dump_obj=oracle_mem_dump_obj \
    --redefine-sym page_offline_freeze=oracle_page_offline_freeze \
    --redefine-sym page_offline_thaw=oracle_page_offline_thaw \
    --redefine-sym page_offline_begin=oracle_page_offline_begin \
    --redefine-sym page_offline_end=oracle_page_offline_end \
    --redefine-sym snapshot_page=oracle_snapshot_page \
    --redefine-sym folio_pte_batch=oracle_folio_pte_batch \
    --redefine-sym compat_set_desc_from_vma=oracle_compat_set_desc_from_vma \
    --redefine-sym __compat_vma_mmap=oracle___compat_vma_mmap \
    --redefine-sym compat_vma_mmap=oracle_compat_vma_mmap \
    --redefine-sym mmap_action_prepare=oracle_mmap_action_prepare \
    --redefine-sym mmap_action_complete=oracle_mmap_action_complete \
    --redefine-sym sysctl_admin_reserve_kbytes=oracle_sysctl_admin_reserve_kbytes \
    --redefine-sym sysctl_user_reserve_kbytes=oracle_sysctl_user_reserve_kbytes \
    --redefine-sym sysctl_overcommit_memory=oracle_sysctl_overcommit_memory \
    --redefine-sym sysctl_max_map_count=oracle_sysctl_max_map_count \
    --redefine-sym vm_committed_as=oracle_vm_committed_as \
    --redefine-sym sysctl_overcommit_kbytes=oracle_sysctl_overcommit_kbytes \
    --redefine-sym sysctl_overcommit_ratio=oracle_sysctl_overcommit_ratio \
    --redefine-sym init_user_buckets=oracle_init_user_buckets \
    --globalize-symbol=oracle_sysctl_overcommit_kbytes \
    --globalize-symbol=oracle_sysctl_overcommit_ratio \
    --globalize-symbol=oracle_init_user_buckets \
    "$WORK/oracle.o"

# Expose the corresponding Rust implementation-private static state under
# distinct validation-only names so every scenario seeds both objects equally.
objcopy \
    --redefine-sym sysctl_overcommit_kbytes=rust_sysctl_overcommit_kbytes \
    --redefine-sym sysctl_overcommit_ratio=rust_sysctl_overcommit_ratio \
    --redefine-sym init_user_buckets=rust_init_user_buckets \
    --globalize-symbol=rust_sysctl_overcommit_kbytes \
    --globalize-symbol=rust_sysctl_overcommit_ratio \
    --globalize-symbol=rust_init_user_buckets \
    "$WORK/rust.o"

gcc -O2 -Wall -Wextra -Wno-unused-parameter -fno-builtin \
    -fno-omit-frame-pointer -fno-pie -no-pie -Wl,-z,noexecstack \
    "$SCRIPT_DIR/util_differential.c" "$WORK/oracle.o" "$WORK/rust.o" \
    -o "$WORK/util_differential"

"$WORK/util_differential"
