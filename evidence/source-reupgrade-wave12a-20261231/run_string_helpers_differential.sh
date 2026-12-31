#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust
# string_helpers object in a host harness.  Validation-only tooling; neither
# the harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/wave12a-string-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/string_helpers.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/string_helpers.o" "$OUT/string_helpers-oracle.o"
objcopy \
    --redefine-sym string_get_size=oracle_string_get_size \
    --redefine-sym parse_int_array=oracle_parse_int_array \
    --redefine-sym parse_int_array_user=oracle_parse_int_array_user \
    --redefine-sym string_unescape=oracle_string_unescape \
    --redefine-sym string_escape_mem=oracle_string_escape_mem \
    --redefine-sym kstrdup_quotable=oracle_kstrdup_quotable \
    --redefine-sym kstrdup_quotable_cmdline=oracle_kstrdup_quotable_cmdline \
    --redefine-sym kstrdup_quotable_file=oracle_kstrdup_quotable_file \
    --redefine-sym kstrdup_and_replace=oracle_kstrdup_and_replace \
    --redefine-sym kasprintf_strarray=oracle_kasprintf_strarray \
    --redefine-sym kfree_strarray=oracle_kfree_strarray \
    --redefine-sym devm_kasprintf_strarray=oracle_devm_kasprintf_strarray \
    --redefine-sym skip_spaces=oracle_skip_spaces \
    --redefine-sym strim=oracle_strim \
    --redefine-sym sysfs_streq=oracle_sysfs_streq \
    --redefine-sym match_string=oracle_match_string \
    --redefine-sym __sysfs_match_string=oracle___sysfs_match_string \
    --redefine-sym strreplace=oracle_strreplace \
    --redefine-sym memcpy_and_pad=oracle_memcpy_and_pad \
    "$OUT/string_helpers-oracle.o"

gcc -O2 -mno-sse -mno-sse2 -mno-mmx -fno-builtin -Wall -Wextra -Werror -Wno-unused-function -Wno-unused-variable -no-pie \
    -o "$OUT/string-helpers-differential" \
    "$HERE/string_helpers_differential.c" \
    "$OUT/string_helpers-oracle.o" \
    "$OUT/string_helpers.c.o"
"$OUT/string-helpers-differential"
