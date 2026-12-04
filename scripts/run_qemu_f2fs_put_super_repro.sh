#!/bin/sh
# Boot QEMU and run the syzbot f2fs_put_super quota reproducer for a bounded period.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
CACHE="$ROOT/.cache"
KOUT="${1:-$CACHE/kernel-build}"
BZIMAGE="${BZIMAGE:-$KOUT/arch/x86/boot/bzImage}"
QEMU="$CACHE/qemu-local/usr/bin/qemu-system-x86_64"
INITRAMFS_DIR="$CACHE/f2fs-repro-initramfs"
INITRAMFS="$CACHE/f2fs-repro-initramfs.cpio.gz"
LOG="$CACHE/qemu-f2fs-repro.log"
REPRO="$CACHE/repro-bin/f2fs_put_super_repro"
SECONDS_BOUND="${F2FS_REPRO_SECONDS:-35}"
ACTIVE_SECONDS="${F2FS_ACTIVE_SECONDS:-18}"
[ -f "$BZIMAGE" ] || { echo "missing kernel image: $BZIMAGE" >&2; exit 2; }
[ -x "$QEMU" ] || { echo "missing QEMU; run scripts/prepare_qemu.sh" >&2; exit 2; }
mkdir -p "$CACHE/repro-bin"
IMAGE_GZ="$ROOT/data/reproducibility/f2fs_put_super/f2fs.img.gz"
IMAGE="$CACHE/repro-bin/f2fs.img"
REPRO_SOURCE="$ROOT/data/reproducibility/f2fs_put_super/repro.rs"
if [ ! -x "$REPRO" ] || [ "$REPRO_SOURCE" -nt "$REPRO" ]; then
    rustc --edition=2021 -O -C target-feature=+crt-static -C strip=symbols \
        -o "$REPRO" "$REPRO_SOURCE"
fi
if [ ! -f "$IMAGE" ] || [ "$IMAGE_GZ" -nt "$IMAGE" ]; then
    gzip -dc "$IMAGE_GZ" >"$IMAGE"
fi
rm -rf "$INITRAMFS_DIR"
mkdir -p "$INITRAMFS_DIR/bin"
cp /usr/bin/busybox "$INITRAMFS_DIR/bin/busybox"
cp "$REPRO" "$INITRAMFS_DIR/repro"
cp "$IMAGE" "$INITRAMFS_DIR/f2fs.img"
cat >"$INITRAMFS_DIR/init" <<EOS
#!/bin/busybox sh
/bin/busybox mkdir -p /dev /proc /sys /tmp
/bin/busybox mount -t devtmpfs devtmpfs /dev
/bin/busybox mount -t proc proc /proc
/bin/busybox mount -t sysfs sysfs /sys
/bin/busybox echo F2FS_REPRO_START
/repro 0 30 &
/bin/busybox sleep $ACTIVE_SECONDS
/bin/busybox echo F2FS_REPRO_ACTIVE_COMPLETE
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
    -m 768M -smp 2 -kernel "$BZIMAGE" -initrd "$INITRAMFS" \
    -append "console=ttyS0 panic=-1 kunit.filter_glob=no_such_test" \
    -display none -serial stdio -no-reboot >"$LOG" 2>&1
qemu_rc=$?
set -e
printf 'qemu_exit=%s\n' "$qemu_rc"
if grep -qa 'f2fs_put_super' "$LOG" && grep -qaE 'kernel BUG|invalid opcode|cut here' "$LOG"; then
    echo "f2fs_put_super_repro=bug-observed"
    exit 10
fi
if grep -q F2FS_REPRO_START "$LOG" && grep -q F2FS_REPRO_ACTIVE_COMPLETE "$LOG" && \
   grep -qa 'rust f2fs race iteration complete' "$LOG" && \
   ! grep -qaE 'kernel BUG|invalid opcode|cut here' "$LOG"; then
    echo "f2fs_put_super_repro=no-bug-observed-during-active-window"
    exit 0
fi
echo "f2fs_put_super_repro=inconclusive"
tail -100 "$LOG" >&2
exit 1
