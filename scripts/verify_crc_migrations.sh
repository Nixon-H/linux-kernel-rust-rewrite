#!/bin/sh
# Build and validate the Rust-backed CRC C ABI migrations in the target kernel environment.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
CACHE="$ROOT/.cache"
KSRC="${1:-$CACHE/linux-7.3.7}"
KOUT="${2:-$CACHE/kernel-build}"
TARBALL="$CACHE/linux-7.3.7.tar.xz"
VMLINUX="$KOUT/vmlinux"
LOG="$CACHE/qemu-kunit.log"
RESULTS="$CACHE/kunit-results.json"

[ -f "$TARBALL" ] || { echo "missing pinned kernel tarball: $TARBALL" >&2; exit 2; }

echo "[1/4] checking migration patch series against pristine Linux 7.3.7 files"
TMP=$(mktemp -d "$CACHE/crc-patch-rehearsal.XXXXXX")
trap 'rm -rf "$TMP"' EXIT HUP INT TERM
TAR_FILES=""
for file in \
    lib/crc/Kconfig \
    lib/crc/crc4.c \
    lib/crc/crc7.c \
    lib/crc/crc8.c \
    lib/crc/crc16.c \
    lib/crc/crc-ccitt.c \
    lib/crc/crc-itu-t.c \
    include/linux/crc-ccitt.h \
    include/linux/crc-itu-t.h \
    lib/crc/tests/crc_kunit.c \
    lib/math/Kconfig \
    lib/math/gcd.c \
    rust/bindings/bindings_helper.h
do
    mkdir -p "$TMP/$(dirname "$file")"
    TAR_FILES="$TAR_FILES linux-7.3.7/$file"
done
# Extract in one tar pass; scanning the compressed kernel archive once per file is needlessly slow.
# shellcheck disable=SC2086
tar -xJf "$TARBALL" -C "$TMP" --strip-components=1 $TAR_FILES
for patch_file in "$ROOT"/kernel-integration/migrations/*.patch; do
    patch -d "$TMP" -p1 <"$patch_file" >/dev/null
done
if grep -R 'CONFIG_RUST_.*_ABI' "$TMP/lib/crc" "$TMP/lib/math" >/dev/null 2>&1; then
    echo "optional C fallback configuration remains in migration" >&2
    exit 1
fi
for file in lib/crc/crc4.c lib/crc/crc7.c lib/crc/crc8.c lib/crc/crc16.c lib/crc/crc-ccitt.c lib/crc/crc-itu-t.c lib/math/gcd.c; do
    if grep -Eq '#if(n?def)?.*RUST|#else' "$TMP/$file"; then
        echo "conditional C fallback remains in $file" >&2
        exit 1
    fi
done

echo "[2/4] building kernel"
REPRO_CONFIG=1 "$ROOT/scripts/build_kernel.sh" "$KSRC" "$KOUT" >"$CACHE/verify-crc-build.log" 2>&1

echo "[3/4] checking C ABI delegation to Rust symbols"
check_delegation() {
    public=$1
    rust=$2
    nm "$VMLINUX" | grep -q " $rust$" || { echo "missing Rust symbol: $rust" >&2; exit 1; }
    nm "$VMLINUX" | grep -q " $public$" || { echo "missing public ABI symbol: $public" >&2; exit 1; }
    objdump -d "$VMLINUX" --disassemble="$public" 2>/dev/null | grep -q "call.*<$rust>" || {
        echo "$public does not directly call $rust" >&2
        exit 1
    }
}
check_delegation crc4 rust_crc4
check_delegation crc7_be rust_crc7_be
check_delegation crc8 rust_crc8
check_delegation crc8_populate_msb rust_crc8_populate_msb
check_delegation crc8_populate_lsb rust_crc8_populate_lsb
check_delegation crc16 rust_crc16
check_delegation crc_ccitt rust_crc_ccitt
check_delegation crc_itu_t rust_crc_itu_t
check_delegation crc_ccitt_byte rust_crc_ccitt_byte
check_delegation crc_itu_t_byte rust_crc_itu_t_byte

echo "[4/4] booting QEMU and validating public-C-ABI KUnit results"
KUNIT_FILTER='crc.crc*' QEMU_TIMEOUT=45 "$ROOT/scripts/run_qemu_kunit.sh" "$KOUT" >"$CACHE/verify-crc-qemu.log" 2>&1
python3 - "$LOG" "$RESULTS" <<'PY'
import json
import re
import sys
from pathlib import Path

log = Path(sys.argv[1]).read_text(errors="replace")
results = json.loads(Path(sys.argv[2]).read_text())
required_cases = [
    "crc4_test",
    "crc7_be_test",
    "crc8_msb_test",
    "crc8_lsb_test",
    "crc16_test",
    "crc_ccitt_test",
    "crc_itu_t_test",
    "crc_migration_benchmark",
]
missing = [case for case in required_cases if not re.search(rf"\bok \d+ {re.escape(case)}\b", log)]
if missing:
    raise SystemExit(f"missing passing KUnit cases: {', '.join(missing)}")
crc = next((suite for suite in results["suites"] if suite["name"] == "crc"), None)
if crc is None or crc["fail"] != 0 or crc["pass"] < len(required_cases):
    raise SystemExit(f"crc suite did not pass required cases: {crc!r}")
for name in ("crc8-msb", "crc16", "crc-ccitt", "crc-itu-t"):
    if not re.search(rf"{re.escape(name)} len=16384 .*abi_time=", log):
        raise SystemExit(f"missing comparative benchmark line for {name}")
print(f"kunit_crc=pass:{crc['pass']} fail:{crc['fail']} skip:{crc['skip']} total:{crc['total']}")
print("crc_abi_delegation=pass")
print("crc_comparative_benchmarks=present")
PY

echo "verify_crc_migrations=pass"
