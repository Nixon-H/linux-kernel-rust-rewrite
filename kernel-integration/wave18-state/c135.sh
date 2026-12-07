#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0135-iwlwifi-rust-test-modules.patch $R/kernel-integration/linux-7.3.7/
grep -q 0135 $R/kernel-integration/linux-7.3.7/series || echo "0135-iwlwifi-rust-test-modules.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0135-iwlwifi-rust-test-modules.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 7: migrate the three iwlwifi KUnit test modules to Rust

Verified: bzImage #21 and all modules build clean; kernel boots to initramfs
completion with no panic. These are test-only modules (tests/module.c,
mld/tests/module.c, mvm/tests/module.c)."
git log --oneline -1
