#!/bin/sh
# Reproduce the wave-7 tiny-unit host differential run from repository evidence
# and canonical kernel-rust sources.  The script is deliberately outside the
# kernel build: it links GCC oracle objects (symbol-prefixed) and genuine Rust
# objects into one host executable and compares exact return values.
set -eu

REPO=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
EVIDENCE="$REPO/evidence/source-reupgrade-wave7-20261229"
WORK=${WORK:-/tmp/tiny-differential-repro}
export RUSTUP_TOOLCHAIN=1.100.1
export RUSTC_BOOTSTRAP=1

rm -rf "$WORK"
mkdir -p "$WORK/oracle" "$WORK/rust"

for unit in bcd check_signature clz_ctz; do
    cp "$EVIDENCE/oracle-objects/$unit.o" "$WORK/oracle/$unit.o"
    objcopy --prefix-symbols=oracle_ "$WORK/oracle/$unit.o"
    python3 "$REPO/tools/compile_genuine_port.py" \
        "$REPO/kernel-rust/lib/$unit.c.rs" "$WORK/rust" \
        >"$WORK/$unit.compile.log" 2>&1 || {
            cat "$WORK/$unit.compile.log" >&2
            exit 1
        }
done

cc -O2 -Wall -Wextra -Werror -no-pie \
    "$EVIDENCE/tiny_differential.c" \
    "$WORK/oracle/bcd.o" "$WORK/oracle/check_signature.o" "$WORK/oracle/clz_ctz.o" \
    "$WORK/rust/bcd.c.o" "$WORK/rust/check_signature.c.o" "$WORK/rust/clz_ctz.c.o" \
    -o "$WORK/tiny_differential"

"$WORK/tiny_differential" | tee "$WORK/differential.log"

printf 'REPRO_ARTIFACTS\n'
sha256sum \
    "$REPO/kernel-rust/lib/bcd.c.rs" \
    "$REPO/kernel-rust/lib/check_signature.c.rs" \
    "$REPO/kernel-rust/lib/clz_ctz.c.rs" \
    "$WORK/rust/bcd.c.o" \
    "$WORK/rust/check_signature.c.o" \
    "$WORK/rust/clz_ctz.c.o" \
    "$WORK/tiny_differential" \
    "$EVIDENCE/tiny_differential.c" \
    "$EVIDENCE/run_tiny_differential.sh"
