#!/bin/bash
# Build a reconstructed Linux 7.3.7 baseline tree in a clean out-of-tree directory.
# Usage: build_baseline_kernel.sh TREE BUILD_DIR CONFIG [JOBS]
set -euo pipefail

if [ "$#" -lt 3 ] || [ "$#" -gt 4 ]; then
    echo "usage: $0 TREE BUILD_DIR CONFIG [JOBS]" >&2
    exit 2
fi

TREE=$1
BUILD_DIR=$2
CONFIG=$3
JOBS=${4:-2}

if [ ! -f "$TREE/Makefile" ]; then
    echo "kernel tree missing: $TREE" >&2
    exit 2
fi
if [ ! -f "$CONFIG" ]; then
    echo "config missing: $CONFIG" >&2
    exit 2
fi

unset RUST_LOG
rm -rf "$BUILD_DIR"
mkdir -p "$BUILD_DIR"
cp "$CONFIG" "$BUILD_DIR/.config"

cd "$TREE"
{
    echo "BUILD_START $(date -u +%FT%TZ)"
    rustc --version
    rustfmt --version
    clang --version | head -1
    bindgen --version
    make "O=$BUILD_DIR" LLVM=1 olddefconfig
    set +e
    make "O=$BUILD_DIR" LLVM=1 "-j$JOBS"
    rc=$?
    set -e
    echo "BUILD_RC=$rc"
    echo "BUILD_END $(date -u +%FT%TZ)"
    exit "$rc"
}
