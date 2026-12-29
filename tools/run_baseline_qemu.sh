#!/bin/bash
# Boot a built baseline kernel with a minimal initramfs and audit serial output.
# Usage: run_baseline_qemu.sh BZIMAGE LOG [TIMEOUT_SECONDS] [MEMORY_MB] [SMP]
set -euo pipefail

if [ "$#" -lt 2 ] || [ "$#" -gt 5 ]; then
    echo "usage: $0 BZIMAGE LOG [TIMEOUT_SECONDS] [MEMORY_MB] [SMP]" >&2
    exit 2
fi

BZIMAGE=$1
LOG=$2
TIMEOUT_SECONDS=${3:-60}
MEMORY_MB=${4:-1024}
SMP_COUNT=${5:-2}

if [ ! -f "$BZIMAGE" ]; then
    echo "bzImage missing: $BZIMAGE" >&2
    exit 2
fi
if ! command -v qemu-system-x86_64 >/dev/null 2>&1; then
    echo "qemu-system-x86_64 is required" >&2
    exit 2
fi
# The initramfs does not contain a dynamic linker or libc.  Use the project's
# static busybox build rather than whatever busybox happens to be in PATH:
# host busybox is commonly dynamically linked, and executing it then fails with
# ENOENT for its missing ELF interpreter before userspace ever starts.
BUSYBOX=${BUSYBOX:-/home/nixon/kernel-build-env/bin/busybox-static}
if [ ! -x "$BUSYBOX" ]; then
    echo "static busybox missing or not executable: $BUSYBOX" >&2
    exit 2
fi

GENCPIO=${GENCPIO:-/home/nixon/kernel-build-env/build/usr/gen_init_cpio}
if [ ! -x "$GENCPIO" ]; then
    echo "gen_init_cpio missing or not executable: $GENCPIO" >&2
    exit 2
fi

ROOT=$(mktemp -d /tmp/baseline-initramfs.XXXXXX)
trap 'rm -rf "$ROOT"' EXIT
cat > "$ROOT/init" <<'EOF_INIT'
#!/bin/sh
/bin/busybox --install -s /bin
echo INITRAMFS_ALIVE
mount -t proc proc /proc 2>/dev/null || true
mount -t sysfs sysfs /sys 2>/dev/null || true
echo KERNEL_VERSION_BEGIN
cat /proc/version
echo KERNEL_VERSION_END
echo INITRAMFS_TESTS_COMPLETE
poweroff -f
EOF_INIT
chmod +x "$ROOT/init"
# gen_init_cpio encodes device nodes in the archive without requiring root or
# passwordless sudo on the host.
{
    echo 'dir /bin 0755 0 0'
    echo 'dir /sbin 0755 0 0'
    echo 'dir /proc 0755 0 0'
    echo 'dir /sys 0755 0 0'
    echo 'dir /dev 0755 0 0'
    echo 'nod /dev/console 0622 0 0 c 5 1'
    echo 'nod /dev/null 0666 0 0 c 1 3'
    echo "file /init $ROOT/init 0755 0 0"
    echo "file /bin/busybox $BUSYBOX 0755 0 0"
    echo 'slink /bin/sh busybox 0755 0 0'
} > "$ROOT/spec"
"$GENCPIO" "$ROOT/spec" | gzip -9 > "$ROOT.initramfs"

set +e
timeout "$TIMEOUT_SECONDS" qemu-system-x86_64 \
    -machine accel=kvm -cpu host \
    -m "$MEMORY_MB" -smp "$SMP_COUNT" \
    -kernel "$BZIMAGE" \
    -initrd "$ROOT.initramfs" \
    -append "console=ttyS0,115200 loglevel=7 panic=-1 ${EXTRA_CMDLINE:-}" \
    -nographic -no-reboot \
    </dev/null > "$LOG" 2>&1
qemu_rc=$?
set -e
rm -f "$ROOT.initramfs"

python3 - "$LOG" "$qemu_rc" <<'PY'
import re
import sys

path = sys.argv[1]
qemu_rc = int(sys.argv[2])
raw = open(path, "rb").read().decode("utf-8", "replace").replace("\r", "")
failure_patterns = [
    "Kernel panic",
    "BUG:",
    "WARNING:",
    "Oops",
    "not ok",
    "Call Trace",
    "RIP:",
    "general protection",
]
failures = {p: sum(1 for line in raw.splitlines() if p in line) for p in failure_patterns}
suites = []
for line in raw.splitlines():
    # KUnit suite names may contain hyphens (for example math-int_sqrt), so
    # accept every non-whitespace suite token.  The older alphanumeric-only
    # pattern silently undercounted the top-level KTAP population.
    match = re.match(r"^ok (\d+) (\S+)\s*$", line)
    if match:
        suites.append((int(match.group(1)), match.group(2)))
# These are sums of explicitly emitted aggregate lines, not a guaranteed
# leaf-test census: a few minimal migration TAP suites omit `# Totals` even
# though their top-level suite result is still represented in `suites` and the
# zero-`not ok` failure-pattern gate.  Keep the historical field names for
# comparable audit output.
totals = re.findall(r"# Totals: pass:(\d+) fail:(\d+) skip:(\d+) total:(\d+)", raw)
summary = {
    "qemu_rc": qemu_rc,
    "initramfs_alive": raw.count("INITRAMFS_ALIVE"),
    "initramfs_tests_complete": raw.count("INITRAMFS_TESTS_COMPLETE"),
    "top_level_ok_suites": len(suites),
    "kunit_pass": sum(int(x[0]) for x in totals),
    "kunit_fail": sum(int(x[1]) for x in totals),
    "kunit_skip": sum(int(x[2]) for x in totals),
    "kunit_total": sum(int(x[3]) for x in totals),
    "failure_patterns": failures,
}
print("QEMU_AUDIT " + " ".join(f"{k}={v}" for k, v in summary.items() if k != "failure_patterns"))
print("QEMU_FAILURE_PATTERNS " + " ".join(f"{k}:{v}" for k, v in failures.items()))

hard_fail = (
    summary["initramfs_alive"] != 1
    or summary["initramfs_tests_complete"] != 1
    or summary["kunit_fail"] != 0
    or any(failures.values())
    or qemu_rc not in (0, 124)
)
sys.exit(1 if hard_fail else 0)
PY
