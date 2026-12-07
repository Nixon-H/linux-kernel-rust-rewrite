#!/bin/bash
export LD_LIBRARY_PATH="$HOME/linux-rust-continuation/.cache/qemu-local/usr/lib/x86_64-linux-gnu"
timeout 420 "$HOME/linux-rust-continuation/.cache/qemu-local/usr/bin/qemu-system-x86_64" \
 -L "$HOME/linux-rust-continuation/.cache/qemu-firmware" \
 -kernel /home/ubuntu/k2-build/arch/x86/boot/bzImage \
 -initrd "$HOME/linux-rust-continuation/.cache/initramfs.cpio.gz" \
 -append "console=ttyS0 panic=-1 kunit.enable=0" \
 -nographic -no-reboot -m 2048 -smp 2 -cpu host -enable-kvm \
 > /home/ubuntu/w18/k2-qemu.log 2>&1
echo "QEMU=$?" > /home/ubuntu/w18/k2-boot-done
echo "COMPLETE=$(grep -c INITRAMFS_TESTS_COMPLETE /home/ubuntu/w18/k2-qemu.log)" >> /home/ubuntu/w18/k2-boot-done
echo "PANIC=$(grep -c 'Kernel panic' /home/ubuntu/w18/k2-qemu.log)" >> /home/ubuntu/w18/k2-boot-done
