#!/bin/bash
# Differentially execute the pristine C oracle object and the genuine Rust
# cmdline object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/cmdline-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/cmdline.c.rs" "$OUT" >/dev/null
cp "$HERE/oracle-objects/cmdline.o" "$OUT/cmdline-oracle.o"
objcopy \
    --redefine-sym get_option=get_option_oracle \
    --redefine-sym get_options=get_options_oracle \
    --redefine-sym memparse=memparse_oracle \
    --redefine-sym parse_option_str=parse_option_str_oracle \
    --redefine-sym next_arg=next_arg_oracle \
    "$OUT/cmdline-oracle.o"

gcc -O2 -fno-builtin -Wall -Wextra -Werror -no-pie \
    -o "$OUT/cmdline-differential" \
    "$HERE/cmdline_differential.c" \
    "$OUT/cmdline-oracle.o" \
    "$OUT/cmdline.c.o"
"$OUT/cmdline-differential"
