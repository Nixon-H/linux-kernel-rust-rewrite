#!/bin/bash
# Differentially execute the pristine C oracle object and the genuine Rust
# errseq object in a host harness.  Validation-only tooling; neither the
# harness nor the renamed oracle participates in the kernel build.
set -euo pipefail

ROOT=/home/nixon/linux-kernel-rust-rewrite
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=$(mktemp -d /tmp/errseq-differential.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
export RUSTUP_TOOLCHAIN=1.100.1

python3 "$ROOT/tools/compile_genuine_port.py" \
    "$ROOT/kernel-rust/lib/errseq.c.rs" "$OUT" >/dev/null
cp "$HERE/oracle-objects/errseq.o" "$OUT/errseq-oracle.o"
objcopy \
    --redefine-sym errseq_set=errseq_set_oracle \
    --redefine-sym errseq_sample=errseq_sample_oracle \
    --redefine-sym errseq_check=errseq_check_oracle \
    --redefine-sym errseq_check_and_advance=errseq_check_and_advance_oracle \
    "$OUT/errseq-oracle.o"
gcc -O2 -Wall -Wextra -Werror -no-pie \
    -o "$OUT/errseq-differential" \
    "$HERE/errseq_differential.c" \
    "$OUT/errseq-oracle.o" \
    "$OUT/errseq.c.o"
"$OUT/errseq-differential"
