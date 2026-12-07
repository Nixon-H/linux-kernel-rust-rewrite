#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0130-driver-core-init-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0130 $R/kernel-integration/linux-7.3.7/series || echo "0130-driver-core-init-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R
git add kernel-integration/linux-7.3.7/0130-driver-core-init-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 2: migrate drivers/base/init.c and root-device-test.c to Rust

Verified: broad build bzImage #14 and the kernel boots to initramfs completion
with no panic. driver_init preserves the exact call order; the OF,
MEMORY_HOTPLUG and SYS_HYPERVISOR call sites are cfg-gated to mirror the
header inline stubs, and bdi_init/container_dev_init keep their void
signatures. root-device-test is a test-only module."
git log --oneline -1
