#!/bin/sh
# Copy repository-owned Rust kernel modules into a pinned upstream tree and enable their tests.
set -eu

if [ "$#" -ne 2 ]; then
    echo "usage: $0 KERNEL_TREE BUILD_TREE" >&2
    exit 2
fi

KERNEL_TREE=$1
BUILD_TREE=$2
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)

for source in "$ROOT"/kernel-integration/rust/kernel/*.rs; do
    cp "$source" "$KERNEL_TREE/rust/kernel/$(basename "$source")"
done
python3 "$ROOT/scripts/patch_kernel_rust.py" "$KERNEL_TREE" "$ROOT/kernel-integration/rust/kernel"

if [ -f "$BUILD_TREE/.config" ]; then
    "$KERNEL_TREE/scripts/config" --file "$BUILD_TREE/.config" --enable RUST --enable KUNIT --enable RUST_KUNIT_TESTS
    for source in "$ROOT"/kernel-integration/rust/kernel/*.rs; do
        module=$(basename "$source" .rs | tr '[:lower:]' '[:upper:]')
        "$KERNEL_TREE/scripts/config" --file "$BUILD_TREE/.config" --enable "RUST_${module}_KUNIT_TEST"
    done
fi
