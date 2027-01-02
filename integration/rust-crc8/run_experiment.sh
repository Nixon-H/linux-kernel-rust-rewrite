#!/bin/sh
# Build a Rust-for-Linux enabled upstream kernel with the CRC8 Option-B experiment and boot it
# in QEMU to verify the in-kernel Rust-vs-C differential check ran and passed.
set -eu

root="$(cd "$(dirname "$0")/../.." && pwd)"
src="${LINUX_SRC:-$root/.cache/linux-7.3.7}"
build="${BUILD_DIR:-$root/.cache/build-x86}"
jobs="${JOBS:-$(nproc)}"
log="${QEMU_LOG:-$root/.cache/qemu-rust-crc8.log}"

if [ ! -f "$src/Makefile" ]; then
    echo "missing Linux source tree at $src; run scripts/fetch_sources.sh first" >&2
    exit 1
fi
if ! command -v bindgen >/dev/null 2>&1; then
    echo "bindgen (>= 0.71.1) is required; install with: cargo install bindgen-cli --locked" >&2
    exit 1
fi

python3 "$root/integration/rust-crc8/apply_integration.py" "$src"

make -C "$src" LLVM=1 O="$build" defconfig >/dev/null
"$src/scripts/config" --file "$build/.config" \
    -e RUST -e SAMPLES -e SAMPLES_RUST -e SAMPLE_RUST_CRC8 -e CRC8 \
    -e BLK_DEV_INITRD -e RD_GZIP -e SERIAL_8250 -e SERIAL_8250_CONSOLE
make -C "$src" LLVM=1 O="$build" olddefconfig >/dev/null

grep -q '^CONFIG_RUST=y' "$build/.config" || { echo "CONFIG_RUST did not enable" >&2; exit 1; }
grep -q '^CONFIG_SAMPLE_RUST_CRC8=y' "$build/.config" || { echo "SAMPLE_RUST_CRC8 is not built-in" >&2; exit 1; }
make -C "$src" LLVM=1 O="$build" -j"$jobs" bzImage

tmpdir="$(mktemp -d)"
trap 'rm -rf "$tmpdir"' EXIT
mkdir -p "$tmpdir/initramfs/bin"
cp "$(command -v busybox)" "$tmpdir/initramfs/bin/busybox"
cat >"$tmpdir/initramfs/init" <<'EOF'
#!/bin/busybox sh
/bin/busybox mkdir -p /proc /sys
/bin/busybox mount -t proc proc /proc
/bin/busybox mount -t sysfs sysfs /sys
echo RUST_CRC8_INITRAMFS_READY
/bin/busybox poweroff -f
EOF
chmod +x "$tmpdir/initramfs/init"
(cd "$tmpdir/initramfs" && find . | cpio -o -H newc 2>/dev/null | gzip >"$tmpdir/initramfs.cpio.gz")

set +e
timeout 240 qemu-system-x86_64 \
    -m 1024 -smp 2 \
    -kernel "$build/arch/x86/boot/bzImage" \
    -initrd "$tmpdir/initramfs.cpio.gz" \
    -append "console=ttyS0,115200 panic=-1" \
    -display none -serial stdio -no-reboot >"$log" 2>&1
qemu_status=$?
set -e

grep -E 'rust_crc8:|RUST_CRC8_INITRAMFS_READY|Linux version' "$log" || true

if ! grep -q 'rust_crc8: differential_ok=1' "$log"; then
    echo "CRC8 Rust differential check did not report success (qemu exit $qemu_status)" >&2
    exit 1
fi
if ! grep -q 'RUST_CRC8_INITRAMFS_READY' "$log"; then
    echo "test initramfs did not boot to userspace (qemu exit $qemu_status)" >&2
    exit 1
fi
echo "QEMU_RUST_CRC8_OK"
