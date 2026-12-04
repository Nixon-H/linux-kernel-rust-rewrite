#!/bin/sh
# Prepare the free/local kernel build toolchain without root privileges.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
CACHE="$ROOT/.cache"
LLVM_URL="https://cdn.kernel.org/pub/tools/llvm/rust/files/llvm-23.1.7-rust-1.100.1-x86_64.tar.xz"
LLVM_SHA256="2237691afa1a851cdd88360e73fccbe60f1925af4a26515b4eab543a4db370bd"
mkdir -p "$CACHE/debs" "$CACHE/local-tools"

if [ ! -x "$CACHE/llvm-rust/bin/rustc" ]; then
    curl -fL --retry 3 -o "$CACHE/llvm-rust.tar.xz" "$LLVM_URL"
    echo "$LLVM_SHA256  $CACHE/llvm-rust.tar.xz" | sha256sum -c -
    rm -rf "$CACHE/llvm-rust"
    mkdir -p "$CACHE/llvm-rust"
    tar -xJf "$CACHE/llvm-rust.tar.xz" -C "$CACHE/llvm-rust" --strip-components=1
fi

if [ ! -x "$CACHE/bindgen/bin/bindgen" ]; then
    "$CACHE/llvm-rust/bin/cargo" install --locked bindgen-cli --version 0.72.1 --root "$CACHE/bindgen"
fi

# These distro packages are downloaded as ordinary unprivileged artifacts and extracted locally.
# Needed because kernel objtool/kconfig require libelf, bison, flex, m4 and pahole.
if [ ! -x "$CACHE/local-tools/usr/bin/bison" ] || [ ! -f "$CACHE/local-tools/usr/include/gelf.h" ]; then
    cd "$CACHE/debs"
    apt download flex bison m4 libelf-dev zlib1g-dev >/dev/null
    for package in flex_*.deb bison_*.deb m4_*.deb libelf-dev_*.deb zlib1g-dev_*.deb; do
        dpkg-deb -x "$package" "$CACHE/local-tools"
    done
fi
