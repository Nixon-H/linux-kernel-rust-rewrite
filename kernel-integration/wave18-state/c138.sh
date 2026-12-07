#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0138-wave18-group1-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0138 $R/kernel-integration/linux-7.3.7/series || echo "0138-wave18-group1-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0138-wave18-group1-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 10: ten driver/crypto files (hw_random, accel, caam, nitrox, qat, rsi)

Verified: bzImage #37 and all modules build; boots to initramfs completion, no panic.
Files: pseries-rng, cavium-rng, rocket_device, aie2_pm, amdxdna_pm, pkc_desc,
nitrox_algs, adf_gen6_shared, adf_module, rsi_91x_usb_ops."
git log --oneline -1
