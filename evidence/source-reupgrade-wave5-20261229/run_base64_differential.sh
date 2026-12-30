#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust base64
# object in a host harness.  Validation-only tooling.
set -euo pipefail
ROOT=/home/nixon/linux-kernel-rust-rewrite
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/base64-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1
python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/base64.c.rs" "$OUT" >/dev/null
cp "$HERE/oracle-objects/base64.o" "$OUT/base64-oracle.o"
# The GCC oracle references its local tables through section-relative .rodata
# relocations.  Co-linking without renaming would merge both objects' .rodata
# sections and retarget the oracle to the start of the combined section,
# manufacturing a host-harness memory fault that is not present in the kernel
# link.  Keep the validation oracle's data section distinct before linking.
objcopy \
    --rename-section .rodata=.rodata.oracle \
    --redefine-sym base64_encode=base64_encode_oracle \
    --redefine-sym base64_decode=base64_decode_oracle \
    "$OUT/base64-oracle.o"
gcc -O2 -fno-builtin -Wall -Wextra -Werror -no-pie \
    -o "$OUT/base64-differential" \
    "$HERE/base64_differential.c" \
    "$OUT/base64-oracle.o" \
    "$OUT/base64.c.o"
"$OUT/base64-differential"
