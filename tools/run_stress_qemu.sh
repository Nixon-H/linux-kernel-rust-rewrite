#!/bin/bash
# Boot a built kernel with a generated stress initramfs and audit the result.
# Usage: run_stress_qemu.sh BZIMAGE LOG [TIMEOUT_SECONDS] [MEMORY_MB] [SMP] [MODE]
#
# MODE is smoke, quick, soak, full, or probe.  The initramfs contains static busybox
# plus tools/stress_helper.c compiled as a static binary.  Guest tests emit
# STRESS_PASS/STRESS_FAIL lines; tools/audit_stress_log.py performs the
# machine-parseable post-run audit.
set -euo pipefail

if [ "$#" -lt 2 ] || [ "$#" -gt 6 ]; then
    echo "usage: $0 BZIMAGE LOG [TIMEOUT_SECONDS] [MEMORY_MB] [SMP] [MODE]" >&2
    exit 2
fi

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
BZIMAGE=$1
LOG=$2
MODE=${6:-quick}
case "$LOG" in
    *.log) RESULT_LOG=${STRESS_RESULT_LOG:-"${LOG%.log}.stress.log"} ;;
    *)     RESULT_LOG=${STRESS_RESULT_LOG:-"$LOG.stress.log"} ;;
esac
SOAK_SECONDS=${STRESS_SOAK_SECONDS:-240}

case "$MODE" in
    smoke) DEFAULT_TIMEOUT=90 ;;
    probe) DEFAULT_TIMEOUT=70 ;;
    quick) DEFAULT_TIMEOUT=180 ;;
    soak)  DEFAULT_TIMEOUT=$((SOAK_SECONDS + 120)) ;;
    full)  DEFAULT_TIMEOUT=$((SOAK_SECONDS + 180)) ;;
    *)
        echo "unknown stress mode: $MODE (expected smoke, quick, soak, full, or probe)" >&2
        exit 2
        ;;
esac

TIMEOUT_SECONDS=${3:-$DEFAULT_TIMEOUT}
MEMORY_MB=${4:-512}
SMP_COUNT=${5:-2}

if [ ! -f "$BZIMAGE" ]; then
    echo "bzImage missing: $BZIMAGE" >&2
    exit 2
fi
if ! command -v qemu-system-x86_64 >/dev/null 2>&1; then
    echo "qemu-system-x86_64 is required" >&2
    exit 2
fi
if ! [[ "$TIMEOUT_SECONDS" =~ ^[0-9]+$ ]] || ! [[ "$MEMORY_MB" =~ ^[0-9]+$ ]] || ! [[ "$SMP_COUNT" =~ ^[0-9]+$ ]]; then
    echo "timeout, memory, and smp must be nonnegative decimal integers" >&2
    exit 2
fi
if [ "$MEMORY_MB" -lt 192 ]; then
    echo "memory must be at least 192 MiB for the memory-pressure battery" >&2
    exit 2
fi
if [ "$SMP_COUNT" -lt 1 ]; then
    echo "smp must be at least 1" >&2
    exit 2
fi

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
CC=${CC:-gcc}
if ! command -v "$CC" >/dev/null 2>&1; then
    echo "C compiler missing: $CC" >&2
    exit 2
fi

ROOT=$(mktemp -d /tmp/stress-initramfs.XXXXXX)
trap 'rm -rf "$ROOT"' EXIT

# Keep the helper build deterministic for a given source/compiler invocation,
# but do not cache it in the repository or object tree.  Static linking is
# required because the initramfs has no dynamic loader or libc.
"$CC" -static -O2 -Wall -Wextra -Werror -pthread \
    "$SCRIPT_DIR/stress_helper.c" -o "$ROOT/stress_helper"

cat > "$ROOT/init" <<EOF_INIT
#!/bin/sh
/bin/busybox --install -s /bin
# Kernel printk remains on ttyS0.  All machine-readable userspace verdicts go
# to the independent second serial port so asynchronous boot/KUnit printk
# drainage cannot byte-interleave with stress evidence.
exec </dev/null >/dev/ttyS1 2>&1
echo STRESS_INITRAMFS_ALIVE
proc_mounted=0
sysfs_mounted=0
fs_backend=ramfs
if mount -t proc proc /proc 2>/dev/null; then
    proc_mounted=1
    echo STRESS_INFO mount_proc status=mounted
