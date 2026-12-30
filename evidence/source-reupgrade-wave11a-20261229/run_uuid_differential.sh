#!/bin/bash
# Differentially execute the pristine C oracle object and genuine Rust uuid
# object in a host harness.  Validation-only tooling; neither the harness nor
# the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
BUILD=/home/nixon/kernel-build-env/build
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/wave11a-uuid-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/uuid.c.rs" "$OUT" >/dev/null
cp "$BUILD/lib/uuid.o" "$OUT/uuid-oracle.o"
objcopy \
    --redefine-sym guid_null=guid_null_oracle \
    --redefine-sym uuid_null=uuid_null_oracle \
    --redefine-sym guid_index=guid_index_oracle \
    --redefine-sym uuid_index=uuid_index_oracle \
    --redefine-sym generate_random_uuid=generate_random_uuid_oracle \
    --redefine-sym generate_random_guid=generate_random_guid_oracle \
    --redefine-sym guid_gen=guid_gen_oracle \
    --redefine-sym uuid_gen=uuid_gen_oracle \
    --redefine-sym uuid_is_valid=uuid_is_valid_oracle \
    --redefine-sym guid_parse=guid_parse_oracle \
    --redefine-sym uuid_parse=uuid_parse_oracle \
    "$OUT/uuid-oracle.o"

gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/uuid-differential" \
    "$HERE/uuid_differential.c" \
    "$OUT/uuid-oracle.o" \
    "$OUT/uuid.c.o"
"$OUT/uuid-differential"
