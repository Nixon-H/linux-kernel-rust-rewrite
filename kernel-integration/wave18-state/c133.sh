#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0133-acpica-utascii-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0133 $R/kernel-integration/linux-7.3.7/series || echo "0133-acpica-utascii-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0133-acpica-utascii-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 5: migrate drivers/acpi/acpica/utascii.c to Rust

Verified: broad build bzImage #19, boots to initramfs completion, no panic.
isprint is inlined as a pure-Rust ASCII check. pswalk from the same gate is
rejected: it hangs boot in the ACPI namespace walk (blocked)."
git log --oneline -1
