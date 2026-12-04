#!/bin/sh
# Boot QEMU and execute the ntfs/proc-registration fault-injection reproducer.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
CACHE="$ROOT/.cache"
KOUT="${1:-$CACHE/kernel-build}"
BZIMAGE="$KOUT/arch/x86/boot/bzImage"
QEMU="$CACHE/qemu-local/usr/bin/qemu-system-x86_64"
INITRAMFS_DIR="$CACHE/ntfs-repro-initramfs"
INITRAMFS="$CACHE/ntfs-repro-initramfs.cpio.gz"
LOG="$CACHE/qemu-ntfs-repro.log"
REPRO="$CACHE/repro-bin/ntfs_repro"

[ -f "$BZIMAGE" ] || { echo "missing kernel image: $BZIMAGE" >&2; exit 2; }
[ -x "$QEMU" ] || { echo "missing QEMU; run scripts/prepare_qemu.sh" >&2; exit 2; }
[ -x /usr/bin/busybox ] || { echo "missing static busybox" >&2; exit 2; }

mkdir -p "$CACHE/repro-bin"
if [ ! -x "$REPRO" ] || [ "$ROOT/data/reproducibility/ntfs_put_super/repro.c" -nt "$REPRO" ]; then
    gcc -static -O2 -Wall -Wno-unused -o "$REPRO" "$ROOT/data/reproducibility/ntfs_put_super/repro.c"
fi

rm -rf "$INITRAMFS_DIR"
mkdir -p "$INITRAMFS_DIR/bin"
cp /usr/bin/busybox "$INITRAMFS_DIR/bin/busybox"
cp "$REPRO" "$INITRAMFS_DIR/repro"
cat >"$INITRAMFS_DIR/init" <<'EOS'
#!/bin/busybox sh
/bin/busybox mkdir -p /dev /proc /sys /sys/kernel/debug /tmp
/bin/busybox mount -t devtmpfs devtmpfs /dev
/bin/busybox mount -t proc proc /proc
/bin/busybox mount -t sysfs sysfs /sys
/bin/busybox mount -t debugfs debugfs /sys/kernel/debug
/bin/busybox echo NTFS_REPRO_START
/bin/busybox echo N > /sys/kernel/debug/failslab/ignore-gfp-wait
/repro &
/bin/busybox echo repro_pid=$!
i=0
while /bin/busybox kill -0 $! 2>/dev/null && [ $i -lt 75 ]; do
  /bin/busybox sleep 1
  i=$((i+1))
done
/bin/busybox echo NTFS_REPRO_COMPLETE
/bin/busybox poweroff -f
EOS
chmod +x "$INITRAMFS_DIR/init"
(cd "$INITRAMFS_DIR" && find . | cpio -H newc -o --quiet) | gzip -9 >"$INITRAMFS"

export LD_LIBRARY_PATH="$CACHE/qemu-local/usr/lib/x86_64-linux-gnu:$CACHE/qemu-local/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export QEMU_MODULE_DIR="$CACHE/qemu-local/usr/lib/x86_64-linux-gnu/qemu"
set +e
timeout 90s "$QEMU" \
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
if grep -qaE "WARNING:.*remove_proc_entry|name 'label'" "$LOG"; then
    echo "ntfs_repro=warning-observed"
    exit 10
fi
if grep -q NTFS_REPRO_START "$LOG" && grep -q 'Reproducer completed successfully' "$LOG"; then
    echo "ntfs_repro=completed-no-warning"
    exit 0
fi
echo "ntfs_repro=inconclusive"
tail -80 "$LOG" >&2
exit 1
