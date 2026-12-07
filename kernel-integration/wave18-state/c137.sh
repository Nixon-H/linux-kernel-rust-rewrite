#!/bin/bash
set -e
R=/home/ubuntu/zcode-parallel
cp /home/ubuntu/w18/0137-drm-bridge-display-rust.patch $R/kernel-integration/linux-7.3.7/
grep -q 0137 $R/kernel-integration/linux-7.3.7/series || echo "0137-drm-bridge-display-rust.patch" >> $R/kernel-integration/linux-7.3.7/series
cd $R && git add kernel-integration/linux-7.3.7/0137-drm-bridge-display-rust.patch kernel-integration/linux-7.3.7/series
git -c user.name=zcode -c user.email=zcode@local commit -q -m "Wave 18 batch 9: migrate drm_bridge_helper and drm_display_helper_mod to Rust

Verified: bzImage #28, all modules link, boots to initramfs completion, no panic.
IS_ERR/PTR_ERR are inlined as pure Rust; drm_dp_aux_dev_init/exit are cfg-gated on
CONFIG_DRM_DISPLAY_DP_AUX_CHARDEV to mirror the header's inline stubs."
git log --oneline -1
