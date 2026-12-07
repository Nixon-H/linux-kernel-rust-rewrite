#!/bin/bash
export LD_LIBRARY_PATH="$HOME/linux-rust-continuation/.cache/qemu-local/usr/lib/x86_64-linux-gnu"
timeout 300 "$HOME/linux-rust-continuation/.cache/qemu-local/usr/bin/qemu-system-x86_64" \
 -L "$HOME/linux-rust-continuation/.cache/qemu-firmware" \
 -kernel /home/ubuntu/zcode-pristine-build/arch/x86/boot/bzImage \
 -initrd "$HOME/linux-rust-continuation/.cache/initramfs.cpio.gz" \
 -append "console=ttyS0 panic=-1 kunit.enable=1 kunit.filter_glob=*rust*" \
 -nographic -no-reboot -m 2048 -smp 2 -cpu host -enable-kvm \
 > /home/ubuntu/w18/pristine-qemu.log 2>&1
echo "QEMU=$?" > /home/ubuntu/w18/pristine-boot-done
echo "COMPLETE=$(grep -c INITRAMFS_TESTS_COMPLETE /home/ubuntu/w18/pristine-qemu.log)" >> /home/ubuntu/w18/pristine-boot-done
echo "PASS=$(grep -c '^ok ' /home/ubuntu/w18/pristine-qemu.log)" >> /home/ubuntu/w18/pristine-boot-done
echo "FAIL=$(grep -cE '^not ok ' /home/ubuntu/w18/pristine-qemu.log)" >> /home/ubuntu/w18/pristine-boot-done
