#!/bin/bash
BZIMAGE=$1; LOG=$2; FILTER=$3
TIMEOUT=${4:-300}
GENCPIO=/home/nixon/kernel-build-env/build/usr/gen_init_cpio
BUSYBOX=/home/nixon/kernel-build-env/bin/busybox-static
ROOT=$(mktemp -d /tmp/initramfs-spec.XXXXXX)
trap 'rm -rf "$ROOT"' EXIT
cat > "$ROOT/init" <<'EOF_INIT'
#!/bin/sh
/bin/busybox --install -s /bin
echo INITRAMFS_ALIVE
echo INITRAMFS_TESTS_COMPLETE
poweroff -f
EOF_INIT
chmod +x "$ROOT/init"
cat > "$ROOT/spec" <<EOF_SPEC
dir /bin 0755 0 0
dir /dev 0755 0 0
nod /dev/console 0622 0 0 c 5 1
nod /dev/null 0666 0 0 c 1 3
file /init $ROOT/init 0755 0 0
file /bin/busybox $BUSYBOX 0755 0 0
slink /bin/sh busybox 0755 0 0
EOF_SPEC
"$GENCPIO" "$ROOT/spec" | gzip -9 > "$ROOT/initramfs.cpio.gz"
timeout "$TIMEOUT" qemu-system-x86_64 \
  -kernel "$BZIMAGE" \
  -initrd "$ROOT/initramfs.cpio.gz" \
  -m 1024 -smp 2 \
  -nographic -no-reboot \
  -append "console=ttyS0 panic=-1 kunit.filter_glob=$FILTER" \
  > "$LOG" 2>&1 || true
