#!/bin/sh
# Boot QEMU and execute the syzbot em28xx fault-injection reproducer for a bounded interval.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
CACHE="$ROOT/.cache"
KOUT="${1:-$CACHE/kernel-build}"
BZIMAGE="$KOUT/arch/x86/boot/bzImage"
QEMU="$CACHE/qemu-local/usr/bin/qemu-system-x86_64"
INITRAMFS_DIR="$CACHE/repro-initramfs"
INITRAMFS="$CACHE/repro-initramfs.cpio.gz"
LOG="$CACHE/qemu-media-repro.log"
REPRO="$CACHE/repro-bin/media_repro"

[ -f "$BZIMAGE" ] || { echo "missing kernel image: $BZIMAGE" >&2; exit 2; }
[ -x "$QEMU" ] || { echo "missing QEMU; run scripts/prepare_qemu.sh" >&2; exit 2; }
[ -x /usr/bin/busybox ] || { echo "missing static busybox" >&2; exit 2; }

mkdir -p "$CACHE/repro-bin"
if [ ! -x "$REPRO" ] || [ "$ROOT/data/reproducibility/media_device_register/repro.c" -nt "$REPRO" ]; then
    gcc -static -O2 -Wall -Wno-unused -o "$REPRO" "$ROOT/data/reproducibility/media_device_register/repro.c" -lpthread
fi

rm -rf "$INITRAMFS_DIR"
mkdir -p "$INITRAMFS_DIR/bin"
cp /usr/bin/busybox "$INITRAMFS_DIR/bin/busybox"
cp "$REPRO" "$INITRAMFS_DIR/repro"
cat >"$INITRAMFS_DIR/init" <<'EOF'
#!/bin/busybox sh
/bin/busybox mkdir -p /dev /proc /sys /sys/kernel/debug
/bin/busybox mount -t devtmpfs devtmpfs /dev
/bin/busybox mount -t proc proc /proc
/bin/busybox mount -t sysfs sysfs /sys
/bin/busybox mount -t debugfs debugfs /sys/kernel/debug
/bin/busybox echo MEDIA_REPRO_START
/bin/busybox ls /proc/self/make-it-fail /proc/thread-self/fail-nth /sys/kernel/debug/failslab/ignore-gfp-wait
/bin/busybox echo N > /sys/kernel/debug/failslab/ignore-gfp-wait
/bin/busybox echo failslab-ignore=$(/bin/busybox cat /sys/kernel/debug/failslab/ignore-gfp-wait)
/repro &
/bin/busybox sleep 12
/bin/busybox echo MEDIA_REPRO_COMPLETE
/bin/busybox poweroff -f
EOF
chmod +x "$INITRAMFS_DIR/init"
(cd "$INITRAMFS_DIR" && find . | cpio -H newc -o --quiet) | gzip -9 >"$INITRAMFS"

export LD_LIBRARY_PATH="$CACHE/qemu-local/usr/lib/x86_64-linux-gnu:$CACHE/qemu-local/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export QEMU_MODULE_DIR="$CACHE/qemu-local/usr/lib/x86_64-linux-gnu/qemu"
set +e
timeout 30s "$QEMU" \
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
if grep -qaE 'general protection fault|KASAN: null-ptr-deref|BUG:|Oops' "$LOG"; then
    echo "media_repro=crash-observed"
    exit 10
fi
if grep -q MEDIA_REPRO_START "$LOG" && grep -q MEDIA_REPRO_COMPLETE "$LOG" && grep -q "em28xx .*New device" "$LOG"; then
    echo "media_repro=no-crash-during-12s-with-em28xx-probe"
    exit 0
fi
echo "media_repro=inconclusive"
tail -80 "$LOG" >&2
exit 1
