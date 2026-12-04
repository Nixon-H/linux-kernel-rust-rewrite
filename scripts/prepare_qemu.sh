#!/bin/sh
# Prepare a local unprivileged QEMU system emulator from free distro packages.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
DEBS="$ROOT/.cache/qemu-debs"
LOCAL="$ROOT/.cache/qemu-local"
mkdir -p "$DEBS" "$LOCAL"

if [ -x "$LOCAL/usr/bin/qemu-system-x86_64" ]; then
    exit 0
fi

cd "$DEBS"
apt download \
    qemu-system-x86 qemu-system-common qemu-system-data \
    seabios ipxe-qemu ipxe-qemu-256k-compat-efi-roms \
    libfdt1 libibverbs1 libpmem1 librdmacm1 libslirp0 liburing2 \
    libdaxctl1 libndctl6 libnl-route-3-200 >/dev/null

for package in *.deb; do
    dpkg-deb -x "$package" "$LOCAL"
done
