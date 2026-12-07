#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0154-bindings-pps.patch $R/kernel-integration/linux-7.3.7/
grep -q 0154 $R/kernel-integration/linux-7.3.7/series || echo "0154-bindings-pps.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0154-bindings-pps.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18: expose <linux/pps_kernel.h> to Rust bindings (tree consistency)"
git log --oneline -1
