#!/bin/sh
# End-to-end regression check for the gcd C-ABI implementation migration.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
CACHE="$ROOT/.cache"
KSRC="$CACHE/linux-7.3.7"
KOUT="$CACHE/kernel-build"
VMLINUX="$KOUT/vmlinux"
LOG="$CACHE/qemu-kunit.log"
RESULTS="$CACHE/kunit-results.json"

[ -x "$CACHE/llvm-rust/bin/rustc" ] || { echo "kernel toolchain missing" >&2; exit 2; }
[ -f "$KSRC/Makefile" ] || { echo "kernel source missing" >&2; exit 2; }

echo "[1/3] building kernel"
scripts/build_kernel.sh "$KSRC" "$KOUT" >"$CACHE/verify-gcd-build.log" 2>&1

echo "[2/3] checking C ABI delegation to Rust"
nm "$VMLINUX" | grep -q ' rust_gcd$' || { echo "missing rust_gcd" >&2; exit 1; }
nm "$VMLINUX" | grep -q ' gcd$' || { echo "missing gcd" >&2; exit 1; }
objdump -d "$VMLINUX" --disassemble=gcd 2>/dev/null | grep -q 'call.*<rust_gcd>' || {
    echo "gcd does not directly call rust_gcd" >&2
    exit 1
}

echo "[3/3] booting QEMU and validating gcd KUnit results"
KUNIT_FILTER='*gcd*' QEMU_TIMEOUT=25 scripts/run_qemu_kunit.sh "$KOUT" >"$CACHE/verify-gcd-qemu.log" 2>&1
python3 - "$LOG" "$RESULTS" <<'PY'
import json
import re
import sys
from pathlib import Path

log = Path(sys.argv[1]).read_text(errors="replace")
results = json.loads(Path(sys.argv[2]).read_text())
if not re.search(r"# gcd_test: pass:11 fail:0", log):
    raise SystemExit("upstream gcd_test did not pass all 11 parameterized cases")
suites = {suite["name"]: suite for suite in results["suites"]}
for name in ("gcd_test", "rust_gcd"):
    suite = suites.get(name)
    if suite is None or suite["fail"] != 0:
        raise SystemExit(f"{name} did not pass: {suite!r}")
print(f"gcd_test=pass:{suites['gcd_test']['pass']} fail:{suites['gcd_test']['fail']}")
print(f"rust_gcd=pass:{suites['rust_gcd']['pass']} fail:{suites['rust_gcd']['fail']}")
print("gcd_abi_delegation=pass")
PY

echo "verify_gcd_migration=pass"
