#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0151-wave18-gateP2-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0151 $R/kernel-integration/linux-7.3.7/series || echo "0151-wave18-gateP2-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0151-wave18-gateP2-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 23: 4 ports from live waves - 340 verified"
git log --oneline -1
