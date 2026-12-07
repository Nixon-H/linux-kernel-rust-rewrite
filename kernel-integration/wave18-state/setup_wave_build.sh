#!/bin/bash
# Create a broad x86_64 build tree for per-object Rust compile validation.
set -u
export PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/bin:/home/ubuntu/.cargo/bin:$PATH
export LIBCLANG_PATH=/home/ubuntu/linux-rust-continuation/.cache/llvm-rust/lib
SRC=/home/ubuntu/zcode-lockdep-src
BUILD=/home/ubuntu/zcode-wave-build
mkdir -p "$BUILD"
cd "$SRC" || exit 1
make O="$BUILD" LLVM=1 defconfig > "$BUILD/defconfig.log" 2>&1
echo "defconfig_rc=$?"
scripts/config --file "$BUILD/.config" \
	-e RUST -e KUNIT -e KUNIT_ALL_TESTS -e MODULES -e NET -e INET \
	-e PCI -e USB_SUPPORT -e INPUT -e SERIAL_8250 -e TTY -e SOUND -e SND \
	-e SND_SOC -e COMMON_CLK -e PM -e PM_GENERIC_DOMAINS -e SQUASHFS \
	-e CORESIGHT -e SAMPLES -e BPF_SYSCALL -e MEDIA_SUPPORT -e DRM \
	-e NETDEVICES -e ETHERNET -e WLAN -e CRYPTO -e CRYPTO_LIB_POLY1305 \
	-e FS_ENCRYPTION -e DEBUG_FS -e PROC_FS -e SYSFS
make O="$BUILD" LLVM=1 olddefconfig > "$BUILD/olddefconfig.log" 2>&1
echo "olddefconfig_rc=$?"
grep -E '^CONFIG_(RUST|KUNIT|NET|SND_SOC|SQUASHFS|CORESIGHT|SAMPLES|BPF_SYSCALL|MODULES)=' "$BUILD/.config"
echo DONE > "$BUILD/setup-done"