else
    echo STRESS_SKIP mount_proc reason=procfs_unavailable
fi
if mount -t sysfs sysfs /sys 2>/dev/null; then
    sysfs_mounted=1
    echo STRESS_INFO mount_sysfs status=mounted
else
    echo STRESS_SKIP mount_sysfs reason=sysfs_unavailable
fi
if mount -t tmpfs -o mode=1777 tmpfs /tmp 2>/dev/null; then
    fs_backend=tmpfs
    echo STRESS_INFO mount_tmpfs status=mounted
else
    echo STRESS_SKIP mount_tmpfs reason=tmpfs_unavailable
fi

echo STRESS_INFO harness mode=$MODE requested_smp=$SMP_COUNT memory_mb=$MEMORY_MB timeout_s=$TIMEOUT_SECONDS soak_seconds=$SOAK_SECONDS fs_backend=\$fs_backend
tests=0
failures=0

run_test() {
    stress_name=\$1
    shift
    tests=\$((tests + 1))
    echo STRESS_BEGIN \$stress_name
    if /bin/stress_helper \$stress_name "\$@"; then
        echo STRESS_END \$stress_name rc=0
    else
        rc=\$?
        echo STRESS_END \$stress_name rc=\$rc
        echo STRESS_FAIL \${stress_name}_orchestration reason=helper_exit rc=\$rc
        failures=\$((failures + 1))
    fi
}

run_test cpureport

case $MODE in
smoke)
    run_test forkexec 30 2
    run_test mmapchurn 100
    run_test pipeping 2 32768
    run_test signalping 20
    run_test clocknanosleep
    run_test timerchurn 20 100000
    run_test tmpfsio 3
    if [ "\$proc_mounted" = 1 ]; then
        run_test procscan 1
    else
        echo STRESS_SKIP procscan reason=procfs_unavailable
    fi
    run_test mempressure 25 1
    run_test schedyield 3 500
    run_test schedmutex 3 500
    ;;
quick)
    run_test forkexec 500 2
    run_test mmapchurn 1500
    run_test pipeping 32 131072
    run_test signalping 400
    run_test clocknanosleep
    run_test timerchurn 700 250000
    run_test tmpfsio 48
    if [ "\$proc_mounted" = 1 ]; then
        run_test procscan 12
    else
        echo STRESS_SKIP procscan reason=procfs_unavailable
    fi
    run_test mempressure 60 2
    run_test schedyield 4 20000
    run_test schedmutex 5 20000
    ;;
soak)
    run_test mixedsoak $SOAK_SECONDS
    ;;
probe)
    # STRESS_PROBE is intentionally word-split by the guest shell so it may
    # carry a helper test plus numeric arguments, for example:
    #   STRESS_PROBE="forkexec 10 2" tools/run_stress_qemu.sh ... probe
    run_test ${STRESS_PROBE:-clocknanosleep}
    ;;
full)
    run_test forkexec 500 2
    run_test mmapchurn 1500
    run_test pipeping 32 131072
    run_test signalping 400
    run_test clocknanosleep
    run_test timerchurn 700 250000
    run_test tmpfsio 48
    if [ "\$proc_mounted" = 1 ]; then
        run_test procscan 12
    else
        echo STRESS_SKIP procscan reason=procfs_unavailable
    fi
    run_test mempressure 60 2
    run_test schedyield 4 20000
    run_test schedmutex 5 20000
    run_test mixedsoak $SOAK_SECONDS
    ;;
esac

sync
echo STRESS_INFO final_uptime uptime=\$(cat /proc/uptime 2>/dev/null | tr ' ' '_')
echo STRESS_BATTERY_COMPLETE tests=\$tests failures=\$failures mode=$MODE
reboot -f
# reboot normally terminates QEMU because the harness uses -no-reboot.  The
# fallback keeps a kernel with a broken restart path from hiding completed
# stress evidence behind an immediate poweroff attempt.
sleep 2
poweroff -f
EOF_INIT
chmod +x "$ROOT/init"

