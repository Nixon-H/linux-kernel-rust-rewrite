#!/bin/sh
# Copy the Rust CRC8 module into a pinned upstream kernel tree and enable its KUnit test.
set -eu

if [ "$#" -ne 2 ]; then
    echo "usage: $0 KERNEL_TREE BUILD_TREE" >&2
    exit 2
fi

KERNEL_TREE=$1
BUILD_TREE=$2
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)

cp "$ROOT/kernel-integration/rust/kernel/crc8.rs" "$KERNEL_TREE/rust/kernel/crc8.rs"
python3 "$ROOT/scripts/patch_kernel_crc8.py" "$KERNEL_TREE"

if [ -f "$BUILD_TREE/.config" ]; then
    "$KERNEL_TREE/scripts/config" --file "$BUILD_TREE/.config" --enable RUST --enable KUNIT --enable RUST_KUNIT_TESTS --enable RUST_CRC8_KUNIT_TEST
fi
