#!/bin/sh
# Idempotently apply project Rust migration patches to a cached upstream kernel tree.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
KSRC="${1:-$ROOT/.cache/linux-7.3.7}"

for patch_file in "$ROOT"/kernel-integration/migrations/*.patch; do
    [ -e "$patch_file" ] || exit 0
    if patch -d "$KSRC" -p1 --dry-run <"$patch_file" >/dev/null 2>&1; then
        patch -d "$KSRC" -p1 <"$patch_file" >/dev/null
        echo "applied $(basename "$patch_file")"
    elif patch -d "$KSRC" -p1 -R --dry-run <"$patch_file" >/dev/null 2>&1; then
        echo "already applied $(basename "$patch_file")"
    else
        echo "migration patch neither applies nor is already applied: $patch_file" >&2
        exit 1
    fi
done