# gen_init_cpio encodes device nodes in the archive without requiring root or
# passwordless sudo on the host.  The extra device nodes let the stress binary
# and future batteries use standard negative/entropy device interfaces even
# though devtmpfs is not part of this minimal userspace.
{
    echo 'dir /bin 0755 0 0'
    echo 'dir /sbin 0755 0 0'
    echo 'dir /proc 0755 0 0'
    echo 'dir /sys 0755 0 0'
    echo 'dir /dev 0755 0 0'
    echo 'dir /tmp 1777 0 0'
    echo 'dir /var 0755 0 0'
    echo 'dir /var/tmp 1777 0 0'
    echo 'nod /dev/console 0622 0 0 c 5 1'
    echo 'nod /dev/tty 0666 0 0 c 5 0'
    echo 'nod /dev/ttyS0 0660 0 0 c 4 64'
    echo 'nod /dev/ttyS1 0660 0 0 c 4 65'
    echo 'nod /dev/null 0666 0 0 c 1 3'
    echo 'nod /dev/zero 0666 0 0 c 1 5'
    echo 'nod /dev/full 0666 0 0 c 1 7'
    echo 'nod /dev/random 0666 0 0 c 1 8'
    echo 'nod /dev/urandom 0666 0 0 c 1 9'
    echo "file /init $ROOT/init 0755 0 0"
    echo "file /bin/busybox $BUSYBOX 0755 0 0"
    echo "file /bin/stress_helper $ROOT/stress_helper 0755 0 0"
    echo 'slink /bin/sh busybox 0755 0 0'
} > "$ROOT/spec"
"$GENCPIO" "$ROOT/spec" | gzip -9 > "$ROOT.initramfs"

# CONFIG_ACPI is deliberately disabled in the migration kernel, so CPU
# enumeration comes from SeaBIOS's legacy MP table.  Modern QEMU's shorthand
# "-smp N" prefers cores in one socket, while SeaBIOS publishes only the first
# logical CPU per package in that table; the result is a one-CPU guest even on
# KVM.  Explicit one-core sockets are therefore required for true SMP in this
# configuration.  See the 2022 QEMU/SeaBIOS MP-table topology discussion and
# the local runtime evidence archived with this harness.
SMP_TOPOLOGY=${SMP_TOPOLOGY:-"$SMP_COUNT,sockets=$SMP_COUNT,cores=1,threads=1"}
QEMU_ACCEL=${QEMU_ACCEL:-kvm}
QEMU_MACHINE=${QEMU_MACHINE:-"pc,accel=$QEMU_ACCEL"}
QEMU_CPU=${QEMU_CPU:-host}

mkdir -p "$(dirname -- "$LOG")"
mkdir -p "$(dirname -- "$RESULT_LOG")"
rm -f "$RESULT_LOG"
start_seconds=$SECONDS
set +e
timeout "$TIMEOUT_SECONDS" qemu-system-x86_64 \
    -machine "$QEMU_MACHINE" -cpu "$QEMU_CPU" \
    -m "$MEMORY_MB" -smp "$SMP_TOPOLOGY" \
    -kernel "$BZIMAGE" \
    -initrd "$ROOT.initramfs" \
    -append "console=ttyS0,115200 loglevel=7 panic=-1 ${EXTRA_CMDLINE:-}" \
    -nic none \
    -display none -monitor none \
    -serial stdio -serial "file:$RESULT_LOG" \
    -no-reboot \
    </dev/null > "$LOG" 2>&1
qemu_rc=$?
set -e
elapsed_seconds=$((SECONDS - start_seconds))
rm -f "$ROOT.initramfs"

set +e
"$SCRIPT_DIR/audit_stress_log.py" "$LOG" "$qemu_rc" "$elapsed_seconds" "$RESULT_LOG"
audit_rc=$?
set -e
exit "$audit_rc"
