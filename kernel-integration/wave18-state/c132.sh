#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0132-acpica-uthex-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0132 $R/kernel-integration/linux-7.3.7/series || echo "0132-acpica-uthex-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0132-acpica-uthex-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 4: migrate drivers/acpi/acpica/uthex.c to Rust

Verified: broad build bzImage #17, boots to initramfs completion, no panic.
isxdigit is inlined as a pure-Rust helper instead of an extern, preserving the
C hex-conversion behaviour."
git log --oneline -1
