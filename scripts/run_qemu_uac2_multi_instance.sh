#!/bin/sh
# Deterministically exercise binding two UAC2 function instances in one configfs gadget.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
CACHE="$ROOT/.cache"
KOUT="${1:-$CACHE/kernel-build}"
BZIMAGE="${BZIMAGE:-$KOUT/arch/x86/boot/bzImage}"
QEMU="$CACHE/qemu-local/usr/bin/qemu-system-x86_64"
INITRAMFS_DIR="$CACHE/uac2-multi-initramfs"
INITRAMFS="$CACHE/uac2-multi-initramfs.cpio.gz"
LOG="$CACHE/qemu-uac2-multi.log"

[ -f "$BZIMAGE" ] || { echo "missing kernel image: $BZIMAGE" >&2; exit 2; }
[ -x "$QEMU" ] || { echo "missing QEMU; run scripts/prepare_qemu.sh" >&2; exit 2; }
[ -x /usr/bin/busybox ] || { echo "missing static busybox" >&2; exit 2; }

rm -rf "$INITRAMFS_DIR"
mkdir -p "$INITRAMFS_DIR/bin"
cp /usr/bin/busybox "$INITRAMFS_DIR/bin/busybox"
cat >"$INITRAMFS_DIR/init" <<'EOS'
#!/bin/busybox sh
/bin/busybox mkdir -p /dev /proc /sys /sys/kernel/debug /tmp /config
/bin/busybox mount -t devtmpfs devtmpfs /dev
/bin/busybox mount -t proc proc /proc
/bin/busybox mount -t sysfs sysfs /sys
/bin/busybox mount -t debugfs debugfs /sys/kernel/debug
/bin/busybox mount -t configfs none /config
/bin/busybox echo scan=off > /sys/kernel/debug/kmemleak 2>/dev/null
/bin/busybox echo scan > /sys/kernel/debug/kmemleak 2>/dev/null
/bin/busybox echo clear > /sys/kernel/debug/kmemleak 2>/dev/null
/bin/busybox mkdir /config/usb_gadget/g1
/bin/busybox mkdir /config/usb_gadget/g1/configs/c.1
/bin/busybox mkdir /config/usb_gadget/g1/functions/uac2.0
/bin/busybox mkdir /config/usb_gadget/g1/functions/uac2.1
/bin/busybox ln -s /config/usb_gadget/g1/functions/uac2.0 /config/usb_gadget/g1/configs/c.1/uac2.0
/bin/busybox ln -s /config/usb_gadget/g1/functions/uac2.1 /config/usb_gadget/g1/configs/c.1/uac2.1
/bin/busybox echo CONFIG_TREE
/bin/busybox ls -la /config/usb_gadget/g1/functions /config/usb_gadget/g1/configs/c.1
/bin/busybox echo UAC2_MULTI_BIND
i=0
while [ $i -lt 20 ]; do
	if /bin/busybox sh -c '/bin/busybox echo usbip-vudc.0 > /config/usb_gadget/g1/UDC'; then echo BIND_WRITE_OK; else echo BIND_WRITE_FAIL; break; fi
	if /bin/busybox sh -c '/bin/busybox echo "" > /config/usb_gadget/g1/UDC'; then echo UNBIND_WRITE_OK; else echo UNBIND_WRITE_FAIL; fi
	i=$((i + 1))
done
/bin/busybox mkdir /config/usb_gadget/g2
/bin/busybox mkdir /config/usb_gadget/g2/configs/c.1
/bin/busybox mkdir /config/usb_gadget/g2/functions/uac2.single
/bin/busybox ln -s /config/usb_gadget/g2/functions/uac2.single /config/usb_gadget/g2/configs/c.1/uac2.single
/bin/busybox echo usbip-vudc.0 > /config/usb_gadget/g2/UDC && echo SINGLE_BIND_WRITE_OK || echo SINGLE_BIND_WRITE_FAIL
/bin/busybox echo '' > /config/usb_gadget/g2/UDC && echo SINGLE_UNBIND_WRITE_OK || echo SINGLE_UNBIND_WRITE_FAIL
/bin/busybox echo scan > /sys/kernel/debug/kmemleak
/bin/busybox sleep 6
/bin/busybox echo scan > /sys/kernel/debug/kmemleak
/bin/busybox echo UAC2_MULTI_KMEMLEAK_BEGIN
/bin/busybox cat /sys/kernel/debug/kmemleak
/bin/busybox echo UAC2_MULTI_COMPLETE
/bin/busybox poweroff -f
EOS
chmod +x "$INITRAMFS_DIR/init"
(cd "$INITRAMFS_DIR" && find . | cpio -H newc -o --quiet) | gzip -9 >"$INITRAMFS"

export LD_LIBRARY_PATH="$CACHE/qemu-local/usr/lib/x86_64-linux-gnu:$CACHE/qemu-local/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export QEMU_MODULE_DIR="$CACHE/qemu-local/usr/lib/x86_64-linux-gnu/qemu"
set +e
timeout 35s "$QEMU" \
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
    echo "uac2_multi_instance=memory-leak-observed"
    exit 10
fi
if grep -qa 'only one UAC2 function instance can be bound at a time' "$LOG" && grep -q BIND_WRITE_FAIL "$LOG" && grep -q SINGLE_BIND_WRITE_OK "$LOG"; then
    echo "uac2_multi_instance=single-instance-enforced"
    exit 0
fi
if grep -q UAC2_MULTI_COMPLETE "$LOG"; then
    echo "uac2_multi_instance=no-memory-leak-observed-inconclusive"
    exit 1
fi
echo "uac2_multi_instance=inconclusive"
tail -100 "$LOG" >&2
exit 1
