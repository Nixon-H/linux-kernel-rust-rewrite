#!/bin/sh
# Compare deterministic CRC8 outputs from the safe Rust port and the transcribed C reference.
set -eu

build_dir="${TMPDIR:-/tmp}/linux-rust-crc8-diff"
mkdir -p "$build_dir"
cc -std=c11 -O2 -Wall -Wextra -Werror tests/reference/crc8_reference.c -o "$build_dir/crc8-reference"
cargo run --quiet --bin crc8diff > "$build_dir/rust.out"
"$build_dir/crc8-reference" > "$build_dir/c-reference.out"
diff -u "$build_dir/c-reference.out" "$build_dir/rust.out"
echo "CRC8 differential vectors match"
