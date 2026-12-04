#!/bin/sh
# Idempotently apply repository-owned upstream kernel fix patches.
set -eu

if [ "$#" -ne 1 ]; then
    echo "usage: $0 KERNEL_TREE" >&2
    exit 2
fi
KERNEL_TREE=$1
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)

for patch_file in "$ROOT"/kernel-integration/fixes/*.patch; do
    [ -e "$patch_file" ] || exit 0
    if patch -d "$KERNEL_TREE" -p1 --dry-run <"$patch_file" >/dev/null 2>&1; then
        patch -d "$KERNEL_TREE" -p1 <"$patch_file" >/dev/null
        echo "applied $(basename "$patch_file")"
    elif patch -d "$KERNEL_TREE" -p1 -R --dry-run <"$patch_file" >/dev/null 2>&1; then
        echo "already applied $(basename "$patch_file")"
    else
        echo "patch does not apply: $patch_file" >&2
        exit 1
    fi
done
