#!/bin/bash
# Module-validation QEMU boot harness — extends qemuboot.sh with in-initramfs
# module loading. Usage: qemuboot-mod.sh BZIMAGE LOG TIMEOUT MEM CPUS GENCPIO KO1 [KO2 ...]
set -e
BZIMAGE=$1; LOG=$2; TIMEOUT=${3:-150}; MEM=${4:-1024}; CPUS=${5:-2}
GENCPIO=${6:-/home/nixon/kernel-build-env/build/usr/gen_init_cpio}
shift $(( $# > 6 ? 6 : $# ))
KOS=("$@")
BUSYBOX=/home/nixon/kernel-build-env/bin/busybox-static
[ -x "$GENCPIO" ] || { echo "gen_init_cpio missing" >&2; exit 2; }
[ -x "$BUSYBOX" ] || { echo "static busybox missing" >&2; exit 2; }
ROOT=$(mktemp -d /tmp/initramfs-mod.XXXXXX)
trap 'rm -rf "$ROOT"' EXIT

# init: load each module in order, report lsmod state
{
echo '#!/bin/sh'
echo '/bin/busybox --install -s /bin'
echo 'echo INITRAMFS_ALIVE'
echo 'mount -t proc proc /proc 2>/dev/null || true'
echo 'mount -t sysfs sysfs /sys 2>/dev/null || true'
for ko in "${KOS[@]}"; do
  base=$(basename "$ko")
  echo "echo MODULE_LOAD_BEGIN $base"
  echo "insmod /modules/$base 2>&1; echo insmod_rc=\$?"
  echo "echo MODULE_LOAD_END $base"
done
echo 'echo KERNEL_VERSION_BEGIN'
echo 'cat /proc/version'
echo 'echo KERNEL_VERSION_END'
echo 'echo INITRAMFS_TESTS_COMPLETE'
echo 'poweroff -f'
} > "$ROOT/init"
chmod +x "$ROOT/init"

{
echo 'dir /bin 0755 0 0'
echo 'dir /sbin 0755 0 0'
echo 'dir /proc 0755 0 0'
echo 'dir /sys 0755 0 0'
echo 'dir /dev 0755 0 0'
echo 'dir /modules 0755 0 0'
echo 'nod /dev/console 0622 0 0 c 5 1'
echo 'nod /dev/null 0666 0 0 c 1 3'
echo "file /init $ROOT/init 0755 0 0"
echo "file /bin/busybox $BUSYBOX 0755 0 0"
echo 'slink /bin/sh busybox 0755 0 0'
for ko in "${KOS[@]}"; do
  base=$(basename "$ko")
  echo "file /modules/$base $ko 0755 0 0"
done
} > "$ROOT/spec"

"$GENCPIO" "$ROOT/spec" | gzip -9 > "$ROOT/initramfs.cpio.gz"
echo "booting with ${#KOS[@]} modules: timeout=${TIMEOUT}s"
timeout "$TIMEOUT" qemu-system-x86_64 \
  -kernel "$BZIMAGE" \
  -initrd "$ROOT/initramfs.cpio.gz" \
  -m "$MEM" -smp "$CPUS" \
  -nographic -no-reboot \
  -append "console=ttyS0 earlyprintk=serial,ttyS0,115200 earlycon=uart8250,io,0x3f8,115200 panic=-1 ignore_loglevel" \
  > "$LOG" 2>&1 || true
echo "--- markers:"
grep -c "INITRAMFS_TESTS_COMPLETE" "$LOG" 2>/dev/null && echo COMPLETE || echo INCOMPLETE
