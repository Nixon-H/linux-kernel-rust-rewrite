#!/bin/sh
# Boot QEMU, run the syzbot RDS zerocopy reproducer briefly, and force a kmemleak scan.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
CACHE="$ROOT/.cache"
KOUT="${1:-$CACHE/kernel-build}"
BZIMAGE="${BZIMAGE:-$KOUT/arch/x86/boot/bzImage}"
QEMU="$CACHE/qemu-local/usr/bin/qemu-system-x86_64"
INITRAMFS_DIR="$CACHE/rds-repro-initramfs"
INITRAMFS="$CACHE/rds-repro-initramfs.cpio.gz"
LOG="$CACHE/qemu-rds-repro.log"
REPRO="$CACHE/repro-bin/rds_sendmsg_repro"
SECONDS_BOUND="${RDS_REPRO_SECONDS:-45}"
RUN_SECONDS="${RDS_REPRO_RUN_SECONDS:-12}"

[ -f "$BZIMAGE" ] || { echo "missing kernel image: $BZIMAGE" >&2; exit 2; }
[ -x "$QEMU" ] || { echo "missing QEMU; run scripts/prepare_qemu.sh" >&2; exit 2; }
[ -x /usr/bin/busybox ] || { echo "missing static busybox" >&2; exit 2; }

mkdir -p "$CACHE/repro-bin"
if [ ! -x "$REPRO" ] || [ "$ROOT/data/reproducibility/rds_sendmsg/repro.c" -nt "$REPRO" ]; then
    gcc -static -O2 -w -o "$REPRO" "$ROOT/data/reproducibility/rds_sendmsg/repro.c" -lpthread
fi

rm -rf "$INITRAMFS_DIR"
mkdir -p "$INITRAMFS_DIR/bin" "$INITRAMFS_DIR/mnt"
cp /usr/bin/busybox "$INITRAMFS_DIR/bin/busybox"
cp "$REPRO" "$INITRAMFS_DIR/repro"
cat >"$INITRAMFS_DIR/init" <<EOS
#!/bin/busybox sh
/bin/busybox mkdir -p /dev /proc /sys /tmp /mnt /sys/kernel/debug
/bin/busybox mount -t devtmpfs devtmpfs /dev
/bin/busybox mount -t proc proc /proc
/bin/busybox mount -t sysfs sysfs /sys
/bin/busybox mount -t debugfs debugfs /sys/kernel/debug 2>/dev/null
/bin/busybox echo RDS_REPRO_START
/repro &
/bin/busybox sleep $RUN_SECONDS
/bin/busybox echo scan > /sys/kernel/debug/kmemleak 2>/dev/null
/bin/busybox sleep 3
/bin/busybox echo RDS_REPRO_SCAN_COMPLETE
/bin/busybox poweroff -f
EOS
chmod +x "$INITRAMFS_DIR/init"
(cd "$INITRAMFS_DIR" && find . | cpio -H newc -o --quiet) | gzip -9 >"$INITRAMFS"

export LD_LIBRARY_PATH="$CACHE/qemu-local/usr/lib/x86_64-linux-gnu:$CACHE/qemu-local/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export QEMU_MODULE_DIR="$CACHE/qemu-local/usr/lib/x86_64-linux-gnu/qemu"
set +e
timeout "${SECONDS_BOUND}s" "$QEMU" \
    -L "$CACHE/qemu-local/usr/share/qemu" \
    -L "$CACHE/qemu-local/usr/share/seabios" \
    -L "$CACHE/qemu-local/usr/lib/ipxe/qemu" \
    -m 768M -smp 2 \
    -kernel "$BZIMAGE" \
    -initrd "$INITRAMFS" \
    -append "console=ttyS0 panic=-1 kunit.filter_glob=no_such_test kmemleak=on" \
    -display none -serial stdio -no-reboot \
    >"$LOG" 2>&1
qemu_rc=$?
set -e

printf 'qemu_exit=%s\n' "$qemu_rc"
if grep -qa 'BUG: memory leak' "$LOG" && grep -qa 'rds_sendmsg' "$LOG"; then
    echo "rds_repro=memory-leak-observed"
    exit 10
fi
if grep -q RDS_REPRO_START "$LOG" && grep -q RDS_REPRO_SCAN_COMPLETE "$LOG"; then
    echo "rds_repro=no-leak-observed"
    exit 0
fi
echo "rds_repro=inconclusive"
tail -100 "$LOG" >&2
exit 1
