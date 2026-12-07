#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0145-wave18-gateH-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0145 $R/kernel-integration/linux-7.3.7/series || echo "0145-wave18-gateH-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0145-wave18-gateH-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 17: 70 new ports from gate H - 286 verified total

Every file compiles, links (built-in and modules), and the kernel boots to
initramfs completion with no panic. Drafts that are known boot-breakers (lzo,
lzo-rle, acpica/pswalk) were excluded before integration."
git log --oneline -1
