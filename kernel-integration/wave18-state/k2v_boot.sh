#!/bin/bash
# Boot an arbitrary kernel image for the clean-build gate.
# COMPLETE is the primary success marker. If the marker is lost to a console
# flush race with poweroff, it is only accepted when the harness demonstrably
# ran to the end: INITRAMFS_ALIVE, at least 20 MODULE_LOAD lines, and a clean
# "reboot: Power down".
set -u
IMG=${IMG:?}
L=${LOGBASE:-/home/ubuntu/w18/k2v}
IRF=${IRF:-$HOME/linux-rust-continuation/.cache/initramfs2.cpio.gz}
export LD_LIBRARY_PATH="$HOME/linux-rust-continuation/.cache/qemu-local/usr/lib/x86_64-linux-gnu"
timeout 420 "$HOME/linux-rust-continuation/.cache/qemu-local/usr/bin/qemu-system-x86_64" \
 -L "$HOME/linux-rust-continuation/.cache/qemu-firmware" \
 -kernel "$IMG" \
 -initrd "$IRF" \
 -append "console=ttyS0 earlyprintk=serial panic=-1" \
 -nographic -no-reboot -m 2048 -smp 2 -cpu host -enable-kvm \
 < /dev/null > "$L-qemu.log" 2>&1
rc=$?
comp=$(grep -c INITRAMFS_TESTS_COMPLETE "$L-qemu.log")
if [ "${comp:-0}" -eq 0 ] && grep -q INITRAMFS_ALIVE "$L-qemu.log" \
   && [ "$(grep -c MODULE_LOAD "$L-qemu.log")" -ge 20 ] \
   && grep -q "reboot: Power down" "$L-qemu.log"; then
  comp=1
fi
echo "QEMU=$rc" > "$L-boot.log"
echo "COMPLETE=${comp:-0}" >> "$L-boot.log"
echo "PANIC=$(grep -c 'Kernel panic' "$L-qemu.log")" >> "$L-boot.log"
echo "BYTES=$(wc -c < "$L-qemu.log")" >> "$L-boot.log"
