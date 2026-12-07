#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0155-rtc-lib-inline-fix.patch $R/kernel-integration/linux-7.3.7/
cd $R/kernel-integration/linux-7.3.7
grep -v '0154-bindings-pps.patch' series > /tmp/s && mv /tmp/s series
grep -q '0155-rtc-lib-inline-fix.patch' series || echo '0155-rtc-lib-inline-fix.patch' >> series
cd $R && git add -A kernel-integration/linux-7.3.7
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 26: drivers/rtc/lib to Rust with 64-bit div_s64_rem inline - 343 verified

Supersedes the reverted 0153/0154: the patch carries the <linux/rtc.h> and
<linux/pps_kernel.h> bindings plus a local 64-bit div_s64_rem. bzImage #76
relinked (version advanced), modules link, boot reaches initramfs completion
with no panic."
git log --oneline -1
