#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0152-wave18-gateQ-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0152 $R/kernel-integration/linux-7.3.7/series || echo "0152-wave18-gateQ-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0152-wave18-gateQ-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 24: 2 built ports from gate Q - 342 verified"
git log --oneline -1
