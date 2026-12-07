#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0156-bindgen-i915-include.patch $R/kernel-integration/linux-7.3.7/
grep -q 0156 $R/kernel-integration/linux-7.3.7/series || echo "0156-bindgen-i915-include.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0156-bindgen-i915-include.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18: expose i915 private headers to bindgen (-I paths + i915_drv.h)

bzImage #78 relinked and boots to initramfs completion with no panic. This
unlocks drm_i915_private/intel_display/intel_gt types for Rust ports; the
remaining i915 draft failures are raw-pointer unsafety and type mismatches,
not missing bindings."
git log --oneline -1
