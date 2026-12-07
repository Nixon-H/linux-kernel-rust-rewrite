#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0140-wave18-group3-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0140 $R/kernel-integration/linux-7.3.7/series || echo "0140-wave18-group3-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0140-wave18-group3-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 12: nine files (crypto/fips, partitions, binder netlink, comedi, xillybus, regmap, firmware loader, at91 clk)

Verified: bzImage #40 and modules build; boots to initramfs completion, no panic.
acpi/reboot, acpi/bgrt and acpi/acpi_ffh from the same gate are rejected for now:
boot panics (NULL deref) when they are present; they need individual review."
git log --oneline -1
