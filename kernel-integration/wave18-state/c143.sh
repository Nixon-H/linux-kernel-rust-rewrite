#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0143-wave18-group5-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0143 $R/kernel-integration/linux-7.3.7/series || echo "0143-wave18-group5-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0143-wave18-group5-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 15: apei, dma bestcomm/qdma, of kunit, pinctrl cirrus, rtl8192c, intel_scu

Verified: bzImage #44 and modules build; boots to initramfs completion, no panic.
212 verified total."
git log --oneline -1
