#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0153-rtc-lib-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0153 $R/kernel-integration/linux-7.3.7/series || echo "0153-rtc-lib-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0153-rtc-lib-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 25: drivers/rtc/lib.c to Rust plus <linux/rtc.h> bindings - 343 verified

The rtc header in bindings_helper unlocks struct rtc_time for Rust ports; the
RTC library port compiles, modules link, and the kernel boots to initramfs
completion with no panic."
git log --oneline -1
