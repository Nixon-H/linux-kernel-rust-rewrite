#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0134-wave18-six-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0134 $R/kernel-integration/linux-7.3.7/series || echo "0134-wave18-six-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0134-wave18-six-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 6: six small files migrated (crypto/block/bus/binder/acpica/mt76)

Verified: kernel bzImage #21 and all modules build clean; kernel boots to
initramfs completion with no panic. Files: aegis128-neon, drbd_buildtag,
dpmcp, rust_binder_events, nsdumpdv, mt76x2/mac."
git log --oneline -1
