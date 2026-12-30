#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust hexdump
# object in a host harness.  Validation-only tooling; neither the harness nor
# the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/wave11a-hexdump-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/hexdump.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/hexdump.o" "$OUT/hexdump-oracle.o"
objcopy \
    --redefine-sym hex_asc=hex_asc_oracle \
    --redefine-sym hex_asc_upper=hex_asc_upper_oracle \
    --redefine-sym hex_to_bin=hex_to_bin_oracle \
    --redefine-sym hex2bin=hex2bin_oracle \
    --redefine-sym bin2hex=bin2hex_oracle \
    --redefine-sym hex_dump_to_buffer=hex_dump_to_buffer_oracle \
    --redefine-sym print_hex_dump=print_hex_dump_oracle \
    "$OUT/hexdump-oracle.o"

gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/hexdump-differential" \
    "$HERE/hexdump_differential.c" \
    "$HERE/variadic_trampoline.S" \
    "$OUT/hexdump-oracle.o" \
    "$OUT/hexdump.c.o"
"$OUT/hexdump-differential"
