#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0139-wave18-group2-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0139 $R/kernel-integration/linux-7.3.7/series || echo "0139-wave18-group2-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0139-wave18-group2-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 11: twelve driver-core/clk/bus/bcma/block files

Verified: bzImage #38 and all modules build; boots to initramfs completion, no panic."
git log --oneline -1
