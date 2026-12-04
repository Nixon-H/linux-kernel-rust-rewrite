#!/bin/sh
# Boot QEMU and execute the syzbot UAC2 build_fu_desc memory-leak reproducer for a bounded interval.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
CACHE="$ROOT/.cache"
KOUT="${1:-$CACHE/kernel-build}"
BZIMAGE="${BZIMAGE:-$KOUT/arch/x86/boot/bzImage}"
QEMU="$CACHE/qemu-local/usr/bin/qemu-system-x86_64"
INITRAMFS_DIR="$CACHE/uac2-repro-initramfs"
INITRAMFS="$CACHE/uac2-repro-initramfs.cpio.gz"
LOG="$CACHE/qemu-uac2-repro.log"
REPRO="$CACHE/repro-bin/uac2_repro"
SECONDS_TO_RUN="${UAC2_REPRO_SECONDS:-28}"

[ -f "$BZIMAGE" ] || { echo "missing kernel image: $BZIMAGE" >&2; exit 2; }
[ -x "$QEMU" ] || { echo "missing QEMU; run scripts/prepare_qemu.sh" >&2; exit 2; }
[ -x /usr/bin/busybox ] || { echo "missing static busybox" >&2; exit 2; }

mkdir -p "$CACHE/repro-bin"
if [ ! -x "$REPRO" ] || [ "$ROOT/data/reproducibility/build_fu_desc/repro.c" -nt "$REPRO" ]; then
    gcc -static -O2 -Wall -Wno-unused -o "$REPRO" "$ROOT/data/reproducibility/build_fu_desc/repro.c" -lpthread
fi

rm -rf "$INITRAMFS_DIR"
mkdir -p "$INITRAMFS_DIR/bin"
cp /usr/bin/busybox "$INITRAMFS_DIR/bin/busybox"
cp "$REPRO" "$INITRAMFS_DIR/repro"
cat >"$INITRAMFS_DIR/init" <<EOS
#!/bin/busybox sh
/bin/busybox mkdir -p /dev /proc /sys /sys/kernel/debug /tmp
/bin/busybox mount -t devtmpfs devtmpfs /dev
/bin/busybox mount -t proc proc /proc
/bin/busybox mount -t sysfs sysfs /sys
/bin/busybox mount -t debugfs debugfs /sys/kernel/debug
/bin/busybox echo UDC_DEVICES
/bin/busybox ls /sys/class/udc 2>&1
/bin/busybox echo UAC2_REPRO_START
/repro &
/bin/busybox sleep $SECONDS_TO_RUN
/bin/busybox echo UAC2_REPRO_COMPLETE
/bin/busybox poweroff -f
EOS
chmod +x "$INITRAMFS_DIR/init"
(cd "$INITRAMFS_DIR" && find . | cpio -H newc -o --quiet) | gzip -9 >"$INITRAMFS"

export LD_LIBRARY_PATH="$CACHE/qemu-local/usr/lib/x86_64-linux-gnu:$CACHE/qemu-local/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export QEMU_MODULE_DIR="$CACHE/qemu-local/usr/lib/x86_64-linux-gnu/qemu"
set +e
timeout $((SECONDS_TO_RUN + 15))s "$QEMU" \
    -L "$CACHE/qemu-local/usr/share/qemu" \
    -L "$CACHE/qemu-local/usr/share/seabios" \
    -L "$CACHE/qemu-local/usr/lib/ipxe/qemu" \
    -m 768M -smp 2 \
    -kernel "$BZIMAGE" \
    -initrd "$INITRAMFS" \
    -append "console=ttyS0 panic=-1 kunit.filter_glob=rust_crc*" \
    -display none -serial stdio -no-reboot \
    >"$LOG" 2>&1
qemu_rc=$?
set -e

printf 'qemu_exit=%s\n' "$qemu_rc"
if grep -qa 'BUG: memory leak' "$LOG" && grep -qa 'afunc_bind' "$LOG"; then
    echo "uac2_repro=memory-leak-observed"
    exit 10
fi
if grep -q UAC2_REPRO_START "$LOG" && grep -q UAC2_REPRO_COMPLETE "$LOG" && grep -q 'executing program' "$LOG"; then
    echo "uac2_repro=no-build-fu-desc-leak-during-${SECONDS_TO_RUN}s"
    exit 0
fi
echo "uac2_repro=inconclusive"
tail -100 "$LOG" >&2
exit 1
