#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0131-acpi-debugfs-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0131 $R/kernel-integration/linux-7.3.7/series || echo "0131-acpi-debugfs-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0131-acpi-debugfs-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 3: migrate drivers/acpi/debugfs.c to Rust

Verified: broad build bzImage #15, boots to initramfs completion with no panic.
Preserves acpi_debugfs_dir export and the debugfs registration path."
git log --oneline -1
