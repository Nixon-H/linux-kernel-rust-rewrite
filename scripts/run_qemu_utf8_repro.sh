#!/bin/sh
# Boot QEMU and execute the syzbot utf8nlookup/ext4 casefold reproducer for a bounded interval.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
CACHE="$ROOT/.cache"
KOUT="${1:-$CACHE/kernel-build}"
BZIMAGE="$KOUT/arch/x86/boot/bzImage"
QEMU="$CACHE/qemu-local/usr/bin/qemu-system-x86_64"
INITRAMFS_DIR="$CACHE/utf8-repro-initramfs"
INITRAMFS="$CACHE/utf8-repro-initramfs.cpio.gz"
LOG="$CACHE/qemu-utf8-repro.log"
REPRO="$CACHE/repro-bin/utf8_repro"

[ -f "$BZIMAGE" ] || { echo "missing kernel image: $BZIMAGE" >&2; exit 2; }
[ -x "$QEMU" ] || { echo "missing QEMU; run scripts/prepare_qemu.sh" >&2; exit 2; }
[ -x /usr/bin/busybox ] || { echo "missing static busybox" >&2; exit 2; }

mkdir -p "$CACHE/repro-bin"
if [ ! -x "$REPRO" ] || [ "$ROOT/data/reproducibility/utf8nlookup/repro.c" -nt "$REPRO" ]; then
    gcc -static -O2 -Wall -Wno-unused -o "$REPRO" "$ROOT/data/reproducibility/utf8nlookup/repro.c" -lpthread
fi

rm -rf "$INITRAMFS_DIR"
mkdir -p "$INITRAMFS_DIR/bin"
cp /usr/bin/busybox "$INITRAMFS_DIR/bin/busybox"
cp "$REPRO" "$INITRAMFS_DIR/repro"
cat >"$INITRAMFS_DIR/init" <<'EOS'
#!/bin/busybox sh
/bin/busybox mkdir -p /dev /proc /sys /tmp
/bin/busybox mount -t devtmpfs devtmpfs /dev
/bin/busybox mount -t proc proc /proc
/bin/busybox mount -t sysfs sysfs /sys
/bin/busybox echo UTF8_REPRO_START
/repro &
/bin/busybox sleep 15
/bin/busybox echo UTF8_REPRO_COMPLETE
/bin/busybox poweroff -f
EOS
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
if grep -qaE 'general protection fault|KASAN: null-ptr-deref|utf8nlookup|BUG:|Oops' "$LOG"; then
    echo "utf8_repro=crash-observed"
    exit 10
fi
if grep -q UTF8_REPRO_START "$LOG" && grep -q UTF8_REPRO_COMPLETE "$LOG" && grep -q 'executing program' "$LOG"; then
    echo "utf8_repro=no-crash-during-15s"
    exit 0
fi
echo "utf8_repro=inconclusive"
tail -80 "$LOG" >&2
exit 1
