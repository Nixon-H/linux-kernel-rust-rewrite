#!/bin/sh
# Boot the locally built kernel in QEMU and capture console/KUnit output.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
CACHE="$ROOT/.cache"
KOUT="${1:-$CACHE/kernel-build}"
BZIMAGE="$KOUT/arch/x86/boot/bzImage"
QEMU="$CACHE/qemu-local/usr/bin/qemu-system-x86_64"
INITRAMFS_DIR="$CACHE/initramfs"
INITRAMFS="$CACHE/initramfs.cpio.gz"
LOG="$CACHE/qemu-kunit.log"
KUNIT_FILTER="${KUNIT_FILTER:-rust_crc*}"
QEMU_TIMEOUT="${QEMU_TIMEOUT:-25}"

[ -f "$BZIMAGE" ] || { echo "missing kernel image: $BZIMAGE" >&2; exit 2; }
[ -x "$QEMU" ] || { echo "missing QEMU; run scripts/prepare_qemu.sh" >&2; exit 2; }
[ -x /usr/bin/busybox ] || { echo "missing static busybox" >&2; exit 2; }

rm -rf "$INITRAMFS_DIR"
mkdir -p "$INITRAMFS_DIR/bin"
cp /usr/bin/busybox "$INITRAMFS_DIR/bin/busybox"
cat >"$INITRAMFS_DIR/init" <<'EOF'
#!/bin/busybox sh
/bin/busybox echo INITRAMFS_ALIVE
/bin/busybox uname -a
/bin/busybox echo INITRAMFS_TESTS_COMPLETE
/bin/busybox poweroff -f
EOF
chmod +x "$INITRAMFS_DIR/init"
(cd "$INITRAMFS_DIR" && find . | cpio -H newc -o --quiet) | gzip -9 >"$INITRAMFS"

export LD_LIBRARY_PATH="$CACHE/qemu-local/usr/lib/x86_64-linux-gnu:$CACHE/qemu-local/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export QEMU_MODULE_DIR="$CACHE/qemu-local/usr/lib/x86_64-linux-gnu/qemu"
set +e
timeout "${QEMU_TIMEOUT}s" "$QEMU" \
    -L "$CACHE/qemu-local/usr/share/qemu" \
    -L "$CACHE/qemu-local/usr/share/seabios" \
    -L "$CACHE/qemu-local/usr/lib/ipxe/qemu" \
    -m 512M -smp 2 \
    -kernel "$BZIMAGE" \
    -initrd "$INITRAMFS" \
    -append "console=ttyS0 panic=-1 kunit.filter_glob=$KUNIT_FILTER" \
    -display none -serial stdio -no-reboot \
    >"$LOG" 2>&1
rc=$?
set -e

printf 'qemu_exit=%s\n' "$rc"
if grep -q INITRAMFS_ALIVE "$LOG" && grep -q INITRAMFS_TESTS_COMPLETE "$LOG"; then
    python3 "$ROOT/scripts/parse_kunit.py" "$LOG" --json-out "$CACHE/kunit-results.json"
    echo "qemu_boot=pass"
else
    echo "qemu_boot=fail"
    tail -80 "$LOG" >&2
    exit 1
fi
