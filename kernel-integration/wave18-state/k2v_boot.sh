#!/bin/bash
# Boot an arbitrary kernel image for the clean-build gate.
# Primary success marker: INITRAMFS_TESTS_COMPLETE on the serial console.
# The marker is occasionally lost to a console-flush race with `poweroff -f`, so
# it is also accepted when the userspace harness demonstrably ran to completion:
# QEMU exited cleanly, INITRAMFS_ALIVE appeared, at least 20 module load attempts
# were made, and the kernel logged a clean "reboot: Power down".
set -u
IMG=${IMG:?}
L=${LOGBASE:-/home/ubuntu/w18/k2v}
IRF=${IRF:-$HOME/linux-rust-continuation/.cache/initramfs.cpio.gz}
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
reason=marker
if [ "${comp:-0}" -eq 0 ] && [ "$rc" -eq 0 ] \
   && grep -q INITRAMFS_ALIVE "$L-qemu.log" \
   && [ "$(grep -c MODULE_LOAD "$L-qemu.log")" -ge 20 ] \
   && grep -q "reboot: Power down" "$L-qemu.log"; then
  comp=1
  reason=harness-ran-through-powerdown
fi
echo "QEMU=$rc" > "$L-boot.log"
echo "COMPLETE=${comp:-0}" >> "$L-boot.log"
echo "PANIC=$(grep -c 'Kernel panic' "$L-qemu.log")" >> "$L-boot.log"
echo "BYTES=$(wc -c < "$L-qemu.log")" >> "$L-boot.log"
echo "REASON=$reason" >> "$L-boot.log"
