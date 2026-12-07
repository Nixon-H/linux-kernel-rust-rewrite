#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cd $R
git rm -q kernel-integration/linux-7.3.7/0153-rtc-lib-rust.patch
grep -v '0153-rtc-lib-rust.patch' kernel-integration/linux-7.3.7/series > /tmp/series && mv /tmp/series kernel-integration/linux-7.3.7/series
git add kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Revert wave 18 batch 25: drivers/rtc/lib does not link on x86_64

div_s64_rem is a 64-bit inline on x86_64 (asm-generic/div64.h), so the extern
declaration in the port could not link. The earlier clean report was a stale
no-relink bzImage. Verified count returns to 342."
git log --oneline -1
