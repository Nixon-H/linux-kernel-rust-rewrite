#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0148-wave18-gateK-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0148 $R/kernel-integration/linux-7.3.7/series || echo "0148-wave18-gateK-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0148-wave18-gateK-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 20: 14 incremental ports from the first live wave harvest - 330 verified

Verified: build and modules clean, boots to initramfs completion, no panic."
git log --oneline -1
