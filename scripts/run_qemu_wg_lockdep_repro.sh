#!/bin/sh
# Boot QEMU and execute the WireGuard/macvtap endpoint-lock lockdep reproducer.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
CACHE="$ROOT/.cache"
KOUT="${1:-$CACHE/kernel-build}"
BZIMAGE="${BZIMAGE:-$KOUT/arch/x86/boot/bzImage}"
QEMU="$CACHE/qemu-local/usr/bin/qemu-system-x86_64"
INITRAMFS_DIR="$CACHE/wg-lockdep-repro-initramfs"
INITRAMFS="$CACHE/wg-lockdep-repro-initramfs.cpio.gz"
LOG="$CACHE/qemu-wg-lockdep-repro.log"
REPRO="$CACHE/repro-bin/wg_lockdep_repro"
SECONDS_BOUND="${WG_REPRO_SECONDS:-35}"

[ -f "$BZIMAGE" ] || { echo "missing kernel image: $BZIMAGE" >&2; exit 2; }
[ -x "$QEMU" ] || { echo "missing QEMU; run scripts/prepare_qemu.sh" >&2; exit 2; }
[ -x /usr/bin/busybox ] || { echo "missing static busybox" >&2; exit 2; }

mkdir -p "$CACHE/repro-bin"
if [ ! -x "$REPRO" ] || [ "$ROOT/data/reproducibility/wg_socket_clear_peer_endpoint_src/repro.c" -nt "$REPRO" ]; then
    gcc -static -O2 -Wall -Wno-address-of-packed-member -o "$REPRO" "$ROOT/data/reproducibility/wg_socket_clear_peer_endpoint_src/repro.c"
fi

rm -rf "$INITRAMFS_DIR"
mkdir -p "$INITRAMFS_DIR/bin" "$INITRAMFS_DIR/tmp"
cp /usr/bin/busybox "$INITRAMFS_DIR/bin/busybox"
cp "$REPRO" "$INITRAMFS_DIR/repro"
cat >"$INITRAMFS_DIR/init" <<'EOS'
#!/bin/busybox sh
/bin/busybox mkdir -p /dev /proc /sys /tmp
/bin/busybox mount -t devtmpfs devtmpfs /dev
/bin/busybox mount -t proc proc /proc
/bin/busybox mount -t sysfs sysfs /sys
/bin/busybox echo WG_REPRO_START
/repro
/bin/busybox echo WG_REPRO_COMPLETE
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
    -append "console=ttyS0 panic=-1 kunit.filter_glob=no_such_test" \
    -display none -serial stdio -no-reboot \
    >"$LOG" 2>&1
qemu_rc=$?
set -e

printf 'qemu_exit=%s\n' "$qemu_rc"
if grep -qa 'SOFTIRQ-safe -> SOFTIRQ-unsafe lock order detected' "$LOG" && grep -qa 'wg_socket_send_skb_to_peer' "$LOG"; then
    echo "wg_lockdep_repro=lock-order-warning-observed"
    exit 10
fi
if grep -q WG_REPRO_START "$LOG" && grep -q WG_REPRO_COMPLETE "$LOG" && grep -q 'Reproducer finished execution successfully' "$LOG"; then
    echo "wg_lockdep_repro=no-lock-order-warning-observed"
    exit 0
fi
echo "wg_lockdep_repro=inconclusive"
tail -100 "$LOG" >&2
exit 1
