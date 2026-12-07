#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0146-wave18-gateI-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0146 $R/kernel-integration/linux-7.3.7/series || echo "0146-wave18-gateI-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0146-wave18-gateI-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 18: 18 ports from gate I

Verified: bzImage #53 and modules build; boots to initramfs completion, no panic.
Rejected from this batch: lzo/lzo-rle (init crash), acpica/pswalk (boot hang),
and three KUnit helper tests (reference unexported kunit symbols in this config)."
git log --oneline -1
