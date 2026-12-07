#!/bin/bash
set -u
W=/home/ubuntu/w18; S=$W/state
[ -f "$S/k2c_build.done" ] || exit 0
exec 8>"$W/k2c_boot.lock"; flock -n 8 || exit 0
export LD_LIBRARY_PATH="$HOME/linux-rust-continuation/.cache/qemu-local/usr/lib/x86_64-linux-gnu"
timeout 420 "$HOME/linux-rust-continuation/.cache/qemu-local/usr/bin/qemu-system-x86_64" \
 -L "$HOME/linux-rust-continuation/.cache/qemu-firmware" \
 -kernel /home/ubuntu/k2c-build/arch/x86/boot/bzImage \
 -initrd "$HOME/linux-rust-continuation/.cache/initramfs.cpio.gz" \
 -append "console=ttyS0 earlyprintk=serial panic=-1" \
 -nographic -no-reboot -m 2048 -smp 2 -cpu host -enable-kvm \
 < /dev/null > "$W/k2c-qemu.log" 2>&1
rc=$?
echo "QEMU=$rc" > "$W/k2c_boot.log"
echo "COMPLETE=$(grep -c INITRAMFS_TESTS_COMPLETE "$W/k2c-qemu.log")" >> "$W/k2c_boot.log"
echo "PANIC=$(grep -c 'Kernel panic' "$W/k2c-qemu.log")" >> "$W/k2c_boot.log"
echo "OOPS=$(grep -c '^\[.*\] BUG:\\|Oops:' "$W/k2c-qemu.log")" >> "$W/k2c_boot.log"
echo "BYTES=$(wc -c < "$W/k2c-qemu.log")" >> "$W/k2c_boot.log"
grep -q "COMPLETE=[1-9]" "$W/k2c_boot.log" && echo done > "$S/k2c_boot.done"
