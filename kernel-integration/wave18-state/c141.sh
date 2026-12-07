#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0141-acpi-reboot-ffh-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0141 $R/kernel-integration/linux-7.3.7/series || echo "0141-acpi-reboot-ffh-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0141-acpi-reboot-ffh-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 13: acpi/reboot and acpi/acpi_ffh to Rust

Verified: bzImage #44 and modules build; boots to initramfs completion, no panic.
acpi/bgrt from the same gate is rejected: boot panics with a NULL dereference."
git log --oneline -1
