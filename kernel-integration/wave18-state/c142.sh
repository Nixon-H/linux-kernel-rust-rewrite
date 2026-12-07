#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0142-wave18-group4-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0142 $R/kernel-integration/linux-7.3.7/series || echo "0142-wave18-group4-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0142-wave18-group4-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 14: twelve ata/cxl/clk/acpi files - 200 verified total

Verified: bzImage #44 and modules build; boots to initramfs completion, no panic.
Includes the EXPORT_SYMBOL_NS_GPL case (cxl/core/suspend) now that the
export_c_symbol_ns_gpl! macro exists."
git log --oneline -1
