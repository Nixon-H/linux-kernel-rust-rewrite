#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0149-wave18-gateM-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0149 $R/kernel-integration/linux-7.3.7/series || echo "0149-wave18-gateM-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0149-wave18-gateM-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 21: 5 build-integrated ports from gate M - 335 verified

Gate M produced 136 compile passes, but only 5 correspond to objects this x86
config actually builds (the rest are arch/disabled subsystem files that compile
standalone yet are not linked). Only the 5 are counted as verified; build+modules
clean, boot to initramfs completion with no panic."
git log --oneline -1
