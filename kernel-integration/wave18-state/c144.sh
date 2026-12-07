#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0144-wave18-group6-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0144 $R/kernel-integration/linux-7.3.7/series || echo "0144-wave18-group6-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0144-wave18-group6-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 16: platform x86, samsung phy, ecdsa selftest - 216 verified"
git log --oneline -1
