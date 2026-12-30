#!/bin/bash
# Boot the integrated kernel and load the validation-only relinked
# test_xarray_rust.ko module.  The module object is the unchanged upstream
# test_xarray transcription; it exercises whichever xarray implementation is
# linked into the kernel under test through the normal exported interface.
set -euo pipefail
if [ "$#" -ne 3 ]; then
    echo "usage: $0 BZIMAGE KO LOG" >&2
    exit 2
fi
BZIMAGE=$1
KO=$2
LOG=$3
BUSYBOX=${BUSYBOX:-/home/nixon/kernel-build-env/bin/busybox-static}
GENCPIO=${GENCPIO:-/home/nixon/kernel-build-env/build/usr/gen_init_cpio}
ROOT=$(mktemp -d /tmp/xarray-test-initramfs.XXXXXX)
trap 'rm -rf "$ROOT"' EXIT
cat > "$ROOT/init" <<'EOF_INIT'
#!/bin/sh
/bin/busybox --install -s /bin
echo INITRAMFS_ALIVE
mount -t proc proc /proc 2>/dev/null || true
echo XARRAY_MODULE_TEST_BEGIN
if /bin/busybox insmod /test_xarray_rust.ko; then
    echo XARRAY_MODULE_INSMOD_RC=0
else
    rc=$?
    echo XARRAY_MODULE_INSMOD_RC=$rc
fi
echo XARRAY_MODULE_TEST_END
echo INITRAMFS_TESTS_COMPLETE
poweroff -f
EOF_INIT
chmod +x "$ROOT/init"
{
    echo 'dir /bin 0755 0 0'
    echo 'dir /proc 0755 0 0'
    echo 'dir /dev 0755 0 0'
    echo 'nod /dev/console 0622 0 0 c 5 1'
    echo 'nod /dev/null 0666 0 0 c 1 3'
    echo "file /init $ROOT/init 0755 0 0"
    echo "file /bin/busybox $BUSYBOX 0755 0 0"
    echo "file /test_xarray_rust.ko $KO 0644 0 0"
    echo 'slink /bin/sh busybox 0755 0 0'
} > "$ROOT/spec"
"$GENCPIO" "$ROOT/spec" | gzip -9 > "$ROOT.initramfs"
set +e
timeout "${XARRAY_QEMU_TIMEOUT:-120}" qemu-system-x86_64 \
    -machine accel=kvm -cpu host \
    -m 1024 -smp 2 \
    -kernel "$BZIMAGE" \
    -initrd "$ROOT.initramfs" \
    -append "console=ttyS0,115200 loglevel=7 panic=-1" \
    -nographic -no-reboot \
    </dev/null > "$LOG" 2>&1
qemu_rc=$?
set -e
rm -f "$ROOT.initramfs"
echo qemu_rc=$qemu_rc
