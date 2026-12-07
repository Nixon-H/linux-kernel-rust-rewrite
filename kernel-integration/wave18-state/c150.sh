#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0150-x86-pc-conf-reg-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0150 $R/kernel-integration/linux-7.3.7/series || echo "0150-x86-pc-conf-reg-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0150-x86-pc-conf-reg-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 22: arch/x86/lib/pc-conf-reg - 336 verified"
git log --oneline -1
