#!/bin/sh
# Boot QEMU and execute the syzbot JFS dbDiscardAG/FITRIM reproducer.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
CACHE="$ROOT/.cache"
KOUT="${1:-$CACHE/kernel-build}"
BZIMAGE="${BZIMAGE:-$KOUT/arch/x86/boot/bzImage}"
QEMU="$CACHE/qemu-local/usr/bin/qemu-system-x86_64"
INITRAMFS_DIR="$CACHE/jfs-repro-initramfs"
INITRAMFS="$CACHE/jfs-repro-initramfs.cpio.gz"
LOG="$CACHE/qemu-jfs-dbdiscard-repro.log"
REPRO="$CACHE/repro-bin/jfs_dbdiscard_repro"
SECONDS_BOUND="${JFS_REPRO_SECONDS:-30}"

[ -f "$BZIMAGE" ] || { echo "missing kernel image: $BZIMAGE" >&2; exit 2; }
[ -x "$QEMU" ] || { echo "missing QEMU; run scripts/prepare_qemu.sh" >&2; exit 2; }
[ -x /usr/bin/busybox ] || { echo "missing static busybox" >&2; exit 2; }

mkdir -p "$CACHE/repro-bin"
if [ ! -x "$REPRO" ] || [ "$ROOT/data/reproducibility/jfs_dbdiscardaag/repro.c" -nt "$REPRO" ]; then
    gcc -static -O2 -Wall -Wno-unused -o "$REPRO" "$ROOT/data/reproducibility/jfs_dbdiscardaag/repro.c"
fi

rm -rf "$INITRAMFS_DIR"
mkdir -p "$INITRAMFS_DIR/bin" "$INITRAMFS_DIR/mnt"
cp /usr/bin/busybox "$INITRAMFS_DIR/bin/busybox"
cp "$REPRO" "$INITRAMFS_DIR/repro"
cat >"$INITRAMFS_DIR/init" <<'EOS'
#!/bin/busybox sh
/bin/busybox mkdir -p /dev /proc /sys /tmp /mnt
/bin/busybox mount -t devtmpfs devtmpfs /dev
/bin/busybox mount -t proc proc /proc
/bin/busybox mount -t sysfs sysfs /sys
/bin/busybox echo JFS_REPRO_START
/repro
/bin/busybox echo JFS_REPRO_COMPLETE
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
    -m 512M -smp 2 \
    -kernel "$BZIMAGE" \
    -initrd "$INITRAMFS" \
    -append "console=ttyS0 panic=-1 kunit.filter_glob=no_such_test" \
    -display none -serial stdio -no-reboot \
    >"$LOG" 2>&1
qemu_rc=$?
set -e

printf 'qemu_exit=%s\n' "$qemu_rc"
if grep -qa 'dbDiscardAG' "$LOG" && grep -qaE 'general protection fault|null-ptr-deref|Oops' "$LOG"; then
    echo "jfs_dbdiscard_repro=crash-observed"
    exit 10
fi
if grep -q JFS_REPRO_START "$LOG" && grep -q JFS_REPRO_COMPLETE "$LOG" && ! grep -qaE 'general protection fault|null-ptr-deref|Oops' "$LOG"; then
    echo "jfs_dbdiscard_repro=no-crash-observed"
    exit 0
fi
echo "jfs_dbdiscard_repro=inconclusive"
tail -100 "$LOG" >&2
exit 1
