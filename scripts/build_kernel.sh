#!/bin/sh
# Configure and build the pinned Linux kernel with Rust and the CRC8 KUnit integration.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
CACHE="$ROOT/.cache"
KSRC="${1:-$CACHE/linux-7.3.7}"
KOUT="${2:-$CACHE/kernel-build}"
JOBS="${JOBS:-$(nproc)}"

if [ ! -x "$CACHE/llvm-rust/bin/rustc" ]; then
    echo "kernel toolchain missing; run scripts/prepare_kernel_toolchain.sh first" >&2
    exit 2
fi

if [ "${SKIP_KERNEL_FIXES:-0}" != 1 ]; then
    "$ROOT/scripts/apply_kernel_fixes.sh" "$KSRC"
fi
"$ROOT/scripts/apply_kernel_migrations.sh" "$KSRC"
"$ROOT/scripts/integrate_kernel_rust.sh" "$KSRC" "$KOUT"

export PATH="$CACHE/llvm-rust/bin:$CACHE/bindgen/bin:$CACHE/local-tools/usr/bin:$PATH"
export RUSTC="$CACHE/llvm-rust/bin/rustc"
export RUSTDOC="$CACHE/llvm-rust/bin/rustdoc"
export RUSTFMT="$CACHE/llvm-rust/bin/rustfmt"
export CLIPPY_DRIVER="$CACHE/llvm-rust/bin/clippy-driver"
export BINDGEN="$CACHE/bindgen/bin/bindgen"
export LIBCLANG_PATH="$CACHE/llvm-rust/lib"
export BISON_PKGDATADIR="$CACHE/local-tools/usr/share/bison"
export M4="$CACHE/local-tools/usr/bin/m4"
export HOSTCFLAGS="-I$CACHE/local-tools/usr/include"
export HOSTLDFLAGS="-L$CACHE/local-tools/usr/lib/x86_64-linux-gnu -Wl,-rpath,$CACHE/local-tools/usr/lib/x86_64-linux-gnu -lz"

mkdir -p "$KOUT"
if [ ! -f "$KOUT/.config" ]; then
    make -C "$KSRC" O="$KOUT" LLVM=1 x86_64_defconfig
fi
"$KSRC/scripts/config" --file "$KOUT/.config" \
    --enable RUST \
    --enable KUNIT \
    --enable KUNIT_ALL_TESTS \
    --enable RUST_KUNIT_TESTS \
    --enable RUST_CRC8_KUNIT_TEST \
    --enable CRC4 \
    --enable CRC7 \
    --enable CRC8 \
    --enable CRC16 \
    --enable CRC_CCITT \
    --enable CRC_ITU_T \
    --enable GCD_KUNIT_TEST \
    --disable DEBUG_INFO_BTF \
    --disable MODVERSIONS \
    --disable RANDSTRUCT \
    --disable GCC_PLUGIN_RANDSTRUCT \
    --disable SYSTEM_REVOCATION_LIST \
    --set-str SYSTEM_TRUSTED_KEYS "" \
    --set-str SYSTEM_REVOCATION_KEYS ""
if [ "${REPRO_CONFIG:-0}" = 1 ]; then
    "$KSRC/scripts/config" --file "$KOUT/.config" \
        --enable DEBUG_FS \
        --enable CONFIGFS_FS \
        --enable FAULT_INJECTION \
        --enable FAILSLAB \
        --enable FAULT_INJECTION_DEBUG_FS \
        --enable USB_GADGET \
        --enable USB_RAW_GADGET \
        --enable USB_DUMMY_HCD \
        --enable USB_CONFIGFS \
        --enable MEDIA_SUPPORT \
        --enable MEDIA_CONTROLLER \
        --enable MEDIA_USB_SUPPORT \
        --enable VIDEO_DEV \
        --enable VIDEO_EM28XX \
        --enable VIDEO_EM28XX_V4L2 \
        --enable BLK_DEV_LOOP \
        --enable JFS_FS \
        --enable DEBUG_KMEMLEAK \
        --enable WQ_WATCHDOG \
        --enable RDS \
        --enable RDS_TCP \
        --enable NET_SCH_NETEM \
        --enable VETH \
        --enable SOUND \
        --enable SND \
        --enable USB_CONFIGFS_F_UAC2 \
        --enable USBIP_CORE \
        --enable USBIP_VUDC \
        --disable NTFS_FS \
        --enable NTFS3_FS \
        --enable PROVE_LOCKING \
        --enable LOCKDEP \
        --enable WIREGUARD \
        --enable VETH \
        --enable MACVLAN \
        --enable MACVTAP \
        --enable TAP \
        --enable NET_SCH_INGRESS \
        --enable NET_CLS_ACT \
        --enable NET_CLS_MATCHALL \
        --enable NET_ACT_MIRRED \
        --enable F2FS_FS \
        --enable QUOTA_TREE \
        --enable QFMT_V2 \
        --enable F2FS_CHECK_FS \
        --enable F2FS_FAULT_INJECTION
fi
if [ "${KASAN_CONFIG:-0}" = 1 ]; then
    "$KSRC/scripts/config" --file "$KOUT/.config" \
        --enable KASAN \
        --enable KASAN_GENERIC \
        --enable KASAN_OUTLINE \
        --disable KASAN_INLINE \
        --enable KASAN_VMALLOC \
        --enable KASAN_KUNIT_TEST
fi
make -C "$KSRC" O="$KOUT" LLVM=1 olddefconfig
make -C "$KSRC" O="$KOUT" LLVM=1 -j"$JOBS" bzImage
