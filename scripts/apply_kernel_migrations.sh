#!/bin/sh
# Idempotently apply project Rust migration patches to a cached upstream kernel tree.
# Stamps prevent earlier overlapping patches from being reapplied after later patches
# have changed neighbouring lines in shared files such as Kconfig/bindings headers.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
KSRC="${1:-$ROOT/.cache/linux-7.3.7}"
STAMPS="$KSRC/.rust-migration-stamps"
mkdir -p "$STAMPS"

for patch_file in "$ROOT"/kernel-integration/migrations/*.patch; do
    [ -e "$patch_file" ] || exit 0
    name=$(basename "$patch_file")
    stamp="$STAMPS/$name.applied"
    if [ -f "$stamp" ]; then
        echo "already applied $name"
        continue
    fi
    if patch -d "$KSRC" -p1 --dry-run <"$patch_file" >/dev/null 2>&1; then
        patch -d "$KSRC" -p1 <"$patch_file" >/dev/null
        touch "$stamp"
        echo "applied $name"
    elif patch -d "$KSRC" -p1 -R --dry-run <"$patch_file" >/dev/null 2>&1; then
        touch "$stamp"
        echo "already applied $name"
    else
        echo "migration patch neither applies nor is already applied: $patch_file" >&2
        exit 1
    fi
done
