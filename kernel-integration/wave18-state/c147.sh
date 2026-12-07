#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0147-wave18-gateJ-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0147 $R/kernel-integration/linux-7.3.7/series || echo "0147-wave18-gateJ-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0147-wave18-gateJ-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 19: 30 ports from gate J - 316 verified total

Verified: bzImage #61 and modules build; boots to initramfs completion, no panic.
Rejected from this batch: acpica utilities with missing global tables, nouveau and
krb5/clk files using kzalloc-style macros without bindings, and processor_pdc/bgrt."
git log --oneline -1
