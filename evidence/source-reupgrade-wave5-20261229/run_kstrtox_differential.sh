#!/bin/bash
# Differentially execute the pristine C oracle object and the genuine Rust
# kstrtox object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/kstrtox-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/kstrtox.c.rs" "$OUT" >/dev/null
cp "$HERE/oracle-objects/kstrtox.o" "$OUT/kstrtox-oracle.o"
objcopy \
    --redefine-sym _parse_integer_fixup_radix=_parse_integer_fixup_radix_oracle \
    --redefine-sym _parse_integer_limit=_parse_integer_limit_oracle \
    --redefine-sym kstrtoull=kstrtoull_oracle \
    --redefine-sym kstrtoll=kstrtoll_oracle \
    --redefine-sym _kstrtoul=_kstrtoul_oracle \
    --redefine-sym _kstrtol=_kstrtol_oracle \
    --redefine-sym kstrtouint=kstrtouint_oracle \
    --redefine-sym kstrtoint=kstrtoint_oracle \
    --redefine-sym kstrtou16=kstrtou16_oracle \
    --redefine-sym kstrtos16=kstrtos16_oracle \
    --redefine-sym kstrtou8=kstrtou8_oracle \
    --redefine-sym kstrtos8=kstrtos8_oracle \
    --redefine-sym kstrtobool=kstrtobool_oracle \
    --redefine-sym kstrtoudec64=kstrtoudec64_oracle \
    --redefine-sym kstrtodec64=kstrtodec64_oracle \
    --redefine-sym kstrtobool_from_user=kstrtobool_from_user_oracle \
    --redefine-sym kstrtoull_from_user=kstrtoull_from_user_oracle \
    --redefine-sym kstrtoll_from_user=kstrtoll_from_user_oracle \
    --redefine-sym kstrtoul_from_user=kstrtoul_from_user_oracle \
    --redefine-sym kstrtol_from_user=kstrtol_from_user_oracle \
    --redefine-sym kstrtouint_from_user=kstrtouint_from_user_oracle \
    --redefine-sym kstrtoint_from_user=kstrtoint_from_user_oracle \
    --redefine-sym kstrtou16_from_user=kstrtou16_from_user_oracle \
    --redefine-sym kstrtos16_from_user=kstrtos16_from_user_oracle \
    --redefine-sym kstrtou8_from_user=kstrtou8_from_user_oracle \
    --redefine-sym kstrtos8_from_user=kstrtos8_from_user_oracle \
    "$OUT/kstrtox-oracle.o"

gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/kstrtox-differential" \
    "$HERE/kstrtox_differential.c" \
    "$OUT/kstrtox-oracle.o" \
    "$OUT/kstrtox.c.o"
"$OUT/kstrtox-differential"
