#!/bin/bash
# Boot an arbitrary kernel image for the clean-build gate.
set -u
IMG=${IMG:?}
L=${LOGBASE:-/home/ubuntu/w18/k2v}
export LD_LIBRARY_PATH="$HOME/linux-rust-continuation/.cache/qemu-local/usr/lib/x86_64-linux-gnu"
timeout 420 "$HOME/linux-rust-continuation/.cache/qemu-local/usr/bin/qemu-system-x86_64" \
 -L "$HOME/linux-rust-continuation/.cache/qemu-firmware" \
 -kernel "$IMG" \
 -initrd "$HOME/linux-rust-continuation/.cache/initramfs.cpio.gz" \
 -append "console=ttyS0 earlyprintk=serial panic=-1" \
 -nographic -no-reboot -m 2048 -smp 2 -cpu host -enable-kvm \
 < /dev/null > "$L-qemu.log" 2>&1
rc=$?
echo "QEMU=$rc" > "$L-boot.log"
echo "COMPLETE=$(grep -c INITRAMFS_TESTS_COMPLETE "$L-qemu.log")" >> "$L-boot.log"
echo "PANIC=$(grep -c 'Kernel panic' "$L-qemu.log")" >> "$L-boot.log"
echo "BYTES=$(wc -c < "$L-qemu.log")" >> "$L-boot.log"
